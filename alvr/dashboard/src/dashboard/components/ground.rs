// Maddox Link: the Ground tab.
//
// Every control writes straight into `session_settings.ground`, which the streamer reads for
// every tracking packet, so changes apply instantly while you play.

use super::presets::{PresetControl, builtin_schema};
use crate::dashboard::ServerRequest;
use alvr_events::GroundStatus;
use alvr_gui_common::theme;
use alvr_packets::{PathSegment, PathValuePair, parse_path, path_to_string};
use alvr_session::{
    GroundButton, GroundConfig, GroundDirection, GroundHand, SessionSettings, Settings,
};
use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Grid, Label, Rect, RichText, ScrollArea, Sense,
    Shape, Slider, Stroke, Ui, pos2, vec2,
};
#[cfg(target_arch = "wasm32")]
use instant::Instant;
use serde_json as json;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::{collections::VecDeque, ops::RangeInclusive, time::Duration};

const MINT: Color32 = Color32::from_rgb(79, 240, 192);
const BLUE: Color32 = Color32::from_rgb(60, 200, 255);
const AMBER: Color32 = Color32::from_rgb(255, 192, 74);
const MUTED: Color32 = Color32::from_rgb(150, 156, 170);

const SEND_INTERVAL: Duration = Duration::from_millis(120);
const EDIT_GRACE: Duration = Duration::from_millis(1500);
const TRAIL_LENGTH: usize = 80;

const HANDS: [(GroundHand, &str, &str); 4] = [
    (GroundHand::Either, "Either", "Either"),
    (GroundHand::Left, "Left", "Left"),
    (GroundHand::Right, "Right", "Right"),
    (GroundHand::Both, "Both at once", "Both"),
];
const DIRECTIONS: [(GroundDirection, &str, &str); 3] = [
    (
        GroundDirection::HeadsetForward,
        "Headset forward",
        "HeadsetForward",
    ),
    (GroundDirection::PushOff, "Push-off", "PushOff"),
    (
        GroundDirection::SwingDirection,
        "Swing direction",
        "SwingDirection",
    ),
];
const BUTTONS: [(GroundButton, &str, &str); 5] = [
    (GroundButton::Grip, "Grip", "Grip"),
    (GroundButton::Trigger, "Trigger", "Trigger"),
    (GroundButton::PrimaryButton, "A / X", "PrimaryButton"),
    (GroundButton::SecondaryButton, "B / Y", "SecondaryButton"),
    (GroundButton::StickClick, "Stick click", "StickClick"),
];

fn variant_name<T: PartialEq + Copy>(
    options: &[(T, &str, &'static str)],
    value: T,
) -> &'static str {
    options
        .iter()
        .find(|(option, _, _)| *option == value)
        .map_or(options[0].2, |(_, _, name)| *name)
}

fn ground_path(field: &str) -> Vec<PathSegment> {
    parse_path(&format!("session_settings.ground.{field}")).unwrap()
}

fn number(field: &str, value: f32) -> PathValuePair {
    let rounded = (value as f64 * 1000.0).round() / 1000.0;
    PathValuePair {
        path: ground_path(field),
        value: json::Number::from_f64(rounded).map_or(json::Value::from(0), json::Value::Number),
    }
}

fn integer(field: &str, value: u32) -> PathValuePair {
    PathValuePair {
        path: ground_path(field),
        value: json::Value::from(value),
    }
}

fn boolean(field: &str, value: bool) -> PathValuePair {
    PathValuePair {
        path: ground_path(field),
        value: json::Value::Bool(value),
    }
}

fn variant(field: &str, name: &str) -> PathValuePair {
    PathValuePair {
        path: ground_path(&format!("{field}.variant")),
        value: json::Value::String(name.to_owned()),
    }
}

// Every value except the reset counter, used by "Reset all Ground settings"
fn all_values(config: &GroundConfig) -> Vec<PathValuePair> {
    vec![
        boolean("enabled", config.enabled),
        number("prediction_ms", config.prediction_ms),
        number("world_scale", config.world_scale),
        number("arm_length", config.arm_length),
        boolean("boundary_mover_enabled", config.boundary_mover_enabled),
        number("boundary_threshold", config.boundary_threshold),
        number("boundary_distance", config.boundary_distance),
        number("boundary_cooldown_ms", config.boundary_cooldown_ms),
        variant("boundary_hand", variant_name(&HANDS, config.boundary_hand)),
        variant(
            "boundary_direction",
            variant_name(&DIRECTIONS, config.boundary_direction),
        ),
        boolean(
            "boundary_keep_hands_planted",
            config.boundary_keep_hands_planted,
        ),
        boolean("boundary_follow_pitch", config.boundary_follow_pitch),
        boolean("space_drag_enabled", config.space_drag_enabled),
        variant(
            "space_drag_hand",
            variant_name(&HANDS, config.space_drag_hand),
        ),
        variant(
            "space_drag_button",
            variant_name(&BUTTONS, config.space_drag_button),
        ),
        number("space_drag_strength", config.space_drag_strength),
        boolean("space_drag_vertical", config.space_drag_vertical),
    ]
}

fn choice<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &str, &str)],
    field: &str,
    changes: &mut Vec<PathValuePair>,
) {
    ui.horizontal_wrapped(|ui| {
        for &(option, label, name) in options {
            if ui.selectable_value(value, option, label).clicked() {
                changes.push(variant(field, name));
            }
        }
    });
}

