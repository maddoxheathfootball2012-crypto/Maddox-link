use super::schema::{
    HigherOrderChoiceOption, HigherOrderChoiceSchema, PresetModifier, PresetSchemaNode,
};
use crate::dashboard::components::presets::schema::PresetModifierOperation;
use settings_schema::ChoiceControlType;
use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
};

fn string_modifier(target_path: &str, value: &str) -> PresetModifier {
    PresetModifier {
        target_path: target_path.into(),
        operation: PresetModifierOperation::Assign(serde_json::Value::String(value.into())),
    }
}
fn num_modifier(target_path: &str, value: &str) -> PresetModifier {
    PresetModifier {
        target_path: target_path.into(),
        operation: PresetModifierOperation::Assign(serde_json::Value::Number(
            serde_json::Number::from_str(value).unwrap(),
        )),
    }
}
fn bool_modifier(target_path: &str, value: bool) -> PresetModifier {
    PresetModifier {
        target_path: target_path.into(),
        operation: PresetModifierOperation::Assign(serde_json::Value::Bool(value)),
    }
}

// Maddox Link: one switch for how the stream copes with the connection.
// "Bad Wi-Fi" matches Maddox Link's defaults, so it shows as selected on a fresh install.
pub const WIFI_TERRIBLE: &str = "Terrible Wi-Fi (most stable)";
pub const WIFI_BAD: &str = "Bad Wi-Fi (smooth)";
pub const WIFI_GOOD: &str = "Good Wi-Fi (sharpest)";
pub const WIFI_USB: &str = "USB cable";

