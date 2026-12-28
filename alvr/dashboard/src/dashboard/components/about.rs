use alvr_common::ALVR_VERSION;
use alvr_gui_common::theme;
use eframe::egui::{Frame, RichText, ScrollArea, Ui};

pub fn about_tab_ui(ui: &mut Ui) {
    ui.label(RichText::new("Maddox Link").size(30.0));
    ui.label(format!(
        "PC VR streaming for Pico 4 and Quest 2 with the Ground tab. Built on ALVR v{} (MIT licence).",
        *ALVR_VERSION
    ));
    ui.add_space(10.0);
    ui.label("ALVR, which Maddox Link is built on:");
    ui.hyperlink_to("Visit us on GitHub", "https://github.com/alvr-org/ALVR");
    ui.hyperlink_to("Join us on Discord", "https://discord.gg/ALVR");
    ui.hyperlink_to(
        "Latest release",
        "https://github.com/alvr-org/ALVR/releases/latest",
    );
    ui.hyperlink_to(
        "Donate to ALVR on Open Collective",
        "https://opencollective.com/alvr",
    );
    ui.add_space(10.0);
    ui.label("License:");
    Frame::group(ui.style())
        .fill(theme::DARKER_BG)
        .inner_margin(theme::FRAME_PADDING)
        .show(ui, |ui| {
            ScrollArea::new([false, true])
                .id_salt("license_scroll")
                .show(ui, |ui| ui.label(include_str!("../../../../../LICENSE")))
        });
}
