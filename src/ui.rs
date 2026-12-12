//! The probe panel. This file is a sensor, not a decision maker: it renders the
//! current experiment, collects one observation, and hands it to `probe::Probe`.
//!
//! Deliberately plain. Every pixel spent on styling is a pixel not spent on
//! making the question unambiguous, and the operator is looking at this while
//! another display is changing under them.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, Sense,
    Stroke, StrokeKind,
};

use crate::probe::{Answer, Probe, Verdict};

const BG: Color32 = Color32::from_rgb(0xF1, 0xF4, 0xF9);
const CARD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const ROW: Color32 = Color32::from_rgb(0xF7, 0xF9, 0xFC);
const ROW_HOVER: Color32 = Color32::from_rgb(0xE7, 0xEE, 0xFB);
const CHIP: Color32 = Color32::from_rgb(0xEC, 0xF1, 0xF8);
const BORDER: Color32 = Color32::from_rgb(0xDB, 0xE2, 0xEC);
const TEXT: Color32 = Color32::from_rgb(0x1B, 0x23, 0x30);
const MUTED: Color32 = Color32::from_rgb(0x6A, 0x75, 0x85);
const ACCENT: Color32 = Color32::from_rgb(0x2E, 0x66, 0xDA);
const GREEN: Color32 = Color32::from_rgb(0x1B, 0x87, 0x55);
const AMBER: Color32 = Color32::from_rgb(0xA8, 0x63, 0x0C);
const RED: Color32 = Color32::from_rgb(0xC0, 0x39, 0x2B);

enum Action {
    Answer(Answer),
    Next,
    Abort,
    Restart,
}

pub struct ProbeApp {
    probe: Probe,
}

impl ProbeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        style(&cc.egui_ctx);
        cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        Self {
            probe: Probe::new(),
        }
    }

    /// `key_pressed` rather than `consume_key`: the panel never takes widget
    /// focus, and consumed-event matching does not fire in that state. The
    /// limitation is real — keys work while this window has OS focus, and the
    /// M0 build replaces this with a registered global hotkey, which is what
    /// docs/probe-panel.md requires.
    fn keys(&mut self, ctx: &egui::Context) {
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));

        if escape && !self.probe.finished {
            self.probe.abort();
            return;
        }
        if enter && !self.probe.awaiting {
            self.probe.advance();
            return;
        }
        if !self.probe.awaiting {
            return;
        }

        let answer = ctx.input(|i| {
            Answer::ALL.into_iter().find(|answer| match answer {
                Answer::Dark => i.key_pressed(egui::Key::Y),
                Answer::OtherMachine => i.key_pressed(egui::Key::D),
                Answer::Unchanged => i.key_pressed(egui::Key::N),
            })
        });
        if let Some(answer) = answer {
            self.probe.answer(answer);
        }
    }
}

impl eframe::App for ProbeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.probe.tick(Instant::now());
        self.keys(ctx);
        if self.probe.awaiting {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut action: Option<Action> = None;
        {
            let probe = &self.probe;
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BG).inner_margin(Margin::same(22)))
                .show(root, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    header(ui, probe);
                    ui.add_space(14.0);
                    card(ui, probe, &mut action);
                    if !probe.log.is_empty() && !probe.show_summary {
                        ui.add_space(10.0);
                        transcript(ui, probe);
                    }
                });
        }

        match action {
            Some(Action::Answer(a)) => self.probe.answer(a),
            Some(Action::Next) => self.probe.advance(),
            Some(Action::Abort) => self.probe.abort(),
            Some(Action::Restart) => self.probe.restart(),
            None => {}
        }
    }
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.override_text_color = Some(TEXT);
    ctx.set_visuals(visuals);
}