pub fn wifi_schema() -> PresetSchemaNode {
    const ADAPTIVE: &str = "session_settings.video.bitrate.mode.Adaptive";
    const FAST_DROP: &str = "session_settings.video.bitrate.fast_drop";
    const TRANSPORTS: &str = "session_settings.connection.preferred_stream_transports";

    struct Profile {
        name: &'static str,
        saturation: &'static str,
        max_mbps: &'static str,
        min_mbps: &'static str,
        latency_limit_ms: Option<&'static str>,
        buffering_frames: &'static str,
        video_audio_transport: &'static str,
        realtime_transport: &'static str,
        max_queued_frames: &'static str,
        skip_glitched_frames: bool,
        wifi_priority: bool,
        // Wi-Fi dip protection
        dip_spike: &'static str,
        dip_keep: &'static str,
        dip_recovery: &'static str,
        dip_hold_ms: &'static str,
        // Keyframes are several times bigger than normal frames, so on very weak Wi-Fi asking
        // for them back to back causes the next stutter
        min_keyframe_gap_ms: &'static str,
    }

    let profiles = [
        Profile {
            name: WIFI_TERRIBLE,
            saturation: "0.65",
            max_mbps: "50",
            min_mbps: "5",
            latency_limit_ms: Some("6"),
            buffering_frames: "4.0",
            video_audio_transport: "Tcp",
            realtime_transport: "Udp",
            max_queued_frames: "6",
            skip_glitched_frames: true,
            wifi_priority: true,
            dip_spike: "1.5",
            dip_keep: "0.6",
            dip_recovery: "1.08",
            dip_hold_ms: "1500",
            min_keyframe_gap_ms: "300",
        },
        Profile {
            name: WIFI_BAD,
            saturation: "0.8",
            max_mbps: "90",
            min_mbps: "8",
            latency_limit_ms: Some("10"),
            buffering_frames: "3.0",
            video_audio_transport: "Tcp",
            realtime_transport: "Udp",
            max_queued_frames: "6",
            skip_glitched_frames: true,
            wifi_priority: true,
            dip_spike: "1.8",
            dip_keep: "0.7",
            dip_recovery: "1.15",
            dip_hold_ms: "500",
            min_keyframe_gap_ms: "100",
        },
        Profile {
            name: WIFI_GOOD,
            saturation: "0.95",
            max_mbps: "200",
            min_mbps: "20",
            latency_limit_ms: Some("8"),
            buffering_frames: "2.0",
            video_audio_transport: "Udp",
            realtime_transport: "Udp",
            max_queued_frames: "12",
            skip_glitched_frames: false,
            wifi_priority: true,
            dip_spike: "1.8",
            dip_keep: "0.7",
            dip_recovery: "1.15",
            dip_hold_ms: "500",
            min_keyframe_gap_ms: "100",
        },
        Profile {
            name: WIFI_USB,
            saturation: "0.9",
            max_mbps: "200",
            min_mbps: "30",
            latency_limit_ms: None,
            buffering_frames: "2.0",
            // The cable link goes through ADB port forwarding, which only carries TCP
            video_audio_transport: "Tcp",
            realtime_transport: "Tcp",
            max_queued_frames: "6",
            skip_glitched_frames: false,
            wifi_priority: false,
            dip_spike: "1.8",
            dip_keep: "0.7",
            dip_recovery: "1.15",
            dip_hold_ms: "500",
            min_keyframe_gap_ms: "100",
        },
    ];

    let options = profiles
        .iter()
        .map(|p| {
            let mut modifiers = vec![
                string_modifier("session_settings.video.bitrate.mode.variant", "Adaptive"),
                num_modifier(&format!("{ADAPTIVE}.saturation_multiplier"), p.saturation),
                bool_modifier(&format!("{ADAPTIVE}.max_throughput_mbps.enabled"), true),
                num_modifier(
                    &format!("{ADAPTIVE}.max_throughput_mbps.content"),
                    p.max_mbps,
                ),
                bool_modifier(&format!("{ADAPTIVE}.min_throughput_mbps.enabled"), true),
                num_modifier(
                    &format!("{ADAPTIVE}.min_throughput_mbps.content"),
                    p.min_mbps,
                ),
                bool_modifier(
                    &format!("{ADAPTIVE}.max_network_latency_ms.enabled"),
                    p.latency_limit_ms.is_some(),
                ),
                bool_modifier(&format!("{FAST_DROP}.enabled"), true),
                num_modifier(
                    &format!("{FAST_DROP}.content.spike_multiplier"),
                    p.dip_spike,
                ),
                num_modifier(&format!("{FAST_DROP}.content.drop_multiplier"), p.dip_keep),
                num_modifier(
                    &format!("{FAST_DROP}.content.recovery_per_second"),
                    p.dip_recovery,
                ),
                num_modifier(&format!("{FAST_DROP}.content.hold_ms"), p.dip_hold_ms),
                num_modifier(
                    "session_settings.video.max_buffering_frames",
                    p.buffering_frames,
                ),
                num_modifier(
                    "session_settings.connection.max_queued_server_video_frames",
                    p.max_queued_frames,
                ),
                bool_modifier(
                    "session_settings.connection.avoid_video_glitching",
                    p.skip_glitched_frames,
                ),
                num_modifier(
                    "session_settings.connection.minimum_idr_interval_ms",
                    p.min_keyframe_gap_ms,
                ),
                bool_modifier("session_settings.connection.dscp.set", p.wifi_priority),
            ];
            if let Some(ms) = p.latency_limit_ms {
                modifiers.push(num_modifier(
                    &format!("{ADAPTIVE}.max_network_latency_ms.content"),
                    ms,
                ));
            }
            for stream in ["video", "game_audio", "microphone"] {
                modifiers.push(string_modifier(
                    &format!("{TRANSPORTS}.{stream}.variant"),
                    p.video_audio_transport,
                ));
            }
            for stream in ["tracking", "haptics", "statistics"] {
                modifiers.push(string_modifier(
                    &format!("{TRANSPORTS}.{stream}.variant"),
                    p.realtime_transport,
                ));
            }

            HigherOrderChoiceOption {
                display_name: p.name.into(),
                modifiers,
                content: None,
            }
        })
        .collect();

    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Wi-Fi".into(),
        strings: [(
            "help".into(),
            "Terrible Wi-Fi keeps the picture moving on the weakest connections: lower sharpness, \
a bigger safety buffer, and it waits longer before getting sharp again so it stops see-sawing. \
Bad Wi-Fi is the balanced default. \
USB cable needs the headset plugged in with USB debugging on, and Wired Connection turned on in the Devices tab."
                .into(),
        )]
        .into_iter()
        .collect(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options,
        default_option_display_name: WIFI_BAD.into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

pub fn resolution_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Resolution".into(),
        strings: [(
            "help".into(),
            "Choosing too high resolution (commonly 'High (width: 5184)') may result in high latency or black screen.".into(),
        )]
        .into_iter()
        .collect(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options: [
            ("Very Low (width: 3072)", "1536"),
            ("Low (width: 3712)", "1856"),
            ("Medium (width: 4288)", "2144"),
            ("High (width: 5184)", "2592"),
            ("Ultra (width: 5632)", "2816"),
            ("Extreme (width: 6080)", "3040"),
        ]
        .into_iter()
        .map(|(key, value)| HigherOrderChoiceOption {
            display_name: key.into(),
            modifiers: [
                string_modifier(
                    "session_settings.video.transcoding_view_resolution.variant",
                    "Absolute",
                ),
                num_modifier(
                    "session_settings.video.transcoding_view_resolution.Absolute.width",
                    value,
                ),
                bool_modifier(
                    "session_settings.video.transcoding_view_resolution.Absolute.height.set",
                    false,
                ),
                string_modifier(
                    "session_settings.video.emulated_headset_view_resolution.variant",
                    "Absolute",
                ),
                num_modifier(
                    "session_settings.video.emulated_headset_view_resolution.Absolute.width",
                    value,
                ),
                bool_modifier(
                    "session_settings.video.emulated_headset_view_resolution.Absolute.height.set",
                    false,
                ),
            ]
            .into_iter()
            .collect(),
            content: None,
        })
        .collect(),
        default_option_display_name: "Medium (width: 4288)".into(),
        gui: ChoiceControlType::Dropdown,
    })
}