fn slider_cell(
    ui: &mut Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: f64,
    suffix: &str,
    field: &str,
    changes: &mut Vec<PathValuePair>,
) {
    if ui
        .add(Slider::new(value, range).step_by(step).suffix(suffix))
        .changed()
    {
        changes.push(number(field, *value));
    }
}

#[allow(clippy::too_many_arguments)]
fn feature_card(
    ui: &mut Ui,
    title: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: f64,
    suffix: &str,
    default: f32,
    hint: fn(f32) -> String,
    field: &str,
    changes: &mut Vec<PathValuePair>,
) {
    Frame::group(ui.style())
        .fill(theme::DARKER_BG)
        .inner_margin(theme::FRAME_PADDING)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(17.0).strong());
                if (*value - default).abs() > 1e-4 && ui.small_button("Reset").clicked() {
                    *value = default;
                    changes.push(number(field, *value));
                }
            });
            ui.add_space(4.0);
            slider_cell(ui, value, range, step, suffix, field, changes);
            ui.label(RichText::new(hint(*value)).color(MUTED));
        });
}

fn prediction_hint(v: f32) -> String {
    if v <= 0.0 {
        "Off. Hands are where they really are.".into()
    } else {
        format!("Hands lead {v:.0} ms ahead along their swing.")
    }
}

fn world_scale_hint(v: f32) -> String {
    if v < 0.985 {
        "World looks smaller, so you feel bigger.".into()
    } else if v > 1.015 {
        "World looks bigger, so you feel smaller.".into()
    } else {
        "Normal size.".into()
    }
}

fn arm_length_hint(v: f32) -> String {
    if v > 1.005 {
        format!("Arms reach {:.0}% further.", (v - 1.0) * 100.0)
    } else if v < 0.995 {
        format!("Arms reach {:.0}% less.", (1.0 - v) * 100.0)
    } else {
        "Normal reach.".into()
    }
}

fn distance_hint(distance: f32) -> &'static str {
    if distance > 1.5 {
        "Big jumps: games that limit how far your hands can reach (like Gorilla Tag) may still pull you back a little."
    } else {
        ""
    }
}

fn wifi_hint(profile: &str) -> &'static str {
    match profile {
        builtin_schema::WIFI_TERRIBLE => {
            "For the worst Wi-Fi: blurrier, but it keeps moving. Waits longer before getting sharp again so it stops flicking between sharp and stuttery."
        }
        builtin_schema::WIFI_BAD => {
            "Balanced: lowers sharpness instead of stuttering when the Wi-Fi dips."
        }
        builtin_schema::WIFI_GOOD => "Router close and fast: sharpest picture, least delay.",
        builtin_schema::WIFI_USB => {
            "Headset plugged into the PC. Also turn on Wired Connection in the Devices tab."
        }
        _ => "Custom: you've changed some of these settings by hand in the Settings tab.",
    }
}

fn direction_hint(direction: GroundDirection) -> &'static str {
    match direction {
        GroundDirection::HeadsetForward => "Moves you the way your headset is facing.",
        GroundDirection::PushOff => "Moves you opposite your swing, like pushing off the ground.",
        GroundDirection::SwingDirection => "Moves you the way your hand is swinging.",
    }
}