fn header(ui: &mut egui::Ui, probe: &Probe) {
    ui.horizontal(|ui| {
        let counter = if probe.show_summary {
            "profile complete".to_string()
        } else if probe.finished {
            format!("{} of {} answered", probe.log.len(), probe.plan.len())
        } else {
            format!("Experiment {} of {}", probe.step_number(), probe.plan.len())
        };
        ui.label(RichText::new(counter).size(11.0).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new("pinned to primary display")
                    .size(11.0)
                    .color(MUTED),
            );
        });
    });

    ui.add_space(8.0);
    let width = ui.available_width();
    let gap = 4.0;
    let count = probe.plan.len();
    let segment = (width - gap * (count.saturating_sub(1)) as f32) / count as f32;
    let filled = if probe.finished { count } else { probe.cursor };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for index in 0..count {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(segment, 3.0), Sense::hover());
            let color = if index < filled { ACCENT } else { BORDER };
            ui.painter().rect_filled(rect, CornerRadius::same(2), color);
        }
    });
}

fn card(ui: &mut egui::Ui, probe: &Probe, action: &mut Option<Action>) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            let subtitle = if probe.show_summary {
                format!("{}   ·   profile ready", probe.display)
            } else {
                format!(
                    "{}   ·   writing 0x60 = {}",
                    probe.display, probe.write_value
                )
            };
            ui.label(RichText::new(subtitle).size(11.0).color(MUTED));
            ui.add_space(8.0);

            if probe.show_summary {
                summary(ui, probe, action);
            } else if probe.awaiting {
                question(ui, action);
                ui.add_space(6.0);
                for answer in Answer::ALL {
                    let response = row(ui, answer.key(), answer.title(), answer.detail());
                    if response.clicked() {
                        *action = Some(Action::Answer(answer));
                    }
                    ui.add_space(6.0);
                }
            } else {
                verdict_block(ui, probe);
                ui.add_space(10.0);
                let label = if probe.finished {
                    "Finish and save profile"
                } else {
                    "Next experiment"
                };
                if row(ui, "↵", label, "recorded, move on").clicked() {
                    *action = Some(Action::Next);
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            footer(ui, probe, action);
        });
}

fn question(ui: &mut egui::Ui, _action: &mut Option<Action>) {
    ui.label(
        RichText::new("Turn your head to the 34-inch display.")
            .size(17.0)
            .color(TEXT),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "What is on it right now? Answer what you actually see, not what you expect \
             — a wrong answer here becomes a wrong profile later.",
        )
        .size(11.5)
        .color(MUTED),
    );
    ui.add_space(10.0);
}

fn verdict_block(ui: &mut egui::Ui, probe: &Probe) {
    let Some(entry) = probe.log.last() else {
        return;
    };
    let (tone, fill) = match entry.verdict {
        Verdict::AcceptedEmpty => (ACCENT, Color32::from_rgb(0xEC, 0xF2, 0xFD)),
        Verdict::HandoffTarget => (GREEN, Color32::from_rgb(0xE9, 0xF6, 0xEF)),
        Verdict::Ignored => (AMBER, Color32::from_rgb(0xFB, 0xF2, 0xE4)),
        Verdict::Contradiction => (RED, Color32::from_rgb(0xFB, 0xEC, 0xEA)),
        Verdict::Timeout | Verdict::Aborted => (MUTED, Color32::from_rgb(0xF2, 0xF4, 0xF7)),
    };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!(
                    "0x60 = {}  ·  {}",
                    entry.value,
                    entry.verdict.title()
                ))
                .size(13.0)
                .color(tone),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(entry.verdict.detail())
                    .size(11.5)
                    .color(MUTED),
            );
        });
}

