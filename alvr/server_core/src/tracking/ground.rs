// Maddox Link: Ground
//
// Runs on every tracking packet the headset sends, after recentering and before the poses are
// stored for SteamVR. Applies, in order:
//   1. world scale (around the play space centre)
//   2. arm length (hands pushed away from / pulled toward the head)
//   3. space drag + velocity boundary mover (both build up one shared offset)
//   4. predictions (hands lead along their velocity)
//   5. the shared offset
// Everything happens in the recentered tracking space, where -Z is forward and Y is up.

use alvr_common::{
    DeviceMotion,
    glam::{Quat, Vec3},
    inputs as inp,
};
use alvr_events::GroundStatus;
use alvr_packets::{ButtonEntry, ButtonValue};
use alvr_session::{GroundButton, GroundConfig, GroundDirection, GroundHand};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const LEFT: usize = 0;
const RIGHT: usize = 1;
const BUTTON_COUNT: usize = 5;
const HEAD_DELTA_HISTORY: usize = 360;
const STATUS_INTERVAL: Duration = Duration::from_millis(100);
const SPEED_STALE_AFTER: Duration = Duration::from_millis(250);
const BOTH_HANDS_WINDOW: Duration = Duration::from_millis(100);
// Stop drag-back: hands catch up with a teleport only while swinging forward through the air
const CATCHUP_MIN_FORWARD_SPEED: f32 = 0.3; // m/s along the teleport direction
const CATCHUP_TIME_CONSTANT: f32 = 0.08; // s of forward swing to close most of the gap
const CATCHUP_SNAP_DISTANCE: f32 = 0.02; // m
const CATCHUP_TIMEOUT: Duration = Duration::from_millis(600); // never leave hands behind longer

#[derive(Clone, Copy, Default)]
struct ButtonState {
    binary: bool,
    scalar: bool,
}

impl ButtonState {
    fn pressed(self) -> bool {
        self.binary || self.scalar
    }
}

fn button_index(button: GroundButton) -> usize {
    match button {
        GroundButton::Grip => 0,
        GroundButton::Trigger => 1,
        GroundButton::PrimaryButton => 2,
        GroundButton::SecondaryButton => 3,
        GroundButton::StickClick => 4,
    }
}

// (hand, button index) for the controller inputs Ground cares about
fn button_slot(path_id: u64) -> Option<(usize, usize)> {
    let table = [
        (*inp::LEFT_SQUEEZE_CLICK_ID, LEFT, 0),
        (*inp::LEFT_SQUEEZE_VALUE_ID, LEFT, 0),
        (*inp::LEFT_TRIGGER_CLICK_ID, LEFT, 1),
        (*inp::LEFT_TRIGGER_VALUE_ID, LEFT, 1),
        (*inp::LEFT_X_CLICK_ID, LEFT, 2),
        (*inp::LEFT_A_CLICK_ID, LEFT, 2),
        (*inp::LEFT_Y_CLICK_ID, LEFT, 3),
        (*inp::LEFT_B_CLICK_ID, LEFT, 3),
        (*inp::LEFT_THUMBSTICK_CLICK_ID, LEFT, 4),
        (*inp::RIGHT_SQUEEZE_CLICK_ID, RIGHT, 0),
        (*inp::RIGHT_SQUEEZE_VALUE_ID, RIGHT, 0),
        (*inp::RIGHT_TRIGGER_CLICK_ID, RIGHT, 1),
        (*inp::RIGHT_TRIGGER_VALUE_ID, RIGHT, 1),
        (*inp::RIGHT_A_CLICK_ID, RIGHT, 2),
        (*inp::RIGHT_X_CLICK_ID, RIGHT, 2),
        (*inp::RIGHT_B_CLICK_ID, RIGHT, 3),
        (*inp::RIGHT_Y_CLICK_ID, RIGHT, 3),
        (*inp::RIGHT_THUMBSTICK_CLICK_ID, RIGHT, 4),
    ];

    table
        .iter()
        .find(|(id, _, _)| *id == path_id)
        .map(|&(_, hand, button)| (hand, button))
}

fn hand_index(device_id: u64) -> Option<usize> {
    if device_id == *inp::HAND_LEFT_ID {
        Some(LEFT)
    } else if device_id == *inp::HAND_RIGHT_ID {
        Some(RIGHT)
    } else {
        None
    }
}