fn speed_bar(ui: &mut Ui, label: &str, speed: f32, threshold: Option<f32>, max: f32) {
    ui.horizontal(|ui| {
        ui.add_sized([90.0, 20.0], Label::new(RichText::new(label).strong()));
        let (rect, _) = ui.allocate_exact_size(vec2(260.0, 12.0), Sense::hover());
        let painter = ui.painter_at(rect.expand(6.0));
        painter.rect_filled(rect, CornerRadius::same(4), Color32::from_gray(48));

        let fraction = (speed / max).clamp(0.0, 1.0);
        let hot = threshold.is_some_and(|t| speed >= t);
        if fraction > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(rect.min, vec2(rect.width() * fraction, rect.height())),
                CornerRadius::same(4),
                if hot { MINT } else { BLUE },
            );
        }
        if let Some(t) = threshold {
            let x = rect.left() + rect.width() * (t / max).clamp(0.0, 1.0);
            painter.add(Shape::line_segment(
                [pos2(x, rect.top() - 5.0), pos2(x, rect.bottom() + 5.0)],
                Stroke::new(2.0, AMBER),
            ));
        }
        ui.label(RichText::new(format!("{speed:4.1} m/s")).monospace());
    });
}

// Top-down view of how far the boundary mover / space drag has moved you
fn draw_map(ui: &mut Ui, trail: &VecDeque<[f32; 2]>, current: [f32; 2]) {
    let size = 150.0;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = size * 0.42;
    let range = trail
        .iter()
        .chain(std::iter::once(&current))
        .map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt() * 1.25)
        .fold(2.0_f32, f32::max);
    let k = radius / range;
    let to_screen = |p: [f32; 2]| pos2(center.x + p[0] * k, center.y + p[1] * k);

    for f in [0.33, 0.66, 1.0] {
        painter.circle(
            center,
            radius * f,
            Color32::TRANSPARENT,
            Stroke::new(1.0, Color32::from_gray(58)),
        );
    }
    let axis = Stroke::new(1.0, Color32::from_gray(42));
    painter.add(Shape::line_segment(
        [
            pos2(center.x, center.y - radius),
            pos2(center.x, center.y + radius),
        ],
        axis,
    ));
    painter.add(Shape::line_segment(
        [
            pos2(center.x - radius, center.y),
            pos2(center.x + radius, center.y),
        ],
        axis,
    ));
    painter.text(
        pos2(center.x, rect.top()),
        Align2::CENTER_TOP,
        format!("{range:.1} m"),
        FontId::monospace(11.0),
        Color32::GRAY,
    );
    painter.circle(center, 3.0, Color32::GRAY, Stroke::NONE);
    if trail.len() > 1 {
        painter.add(Shape::line(
            trail.iter().map(|p| to_screen(*p)).collect(),
            Stroke::new(1.5, BLUE.gamma_multiply(0.6)),
        ));
    }
    painter.circle(to_screen(current), 6.0, MINT, Stroke::NONE);
}

pub struct GroundTab {
    config: Option<GroundConfig>,
    last_edit: Option<Instant>,
    pending: Vec<PathValuePair>,
    last_send: Instant,
    status: GroundStatus,
    status_time: Option<Instant>,
    trail: VecDeque<[f32; 2]>,
    wifi_preset: PresetControl,
    wifi_profile: String,
}

impl GroundTab {
    pub fn new() -> Self {
        Self {
            config: None,
            last_edit: None,
            pending: vec![],
            last_send: Instant::now(),
            status: GroundStatus::default(),
            status_time: None,
            trail: VecDeque::new(),
            wifi_preset: PresetControl::new(builtin_schema::wifi_schema()),
            wifi_profile: String::new(),
        }
    }

    pub fn update_session_settings(&mut self, session_settings: &SessionSettings) {
        if let Ok(settings_json) = json::to_value(session_settings) {
            self.wifi_preset.update_session_settings(&settings_json);
            self.wifi_profile = self.wifi_preset.selected_option().unwrap_or_default();
        }
    }

    pub fn update_settings(&mut self, settings: &Settings) {
        // Don't let the echo of our own change fight a slider that's being dragged
        let editing = self.last_edit.is_some_and(|t| t.elapsed() < EDIT_GRACE);
        if self.config.is_none() || !editing {
            self.config = Some(settings.ground.clone());
        }
    }