pub fn framerate_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Preferred framerate".into(),
        strings: HashMap::new(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options: [60, 72, 80, 90, 120]
            .into_iter()
            .map(|framerate| HigherOrderChoiceOption {
                display_name: format!("{framerate}Hz"),
                modifiers: [num_modifier(
                    "session_settings.video.preferred_fps",
                    &format!("{:?}", framerate as f32),
                )]
                .into_iter()
                .collect(),
                content: None,
            })
            .collect(),
        default_option_display_name: "72Hz".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

pub fn codec_preset_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Codec preset".into(),
        strings: [
            (
            "notice".into(),
            "AV1 encoding is only supported on RDNA3, Ada Lovelace, Intel ARC or newer GPUs (AMD RX 7xxx+ , NVIDIA RTX 40xx+, Intel ARC)
and on headsets that have XR2 Gen 2 onboard (Quest 3, Pico 4 Ultra).\n
H264 encoding is currently NOT supported on Intel ARC GPUs on Windows."
                .into(),
            ),
        ]
        .into_iter()
        .collect(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options: [("H264", "H264"), ("HEVC", "Hevc"), ("AV1", "AV1")]
            .into_iter()
            .map(|(key, val_codec)| HigherOrderChoiceOption {
                display_name: key.into(),
                modifiers: [string_modifier(
                    "session_settings.video.preferred_codec.variant",
                    val_codec,
                )]
                .into_iter()
                .collect(),
                content: None,
            })
            .collect(),
        default_option_display_name: "HEVC".into(), // Maddox Link default
        gui: ChoiceControlType::ButtonGroup,
    })
}