fn hand_allowed(choice: GroundHand, hand: usize) -> bool {
    match choice {
        GroundHand::Left => hand == LEFT,
        GroundHand::Right => hand == RIGHT,
        GroundHand::Either | GroundHand::Both => true,
    }
}

fn flat_direction(v: Vec3) -> Option<Vec3> {
    let flat = Vec3::new(v.x, 0.0, v.z);
    (flat.length_squared() > 1e-8).then(|| flat.normalize())
}

fn sane(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

pub struct GroundState {
    // Applied to the headset and trackers
    offset: Vec3,
    // Applied to each hand; trails `offset` after a teleport until the hand swings forward
    hand_offset: [Vec3; 2],
    catchup_since: [Option<Instant>; 2],
    last_apply: Option<Instant>,
    last_move: Option<Instant>,
    boundary_moves: u32,
    drag_owner: Option<usize>,
    drag_prev: [Option<Vec3>; 2],
    buttons: [[ButtonState; BUTTON_COUNT]; 2],
    hand_speed: [f32; 2],
    hand_speed_time: [Option<Instant>; 2],
    last_head: Option<DeviceMotion>,
    head_deltas: VecDeque<(Duration, Vec3)>,
    reset_counter: Option<u32>,
    last_status: Option<Instant>,
}

impl Default for GroundState {
    fn default() -> Self {
        Self::new()
    }
}

impl GroundState {
    pub fn new() -> Self {
        Self {
            offset: Vec3::ZERO,
            hand_offset: [Vec3::ZERO; 2],
            catchup_since: [None, None],
            last_apply: None,
            last_move: None,
            boundary_moves: 0,
            drag_owner: None,
            drag_prev: [None, None],
            buttons: [[ButtonState::default(); BUTTON_COUNT]; 2],
            hand_speed: [0.0; 2],
            hand_speed_time: [None, None],
            last_head: None,
            head_deltas: VecDeque::new(),
            reset_counter: None,
            last_status: None,
        }
    }

    pub fn offset(&self) -> Vec3 {
        self.offset
    }

    pub fn hand_offset(&self, hand: usize) -> Vec3 {
        self.hand_offset[hand]
    }

    fn clear_offsets(&mut self) {
        self.offset = Vec3::ZERO;
        self.hand_offset = [Vec3::ZERO; 2];
        self.catchup_since = [None, None];
        self.drag_prev = [None, None];
    }

    // Space drag moves the whole world, hands included, so it shifts every offset together
    fn shift_all(&mut self, delta: Vec3) {
        self.offset += delta;
        self.hand_offset[LEFT] += delta;
        self.hand_offset[RIGHT] += delta;
    }

    fn catch_up_hand(
        &mut self,
        config: &GroundConfig,
        hand: usize,
        velocity: Vec3,
        dt: f32,
        now: Instant,
    ) {
        let pending = self.offset - self.hand_offset[hand];
        if !config.boundary_keep_hands_planted || pending.length() <= CATCHUP_SNAP_DISTANCE {
            self.hand_offset[hand] = self.offset;
            self.catchup_since[hand] = None;
            return;
        }

        let since = *self.catchup_since[hand].get_or_insert(now);
        if now.saturating_duration_since(since) >= CATCHUP_TIMEOUT {
            self.hand_offset[hand] = self.offset;
            self.catchup_since[hand] = None;
            return;
        }

        // Moving the same way as the teleport = the swing-forward part of a stroke, when the
        // hand is in the air. Pushing back (hand on the ground) leaves the hand where it is.
        let direction = pending * (1.0 / pending.length());
        if velocity.dot(direction) > CATCHUP_MIN_FORWARD_SPEED {
            let fraction = (dt / CATCHUP_TIME_CONSTANT).clamp(0.0, 1.0);
            self.hand_offset[hand] += pending * fraction;
        }
    }

    pub fn report_buttons(&mut self, entries: &[ButtonEntry]) {
        for entry in entries {
            let Some((hand, button)) = button_slot(entry.path_id) else {
                continue;
            };
            let state = &mut self.buttons[hand][button];
            match entry.value {
                ButtonValue::Binary(value) => state.binary = value,
                // Hysteresis so an analog grip doesn't flicker around the threshold
                ButtonValue::Scalar(value) => {
                    if value >= 0.7 {
                        state.scalar = true;
                    } else if value <= 0.45 {
                        state.scalar = false;
                    }
                }
            }
        }
    }

    // How far Ground moved the headset for the frame with this timestamp, so the video
    // stream can hand the headset back its own pose.
    pub fn head_delta(&self, timestamp: Duration) -> Vec3 {
        self.head_deltas
            .iter()
            .rev()
            .find(|(ts, _)| *ts == timestamp)
            .or_else(|| self.head_deltas.back())
            .map_or(Vec3::ZERO, |(_, delta)| *delta)
    }

    fn record_head_delta(&mut self, timestamp: Duration, delta: Vec3) {
        self.head_deltas.push_back((timestamp, delta));
        while self.head_deltas.len() > HEAD_DELTA_HISTORY {
            self.head_deltas.pop_front();
        }
    }

    pub fn apply(
        &mut self,
        config: &GroundConfig,
        timestamp: Duration,
        motions: &mut [(u64, DeviceMotion)],
    ) {
        self.apply_at(config, timestamp, motions, Instant::now());
    }

    pub fn apply_at(
        &mut self,
        config: &GroundConfig,
        timestamp: Duration,
        motions: &mut [(u64, DeviceMotion)],
        now: Instant,
    ) {
        // "Reset position" from the dashboard
        match self.reset_counter {
            Some(counter) if counter == config.reset_counter => (),
            Some(_) => {
                self.reset_counter = Some(config.reset_counter);
                self.clear_offsets();
            }
            None => self.reset_counter = Some(config.reset_counter),
        }

        for (id, motion) in motions.iter() {
            if *id == *inp::HEAD_ID {
                self.last_head = Some(*motion);
            } else if let Some(hand) = hand_index(*id) {
                self.hand_speed[hand] = motion.linear_velocity.length();
                self.hand_speed_time[hand] = Some(now);
            }
        }

        let dt = self.last_apply.map_or(0.0, |t| {
            now.saturating_duration_since(t).as_secs_f32().min(0.1)
        });
        self.last_apply = Some(now);

        if !config.enabled {
            self.clear_offsets();
            self.drag_owner = None;
            self.record_head_delta(timestamp, Vec3::ZERO);
            return;
        }

        let scale = 1.0 / sane(config.world_scale, 0.25, 4.0, 1.0);
        let arm = sane(config.arm_length, 0.25, 4.0, 1.0);
        let use_arm = (arm - 1.0).abs() > 1e-4;
        let prediction_s = sane(config.prediction_ms, 0.0, 250.0, 0.0) / 1000.0;

        let head = self.last_head;
        let head_pos = head.map(|h| h.pose.position * scale);
        let head_vel = head.map_or(Vec3::ZERO, |h| h.linear_velocity * scale);
        let head_orientation = head.map(|h| h.pose.orientation);

        // Where a hand ends up after world scale + arm length (no offset, no prediction)
        let hand_base = |position: Vec3| {
            let scaled = position * scale;
            match head_pos {
                Some(hp) if use_arm => hp + (scaled - hp) * arm,
                _ => scaled,
            }
        };

        // Space drag + boundary mover update the shared offset
        for (id, motion) in motions.iter() {
            let Some(hand) = hand_index(*id) else {
                continue;
            };
            self.update_drag(config, hand, hand_base(motion.pose.position));
            if config.boundary_mover_enabled {
                self.update_boundary(config, hand, motion.linear_velocity, head_orientation, now);
            }
        }

        for (id, motion) in motions.iter() {
            if let Some(hand) = hand_index(*id) {
                self.catch_up_hand(config, hand, motion.linear_velocity, dt, now);
            }
        }

        if !self.offset.is_finite()
            || !self.hand_offset[LEFT].is_finite()
            || !self.hand_offset[RIGHT].is_finite()
        {
            self.clear_offsets();
        }

        for (id, motion) in motions.iter_mut() {
            let original = motion.pose.position;

            let mut position = original * scale;
            let mut velocity = motion.linear_velocity * scale;
            if let Some(hand) = hand_index(*id) {
                position = hand_base(original);
                if use_arm && head_pos.is_some() {
                    velocity = head_vel + (velocity - head_vel) * arm;
                }
                position += velocity * prediction_s;
                position += self.hand_offset[hand];
            } else {
                position += self.offset;
            }

            if position.is_finite() && velocity.is_finite() {
                motion.pose.position = position;
                motion.linear_velocity = velocity;
            }

            if *id == *inp::HEAD_ID {
                self.record_head_delta(timestamp, motion.pose.position - original);
            }
        }
    }

    fn update_drag(&mut self, config: &GroundConfig, hand: usize, reference: Vec3) {
        let pressed = config.space_drag_enabled
            && hand_allowed(config.space_drag_hand, hand)
            && self.buttons[hand][button_index(config.space_drag_button)].pressed();

        if pressed && self.drag_owner.is_none_or(|owner| owner == hand) {
            self.drag_owner = Some(hand);
            if let Some(previous) = self.drag_prev[hand] {
                let mut delta = reference - previous;
                if !config.space_drag_vertical {
                    delta.y = 0.0;
                }
                // Moving the world against the hand keeps the hand pinned in place:
                // pull back to go forward, pull down to go up.
                self.shift_all(-(delta * sane(config.space_drag_strength, 0.0, 10.0, 1.0)));
            }
            self.drag_prev[hand] = Some(reference);
        } else {
            if self.drag_owner == Some(hand) {
                self.drag_owner = None;
            }
            self.drag_prev[hand] = None;
        }
    }

    fn update_boundary(
        &mut self,
        config: &GroundConfig,
        hand: usize,
        velocity: Vec3,
        head_orientation: Option<Quat>,
        now: Instant,
    ) {
        let threshold = sane(config.boundary_threshold, 0.25, 40.0, 4.0);
        if velocity.length() < threshold {
            return;
        }

        let cooldown = Duration::from_secs_f32(
            sane(config.boundary_cooldown_ms, 0.0, 10_000.0, 250.0) / 1000.0,
        );
        if self
            .last_move
            .is_some_and(|last| now.saturating_duration_since(last) < cooldown)
        {
            return;
        }

        match config.boundary_hand {
            GroundHand::Left if hand != LEFT => return,
            GroundHand::Right if hand != RIGHT => return,
            GroundHand::Both => {
                let other = 1 - hand;
                let other_recent = self.hand_speed_time[other]
                    .is_some_and(|t| now.saturating_duration_since(t) <= BOTH_HANDS_WINDOW);
                if !other_recent || self.hand_speed[other] < threshold {
                    return;
                }
            }
            _ => (),
        }

        let head_forward = head_orientation.and_then(|q| {
            let look = q * Vec3::NEG_Z;
            if config.boundary_follow_pitch {
                (look.length_squared() > 1e-8).then(|| look.normalize())
            } else {
                flat_direction(look)
            }
        });
        let direction = match config.boundary_direction {
            GroundDirection::HeadsetForward => head_forward,
            GroundDirection::PushOff => flat_direction(-velocity).or(head_forward),
            GroundDirection::SwingDirection => flat_direction(velocity).or(head_forward),
        };

        if let Some(direction) = direction {
            self.offset += direction * sane(config.boundary_distance, 0.0, 5.0, 0.3);
            self.last_move = Some(now);
            self.boundary_moves = self.boundary_moves.wrapping_add(1);
        }
    }

    // At most ~10 times a second
    pub fn status(&mut self) -> Option<GroundStatus> {
        self.status_at(Instant::now())
    }

    pub fn status_at(&mut self, now: Instant) -> Option<GroundStatus> {
        if self
            .last_status
            .is_some_and(|t| now.saturating_duration_since(t) < STATUS_INTERVAL)
        {
            return None;
        }
        self.last_status = Some(now);

        let speed = |hand: usize| {
            if self.hand_speed_time[hand]
                .is_some_and(|t| now.saturating_duration_since(t) < SPEED_STALE_AFTER)
            {
                self.hand_speed[hand]
            } else {
                0.0
            }
        };

        Some(GroundStatus {
            left_speed: speed(LEFT),
            right_speed: speed(RIGHT),
            offset: self.offset.to_array(),
            boundary_moves: self.boundary_moves,
            dragging: self.drag_owner.is_some(),
        })
    }
}