    pub fn update_status(&mut self, status: GroundStatus) {
        let point = [status.offset[0], status.offset[2]];
        if point == [0.0, 0.0] {
            self.trail.clear();
        }
        if self.trail.back() != Some(&point) {
            self.trail.push_back(point);
            while self.trail.len() > TRAIL_LENGTH {
                self.trail.pop_front();
            }
        }
        self.status = status;
        self.status_time = Some(Instant::now());
    }

    pub fn ui(&mut self, ui: &mut Ui, connected_to_server: bool) -> Vec<ServerRequest> {
        let mut requests = vec![];
        let Some(mut config) = self.config.clone() else {
            ui.label("Loading settings…");
            return requests;
        };
        let defaults = GroundConfig::default();
        let mut changes = vec![];
        let live = self
            .status_time
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1));
        let status = if live {
            self.status.clone()
        } else {
            GroundStatus {
                offset: self.status.offset,
                boundary_moves: self.status.boundary_moves,
                ..Default::default()
            }
        };
        let mut reset_position = false;
        let mut reset_all = false;

        ScrollArea::new([false, true])
            .id_salt("ground_scroll")
            .show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Reach, speed and movement tweaks applied inside the streamer, so they work in every SteamVR game.",
                    )
                    .color(MUTED),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    if alvr_gui_common::switch(ui, &mut config.enabled).clicked() {
                        changes.push(boolean("enabled", config.enabled));
                    }
                    ui.label(
                        RichText::new(if config.enabled { "Ground on" } else { "Ground off" })
                            .size(18.0)
                            .strong(),
                    );
                    ui.add_space(16.0);
                    let state = if !connected_to_server {
                        RichText::new("SteamVR isn't running. Changes are saved for next time.")
                            .color(MUTED)
                    } else if live {
                        RichText::new("● Live").color(MINT)
                    } else {
                        RichText::new("Waiting for your headset to stream").color(MUTED)
                    };
                    ui.label(state);
                });
                ui.add_space(8.0);

                // ---- live panel ----
                Frame::group(ui.style())
                    .fill(theme::DARKER_BG)
                    .inner_margin(theme::FRAME_PADDING)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                let threshold = config
                                    .boundary_mover_enabled
                                    .then_some(config.boundary_threshold);
                                let max = (config.boundary_threshold * 1.6).max(12.0);
                                speed_bar(ui, "Left hand", status.left_speed, threshold, max);
                                ui.add_space(6.0);
                                speed_bar(ui, "Right hand", status.right_speed, threshold, max);
                                ui.add_space(10.0);
                                let moved = (status.offset[0].powi(2) + status.offset[2].powi(2)).sqrt();
                                ui.label(
                                    RichText::new(format!(
                                        "Moved {moved:.2} m   ·   Boundary moves {}   ·   {}",
                                        status.boundary_moves,
                                        if status.dragging { "Dragging" } else { "Not dragging" }
                                    ))
                                    .monospace(),
                                );
                                ui.add_space(6.0);
                                if ui.button("Reset position").clicked() {
                                    reset_position = true;
                                }
                            });
                            ui.add_space(24.0);
                            draw_map(ui, &self.trail, [status.offset[0], status.offset[2]]);
                        });
                    });
                ui.add_space(10.0);

                // ---- the three sliders ----
                ui.add_enabled_ui(config.enabled, |ui| {
                    ui.columns(3, |columns| {
                        feature_card(
                            &mut columns[0],
                            "Predictions",
                            &mut config.prediction_ms,
                            0.0..=150.0,
                            1.0,
                            " ms",
                            defaults.prediction_ms,
                            prediction_hint,
                            "prediction_ms",
                            &mut changes,
                        );
                        feature_card(
                            &mut columns[1],
                            "World scale",
                            &mut config.world_scale,
                            0.5..=2.0,
                            0.01,
                            "×",
                            defaults.world_scale,
                            world_scale_hint,
                            "world_scale",
                            &mut changes,
                        );
                        feature_card(
                            &mut columns[2],
                            "Arm length",
                            &mut config.arm_length,
                            0.5..=2.0,
                            0.01,
                            "×",
                            defaults.arm_length,
                            arm_length_hint,
                            "arm_length",
                            &mut changes,
                        );
                    });
                    ui.add_space(10.0);

                    // ---- velocity boundary mover ----
                    Frame::group(ui.style())
                        .fill(theme::DARKER_BG)
                        .inner_margin(theme::FRAME_PADDING)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if alvr_gui_common::switch(ui, &mut config.boundary_mover_enabled)
                                    .clicked()
                                {
                                    changes.push(boolean(
                                        "boundary_mover_enabled",
                                        config.boundary_mover_enabled,
                                    ));
                                }
                                ui.label(RichText::new("Velocity boundary mover").size(17.0).strong());
                            });
                            ui.label(
                                RichText::new(
                                    "When a controller moves faster than the threshold, your headset is moved forward instantly, like a short teleport.",
                                )
                                .color(MUTED),
                            );
                            ui.add_space(6.0);
                            ui.add_enabled_ui(config.boundary_mover_enabled, |ui| {
                                Grid::new("ground_boundary_grid")
                                    .num_columns(2)
                                    .spacing([24.0, 10.0])
                                    .show(ui, |ui| {
                                        ui.label("Threshold");
                                        slider_cell(
                                            ui,
                                            &mut config.boundary_threshold,
                                            1.0..=15.0,
                                            0.1,
                                            " m/s",
                                            "boundary_threshold",
                                            &mut changes,
                                        );
                                        ui.end_row();

                                        ui.label("Distance per move");
                                        ui.vertical(|ui| {
                                            slider_cell(
                                                ui,
                                                &mut config.boundary_distance,
                                                0.05..=5.0,
                                                0.01,
                                                " m",
                                                "boundary_distance",
                                                &mut changes,
                                            );
                                            let hint = distance_hint(config.boundary_distance);
                                            if !hint.is_empty() {
                                                ui.label(RichText::new(hint).color(AMBER).size(12.0));
                                            }
                                        });
                                        ui.end_row();

                                        ui.label("Cooldown");
                                        slider_cell(
                                            ui,
                                            &mut config.boundary_cooldown_ms,
                                            50.0..=1500.0,
                                            10.0,
                                            " ms",
                                            "boundary_cooldown_ms",
                                            &mut changes,
                                        );
                                        ui.end_row();

                                        ui.label("Which hand");
                                        choice(
                                            ui,
                                            &mut config.boundary_hand,
                                            &HANDS,
                                            "boundary_hand",
                                            &mut changes,
                                        );
                                        ui.end_row();

                                        ui.label("Move direction");
                                        ui.vertical(|ui| {
                                            choice(
                                                ui,
                                                &mut config.boundary_direction,
                                                &DIRECTIONS,
                                                "boundary_direction",
                                                &mut changes,
                                            );
                                            ui.label(
                                                RichText::new(direction_hint(
                                                    config.boundary_direction,
                                                ))
                                                .color(MUTED),
                                            );
                                        });
                                        ui.end_row();

                                        ui.label("Stop drag-back");
                                        ui.horizontal(|ui| {
                                            if alvr_gui_common::switch(
                                                ui,
                                                &mut config.boundary_keep_hands_planted,
                                            )
                                            .clicked()
                                            {
                                                changes.push(boolean(
                                                    "boundary_keep_hands_planted",
                                                    config.boundary_keep_hands_planted,
                                                ));
                                            }
                                            ui.label(
                                                RichText::new(
                                                    "Headset jumps right away, hands catch up as they swing forward",
                                                )
                                                .color(MUTED),
                                            );
                                        });
                                        ui.end_row();

                                        ui.label("Follow head up/down");
                                        ui.horizontal(|ui| {
                                            if alvr_gui_common::switch(ui, &mut config.boundary_follow_pitch)
                                                .clicked()
                                            {
                                                changes.push(boolean(
                                                    "boundary_follow_pitch",
                                                    config.boundary_follow_pitch,
                                                ));
                                            }
                                            ui.label(
                                                RichText::new("Headset forward also moves you up or down")
                                                    .color(MUTED),
                                            );
                                        });
                                        ui.end_row();
                                    });
                            });
                        });
                    ui.add_space(10.0);

                    // ---- space drag ----
                    Frame::group(ui.style())
                        .fill(theme::DARKER_BG)
                        .inner_margin(theme::FRAME_PADDING)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if alvr_gui_common::switch(ui, &mut config.space_drag_enabled)
                                    .clicked()
                                {
                                    changes.push(boolean(
                                        "space_drag_enabled",
                                        config.space_drag_enabled,
                                    ));
                                }
                                ui.label(RichText::new("Space drag").size(17.0).strong());
                            });
                            ui.label(
                                RichText::new(
                                    "Hold the button and pull the world toward you, like grabbing it. Pull back to go forward, pull down to go up.",
                                )
                                .color(MUTED),
                            );
                            ui.add_space(6.0);
                            ui.add_enabled_ui(config.space_drag_enabled, |ui| {
                                Grid::new("ground_drag_grid")
                                    .num_columns(2)
                                    .spacing([24.0, 10.0])
                                    .show(ui, |ui| {
                                        ui.label("Hand");
                                        choice(
                                            ui,
                                            &mut config.space_drag_hand,
                                            &HANDS[..3],
                                            "space_drag_hand",
                                            &mut changes,
                                        );
                                        ui.end_row();

                                        ui.label("Hold button");
                                        choice(
                                            ui,
                                            &mut config.space_drag_button,
                                            &BUTTONS,
                                            "space_drag_button",
                                            &mut changes,
                                        );
                                        ui.end_row();

                                        ui.label("Strength");
                                        slider_cell(
                                            ui,
                                            &mut config.space_drag_strength,
                                            0.5..=3.0,
                                            0.05,
                                            "×",
                                            "space_drag_strength",
                                            &mut changes,
                                        );
                                        ui.end_row();

                                        ui.label("Up and down");
                                        ui.horizontal(|ui| {
                                            if alvr_gui_common::switch(
                                                ui,
                                                &mut config.space_drag_vertical,
                                            )
                                            .clicked()
                                            {
                                                changes.push(boolean(
                                                    "space_drag_vertical",
                                                    config.space_drag_vertical,
                                                ));
                                            }
                                            ui.label("Drag vertically too");
                                        });
                                        ui.end_row();
                                    });
                            });
                        });
                });

                ui.add_space(10.0);

                // ---- connection ----
                Frame::group(ui.style())
                    .fill(theme::DARKER_BG)
                    .inner_margin(theme::FRAME_PADDING)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Connection").size(17.0).strong());
                        ui.label(
                            RichText::new(
                                "Pick how bad your Wi-Fi is. Sharpness changes straight away; the rest switches over when SteamVR restarts (Restart SteamVR, bottom left).",
                            )
                            .color(MUTED),
                        );
                        ui.add_space(6.0);
                        Grid::new("ground_wifi_grid")
                            .num_columns(2)
                            .spacing([24.0, 10.0])
                            .show(ui, |ui| {
                                let wifi_changes = self.wifi_preset.ui(ui);
                                if !wifi_changes.is_empty() {
                                    requests.push(ServerRequest::SetSessionValues(wifi_changes));
                                }
                                ui.end_row();
                            });
                        ui.label(RichText::new(wifi_hint(&self.wifi_profile)).color(MUTED));
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Reset all Ground settings").clicked() {
                        reset_all = true;
                    }
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Your headset's own boundary still protects you. SteamVR's chaperone won't line up after you've been moved, so use Reset position to snap back.",
                    )
                    .color(MUTED)
                    .size(12.0),
                );
            });

        if reset_position {
            config.reset_counter = config.reset_counter.wrapping_add(1);
            changes.push(integer("reset_counter", config.reset_counter));
            self.trail.clear();
        }
        if reset_all {
            let counter = config.reset_counter;
            config = GroundConfig {
                reset_counter: counter,
                ..GroundConfig::default()
            };
            changes.extend(all_values(&config));
        }

        if !changes.is_empty() {
            self.last_edit = Some(Instant::now());
            for change in changes {
                let key = path_to_string(&change.path);
                self.pending
                    .retain(|pending| path_to_string(&pending.path) != key);
                self.pending.push(change);
            }
        }

        if !self.pending.is_empty() && self.last_send.elapsed() >= SEND_INTERVAL {
            requests.push(ServerRequest::SetSessionValues(std::mem::take(
                &mut self.pending,
            )));
            self.last_send = Instant::now();
        }

        // Keep the live panel moving and make sure queued changes get sent
        ui.ctx().request_repaint_after(Duration::from_millis(100));

        self.config = Some(config);
        requests
    }
}