fn summary(ui: &mut egui::Ui, probe: &Probe, action: &mut Option<Action>) {
    let established = probe.established().len();
    let rejected = probe
        .log
        .iter()
        .filter(|e| e.verdict == Verdict::Ignored)
        .count();
    ui.label(
        RichText::new(format!(
            "{} value(s) established, {} rejected.",
            established, rejected
        ))
        .size(17.0)
        .color(TEXT),
    );
    ui.add_space(8.0);

    if let Some(value) = probe.handoff {
        ui.label(
            RichText::new(format!("handoff target  →  0x60 = {}", value))
                .size(12.0)
                .color(GREEN),
        );
        ui.add_space(8.0);
    }

    ui.spacing_mut().item_spacing.y = 3.0;
    for entry in &probe.log {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            column(ui, 96.0, |ui| {
                ui.label(
                    RichText::new(format!("0x60 = {}", entry.value))
                        .size(11.0)
                        .monospace()
                        .color(MUTED),
                );
            });
            column(ui, 272.0, |ui| {
                ui.label(RichText::new(entry.verdict.title()).size(11.0).color(
                    if entry.verdict.is_positive() {
                        TEXT
                    } else if entry.verdict.is_bad() {
                        AMBER
                    } else {
                        MUTED
                    },
                ));
            });
            ui.label(
                RichText::new(format!("readback {}", entry.readback))
                    .size(11.0)
                    .monospace()
                    .color(MUTED),
            );
        });
    }
    ui.spacing_mut().item_spacing.y = 8.0;

    ui.add_space(12.0);
    if row(
        ui,
        "R",
        "Run it again",
        "resets the simulation to its initial state",
    )
    .clicked()
    {
        *action = Some(Action::Restart);
    }
}

fn footer(ui: &mut egui::Ui, probe: &Probe, action: &mut Option<Action>) {
    ui.horizontal(|ui| {
        let detail = if probe.awaiting {
            let left = probe.seconds_left().unwrap_or(0);
            format!(
                "write 0x60={}  ·  readback {}  ·  watchdog {}s",
                probe.write_value, probe.readback, left
            )
        } else {
            format!("baseline 0x60={}  ·  no pending write", probe.baseline)
        };
        ui.label(RichText::new(detail).size(10.5).color(MUTED).monospace());

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !probe.finished
                && ui
                    .add(
                        egui::Button::new(RichText::new("esc  abort").size(10.5).color(MUTED))
                            .fill(BG)
                            .stroke(Stroke::new(1.0, BORDER)),
                    )
                    .clicked()
            {
                *action = Some(Action::Abort);
            }
        });
    });
}

fn transcript(ui: &mut egui::Ui, probe: &Probe) {
    ui.label(
        RichText::new("transcript  —  append-only, this is what --report prints")
            .size(10.5)
            .color(MUTED),
    );
    ui.add_space(4.0);
    for entry in &probe.log {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
            let color = if entry.verdict.is_positive() {
                GREEN
            } else if entry.verdict.is_bad() {
                AMBER
            } else {
                MUTED
            };
            ui.painter().rect_filled(rect, CornerRadius::same(1), color);
            let answer = entry
                .answer
                .map(|a| a.key().to_string())
                .unwrap_or_else(|| "-".to_string());
            ui.label(
                RichText::new(format!(
                    "0x60={:<3}  answer {:<2}  → {}",
                    entry.value,
                    answer,
                    entry.verdict.title()
                ))
                .size(10.5)
                .color(MUTED)
                .monospace(),
            );
        });
    }
}

/// Fixed-width, left-aligned cell. Used instead of space-padded strings: the
/// transcript is read as a table, and proportional fonts make padding lie.
fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 15.0),
        Layout::left_to_right(Align::Center),
        add,
    );
}

/// One answer row: key chip, primary label, secondary explanation.
fn row(ui: &mut egui::Ui, key: &str, title: &str, detail: &str) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 52.0), Sense::click());
    let background = if response.hovered() { ROW_HOVER } else { ROW };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), background);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );

    let chip = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        egui::vec2(22.0, 22.0),
    );
    painter.rect_filled(chip, CornerRadius::same(5), CHIP);
    painter.text(
        chip.center(),
        Align2::CENTER_CENTER,
        key,
        FontId::monospace(10.5),
        MUTED,
    );

    let text_x = chip.right() + 12.0;
    painter.text(
        egui::pos2(text_x, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        TEXT,
    );
    painter.text(
        egui::pos2(text_x, rect.center().y + 8.5),
        Align2::LEFT_CENTER,
        detail,
        FontId::proportional(10.5),
        MUTED,
    );

    response
}
