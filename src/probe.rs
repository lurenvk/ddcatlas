//! Probe state machine and the fake panel behind it.
//!
//! This module is the engine. It owns the experiment plan, the verdicts, and
//! the transcript. It knows nothing about egui and nothing about real hardware:
//! a simulated display stands in for the monitor so the interaction can be
//! evaluated before any IO exists.
//!
//! The split matters. `ui.rs` is a sensor that reports what the operator saw;
//! the verdict below is derived from that report *and* the register readback.
//! Swapping the sensor (camera in M2, real DDC channel in M0) leaves this file
//! untouched.

use std::time::{Duration, Instant};

/// How long the panel waits for an answer before it assumes the operator walked
/// away, treats the experiment as inconclusive, and restores the source.
pub const WATCHDOG: Duration = Duration::from_secs(8);

/// VCP code for input source selection. Named here rather than inlined so the
/// transcript and the UI print the same register the engine writes.
#[allow(dead_code)]
pub const VCP_INPUT_SOURCE: u8 = 0x60;

/// What the operator reports seeing. Deliberately three states, never a yes/no:
/// "dark" and "another machine" are both successful switches with opposite
/// meanings, and collapsing them produces wrong profiles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Dark,
    OtherMachine,
    Unchanged,
}

impl Answer {
    pub const ALL: [Answer; 3] = [Answer::Dark, Answer::OtherMachine, Answer::Unchanged];

