//! ddcatlas — probe panel prototype.
//!
//! M0 scaffold: the interaction model is real, the display behind it is
//! simulated. No DDC channel is opened, so this binary cannot black out a
//! monitor. See docs/probe-panel.md for the reasoning behind the interaction.

mod probe;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([576.0, 624.0])
            .with_min_inner_size([520.0, 560.0])
            .with_title("ddcatlas — probe panel (simulated display)")
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        "ddcatlas",
        options,
        Box::new(|cc| Ok(Box::new(ui::ProbeApp::new(cc)))),
    )
}