pub fn encoder_preset_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Encoder preset".into(),
        strings: [(
            "help".into(),
            "Selecting a quality too high may result in stuttering or still image!".into(),
        )]
        .into_iter()
        .collect(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options: [
            ("Speed", "Speed", "P1"),
            ("Balanced", "Balanced", "P3"),
            ("Quality", "Quality", "P5"),
        ]
        .into_iter()
        .map(|(key, val_amd, val_nv)| HigherOrderChoiceOption {
            display_name: key.into(),
            modifiers: [
                string_modifier(
                    "session_settings.video.encoder_config.nvenc.quality_preset.variant",
                    val_nv,
                ),
                string_modifier(
                    "session_settings.video.encoder_config.quality_preset.variant",
                    val_amd,
                ),
            ]
            .into_iter()
            .collect(),
            content: None,
        })
        .collect(),
        default_option_display_name: "Speed".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

pub fn foveation_preset_schema() -> PresetSchemaNode {
    const PREFIX: &str = "session_settings.video.foveated_encoding";
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Foveation preset".into(),
        strings: [(
            "help".into(),
            "Foveation affects pixelation on the edges of \
            the screen and significantly reduces codec latency. 
It is not recommended to fully disable it, as it may cause \
shutterring and high encode/decode latency!"
                .into(),
        )]
        .into_iter()
        .collect(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options: [
            ("Light", [0.80, 0.80], [8.0, 8.0]),
            ("Medium", [0.66, 0.60], [6.0, 6.0]),
            ("High", [0.45, 0.40], [4.0, 5.0]),
        ]
        .into_iter()
        .map(|(key, center_size, edge_ratio)| {
            let [center_size_x, center_size_y] = center_size;
            let [edge_ratio_x, edge_ratio_y] = edge_ratio;

            HigherOrderChoiceOption {
                display_name: key.into(),
                modifiers: [
                    bool_modifier(&format!("{PREFIX}.enabled"), true),
                    num_modifier(
                        &format!("{PREFIX}.content.center_size.content[0]"),
                        &center_size_x.to_string(),
                    ),
                    num_modifier(
                        &format!("{PREFIX}.content.center_size.content[1]"),
                        &center_size_y.to_string(),
                    ),
                    num_modifier(
                        &format!("{PREFIX}.content.edge_ratio.content[0]"),
                        &edge_ratio_x.to_string(),
                    ),
                    num_modifier(
                        &format!("{PREFIX}.content.edge_ratio.content[1]"),
                        &edge_ratio_y.to_string(),
                    ),
                ]
                .into_iter()
                .collect(),
                content: None,
            }
        })
        .collect(),
        default_option_display_name: "High".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

#[cfg(target_os = "linux")]
pub fn game_audio_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Headset speaker".into(),
        strings: HashMap::new(),
        flags: HashSet::new(),
        options: [
            HigherOrderChoiceOption {
                display_name: "Disabled".into(),
                modifiers: vec![bool_modifier(
                    "session_settings.audio.game_audio.enabled",
                    false,
                )],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "Enabled".into(),
                modifiers: vec![bool_modifier(
                    "session_settings.audio.game_audio.enabled",
                    true,
                )],
                content: None,
            },
        ]
        .into_iter()
        .collect(),
        default_option_display_name: "Enabled".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

#[cfg(target_os = "linux")]
pub fn microphone_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Headset microphone".into(),
        strings: HashMap::new(),
        flags: HashSet::new(),
        options: [
            HigherOrderChoiceOption {
                display_name: "Disabled".into(),
                modifiers: vec![bool_modifier(
                    "session_settings.audio.microphone.enabled",
                    false,
                )],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "Enabled".into(),
                modifiers: vec![bool_modifier(
                    "session_settings.audio.microphone.enabled",
                    true,
                )],
                content: None,
            },
        ]
        .into_iter()
        .collect(),
        default_option_display_name: "Enabled".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

#[cfg(not(target_os = "linux"))]
pub fn game_audio_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Headset speaker".into(),
        strings: [(
            "notice".into(),
            "You can change the default audio device from the system taskbar tray (bottom right)"
                .into(),
        )]
        .into_iter()
        .collect(),
        flags: HashSet::new(),
        options: vec![
            HigherOrderChoiceOption {
                display_name: "Disabled".into(),
                modifiers: vec![bool_modifier(
                    "session_settings.audio.game_audio.enabled",
                    false,
                )],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "System Default".to_owned(),
                modifiers: vec![
                    bool_modifier("session_settings.audio.game_audio.enabled", true),
                    bool_modifier(
                        "session_settings.audio.game_audio.content.device.set",
                        false,
                    ),
                ],
                content: None,
            },
        ]
        .into_iter()
        .collect(),
        default_option_display_name: "System Default".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

#[cfg(not(target_os = "linux"))]
pub fn microphone_schema() -> PresetSchemaNode {
    let mut microhone_options = vec![HigherOrderChoiceOption {
        display_name: "Disabled".to_owned(),
        modifiers: vec![bool_modifier(
            "session_settings.audio.microphone.enabled",
            false,
        )],
        content: None,
    }];

    if cfg!(windows) {
        for (key, display_name) in [
            ("Automatic", "Automatic"),
            ("VAC", "Virtual Audio Cable"),
            ("VBCable", "VB Cable"),
            ("VoiceMeeter", "VoiceMeeter"),
            ("VoiceMeeterAux", "VoiceMeeter Aux"),
            ("VoiceMeeterVaio3", "VoiceMeeter VAIO3"),
        ] {
            microhone_options.push(HigherOrderChoiceOption {
                display_name: display_name.into(),
                modifiers: vec![
                    bool_modifier("session_settings.audio.microphone.enabled", true),
                    string_modifier(
                        "session_settings.audio.microphone.content.devices.variant",
                        key,
                    ),
                ],
                content: None,
            })
        }
    }

    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Headset microphone".into(),
        strings: HashMap::new(),
        flags: HashSet::new(),
        options: microhone_options.into_iter().collect(),
        default_option_display_name: "Disabled".into(),
        gui: ChoiceControlType::Dropdown,
    })
}

pub fn hand_tracking_interaction_schema() -> PresetSchemaNode {
    const HELP: &str = r"Disabled: hands cannot emulate buttons. Useful for using Joy-Cons or other non-native controllers.
SteamVR Input 2.0: create separate SteamVR devices for hand tracking.
ALVR bindings: use ALVR hand tracking button bindings. Check the wiki for help.
";

    const PREFIX: &str = "session_settings.headset.controllers.content";

    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Hand tracking interaction".into(),
        strings: [("help".into(), HELP.into())].into_iter().collect(),
        flags: ["steamvr-restart".into()].into_iter().collect(),
        options: [
            HigherOrderChoiceOption {
                display_name: "Disabled".into(),
                modifiers: vec![
                    bool_modifier("session_settings.headset.controllers.enabled", true),
                    bool_modifier(
                        &format!("{PREFIX}.hand_skeleton.content.steamvr_input_2_0"),
                        false,
                    ),
                    bool_modifier(
                        &format!("{PREFIX}.hand_tracking_interaction.enabled"),
                        false,
                    ),
                ],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "SteamVR Input 2.0".into(),
                modifiers: vec![
                    bool_modifier("session_settings.headset.controllers.enabled", true),
                    bool_modifier(&format!("{PREFIX}.hand_skeleton.enabled"), true),
                    bool_modifier(
                        &format!("{PREFIX}.hand_skeleton.content.steamvr_input_2_0"),
                        true,
                    ),
                    bool_modifier(
                        &format!("{PREFIX}.hand_tracking_interaction.enabled"),
                        false,
                    ),
                ],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "ALVR bindings".into(),
                modifiers: vec![
                    bool_modifier("session_settings.headset.controllers.enabled", true),
                    bool_modifier(
                        &format!("{PREFIX}.hand_skeleton.content.steamvr_input_2_0"),
                        false,
                    ),
                    bool_modifier(&format!("{PREFIX}.hand_tracking_interaction.enabled"), true),
                ],
                content: None,
            },
        ]
        .into_iter()
        .collect(),
        default_option_display_name: "SteamVR Input 2.0".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}

pub fn eye_face_tracking_schema() -> PresetSchemaNode {
    PresetSchemaNode::HigherOrderChoice(HigherOrderChoiceSchema {
        name: "Eye and face tracking".into(),
        strings: HashMap::new(),
        flags: HashSet::new(),
        options: [
            HigherOrderChoiceOption {
                display_name: "Disabled".into(),
                modifiers: vec![bool_modifier(
                    "session_settings.headset.face_tracking.enabled",
                    false,
                )],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "VRChat Eye OSC".into(),
                modifiers: vec![
                    bool_modifier("session_settings.headset.face_tracking.enabled", true),
                    bool_modifier(
                        "session_settings.headset.face_tracking.content.sink.social_presence.enabled",
                        true,
                    ),
                    string_modifier(
                        "session_settings.headset.face_tracking.content.sink.social_presence.content.variant",
                        "VrchatEyeOsc",
                    ),
                ],
                content: None,
            },
            HigherOrderChoiceOption {
                display_name: "VRCFaceTracking".into(),
                modifiers: vec![
                    bool_modifier("session_settings.headset.face_tracking.enabled", true),
                    bool_modifier(
                        "session_settings.headset.face_tracking.content.sink.social_presence.enabled",
                        true,
                    ),
                    string_modifier(
                        "session_settings.headset.face_tracking.content.sink.social_presence.content.variant",
                        "VrcFaceTracking",
                    ),
                ],
                content: None,
            },
        ]
        .into_iter()
        .collect(),
        default_option_display_name: "Disabled".into(),
        gui: ChoiceControlType::ButtonGroup,
    })
}