    pub fn key(self) -> &'static str {
        match self {
            Answer::Dark => "Y",
            Answer::OtherMachine => "D",
            Answer::Unchanged => "N",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Answer::Dark => "Black, or a no-signal prompt",
            Answer::OtherMachine => "Another computer's desktop",
            Answer::Unchanged => "Nothing changed, still this desktop",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Answer::Dark => "the input exists, nothing is driving it",
            Answer::OtherMachine => "the second machine's picture appeared",
            Answer::Unchanged => "the write had no visible effect",
        }
    }

    fn verdict(self) -> Verdict {
        match self {
            Answer::Dark => Verdict::AcceptedEmpty,
            Answer::OtherMachine => Verdict::HandoffTarget,
            Answer::Unchanged => Verdict::Contradiction,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    AcceptedEmpty,
    HandoffTarget,
    Ignored,
    Contradiction,
    Timeout,
    Aborted,
}

impl Verdict {
    pub fn title(self) -> &'static str {
        match self {
            Verdict::AcceptedEmpty => "Valid input, currently empty",
            Verdict::HandoffTarget => "This is the second machine's port",
            Verdict::Ignored => "Silently ignored",
            Verdict::Contradiction => "Report contradicts the readback",
            Verdict::Timeout => "No answer, rolled back",
            Verdict::Aborted => "Aborted by operator",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Verdict::AcceptedEmpty => {
                "Readback changed and the screen went dark. An accepted value with \
                 no signal behind it."
            }
            Verdict::HandoffTarget => {
                "Readback changed and a different desktop appeared. Probing stops \
                 here; this value is what the handoff will use."
            }
            Verdict::Ignored => {
                "Readback never moved. The write was accepted by the OS and \
                 discarded by the display. No probe of this value will ever work."
            }
            Verdict::Contradiction => {
                "Readback changed but nothing changed on screen. Either the \
                 register is a stub that echoes writes, or this answer is wrong. \
                 Re-run before recording anything."
            }
            Verdict::Timeout => {
                "No answer within the window, so the previous source was restored. \
                 Recorded as inconclusive, not as a rejection."
            }
            Verdict::Aborted => {
                "The run was stopped and the previous source restored. This entry \
                 is kept so the transcript shows where it stopped."
            }
        }
    }

    pub fn is_positive(self) -> bool {
        matches!(self, Verdict::AcceptedEmpty | Verdict::HandoffTarget)
    }

    pub fn is_bad(self) -> bool {
        matches!(self, Verdict::Contradiction | Verdict::Ignored)
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub value: u16,
    pub readback: u16,
    pub answer: Option<Answer>,
    pub verdict: Verdict,
}

pub struct Probe {
    pub display: &'static str,
    pub plan: Vec<u16>,
    pub cursor: usize,
    pub baseline: u16,
    pub write_value: u16,
    pub readback: u16,
    pub log: Vec<Entry>,
    pub awaiting: bool,
    pub finished: bool,
    /// Set only when the operator has acknowledged the final verdict. The
    /// summary is never shown on top of an unread result.
    pub show_summary: bool,
    pub handoff: Option<u16>,
    deadline: Option<Instant>,
    sim: Sim,
}

impl Probe {
    pub fn new() -> Self {
        let mut probe = Self {
            display: "Huawei MateView GT 34",
            plan: vec![17, 19, 18],
            cursor: 0,
            baseline: 15,
            write_value: 15,
            readback: 15,
            log: Vec::new(),
            awaiting: false,
            finished: false,
            show_summary: false,
            handoff: None,
            deadline: None,
            sim: Sim::new(15),
        };
        probe.begin_step();
        probe
    }

    fn begin_step(&mut self) {
        let value = self.plan[self.cursor];
        self.write_value = value;
        self.readback = self.sim.write(value);
        self.awaiting = true;
        self.deadline = Some(Instant::now() + WATCHDOG);
    }

    /// Record what the operator saw. The verdict is never taken from the answer
    /// alone: a report that disagrees with the readback is a contradiction, not
    /// a result, and the transcript says so.
    pub fn answer(&mut self, answer: Answer) {
        if !self.awaiting {
            return;
        }
        let verdict = if self.readback != self.write_value {
            Verdict::Ignored
        } else {
            answer.verdict()
        };
        self.record(Some(answer), verdict);
        self.awaiting = false;
        self.deadline = None;
        if verdict == Verdict::HandoffTarget {
            self.handoff = Some(self.write_value);
            self.finished = true;
        }
    }

    pub fn advance(&mut self) {
        if self.awaiting {
            return;
        }
        if self.finished {
            self.show_summary = true;
            return;
        }
        self.cursor += 1;
        if self.cursor >= self.plan.len() {
            self.finished = true;
        } else {
            self.begin_step();
        }
    }

    pub fn abort(&mut self) {
        if self.awaiting {
            self.record(None, Verdict::Aborted);
        }
        self.sim.restore(self.baseline);
        self.readback = self.baseline;
        self.awaiting = false;
        self.deadline = None;
        self.finished = true;
    }

    pub fn restart(&mut self) {
        *self = Self::new();
    }

    /// Drive the watchdog. Called once per frame.
    pub fn tick(&mut self, now: Instant) {
        if !self.awaiting {
            return;
        }
        if let Some(deadline) = self.deadline {
            if now >= deadline {
                self.record(None, Verdict::Timeout);
                self.sim.restore(self.baseline);
                self.readback = self.baseline;
                self.awaiting = false;
                self.deadline = None;
            }
        }
    }

    /// Seconds left before the watchdog fires, rounded up for display.
    pub fn seconds_left(&self) -> Option<u64> {
        let left = self.deadline?.saturating_duration_since(Instant::now());
        if left.is_zero() {
            Some(0)
        } else {
            Some((left.as_millis() as u64).div_ceil(1000))
        }
    }

    pub fn step_number(&self) -> usize {
        (self.cursor + 1).min(self.plan.len())
    }

    pub fn established(&self) -> Vec<&Entry> {
        self.log
            .iter()
            .filter(|e| e.verdict.is_positive())
            .collect()
    }

    fn record(&mut self, answer: Option<Answer>, verdict: Verdict) {
        self.log.push(Entry {
            value: self.write_value,
            readback: self.readback,
            answer,
            verdict,
        });
    }
}

/// Stand-in for a real DDC channel. It reproduces the two behaviours that
/// matter: accepted values change the source, unrecognised values leave the
/// readback untouched without any error.
struct Sim {
    source: u16,
}

impl Sim {
    fn new(source: u16) -> Self {
        Self { source }
    }

    fn write(&mut self, value: u16) -> u16 {
        if matches!(value, 15 | 17 | 18) {
            self.source = value;
        }
        self.source
    }

    fn restore(&mut self, baseline: u16) {
        self.source = baseline;
    }
}
