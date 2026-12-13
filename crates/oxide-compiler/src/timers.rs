//! Executable target-independent timer IR, using explicit caller-supplied time.
use crate::{
    ir::{TimerDeclaration, TimerKind},
    lifecycle::LifecycleEvent,
};
pub const MAX_PRESET_MS: u32 = 2_147_483_647;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerError {
    InvalidPreset,
    NotStarted,
    TimeWentBackwards,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerOutput {
    pub q: bool,
    pub et_ms: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Timing(u64),
    Complete,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerMachine {
    kind: TimerKind,
    preset: u32,
    phase: Phase,
    previous: bool,
    last: Option<u64>,
    ready: bool,
    elapsed: u32,
}
impl TimerMachine {
    pub fn new(definition: &TimerDeclaration) -> Result<Self, TimerError> {
        if !(1..=MAX_PRESET_MS).contains(&definition.preset_ms) {
            return Err(TimerError::InvalidPreset);
        }
        Ok(Self {
            kind: definition.kind,
            preset: definition.preset_ms,
            phase: Phase::Idle,
            previous: false,
            last: None,
            ready: false,
            elapsed: 0,
        })
    }
    /// No resume/retention: each event resets all progress, outputs and clock history.
    pub fn startup(&mut self, _event: LifecycleEvent) {
        self.phase = Phase::Idle;
        self.previous = false;
        self.last = None;
        self.elapsed = 0;
        self.ready = true;
    }
    /// Sample the lowered timer machine once. Errors are atomic and carry no output.
    pub fn step(&mut self, input: bool, now_ms: u64) -> Result<TimerOutput, TimerError> {
        if !self.ready {
            return Err(TimerError::NotStarted);
        }
        if let Some(last) = self.last
            && now_ms < last
        {
            return Err(TimerError::TimeWentBackwards);
        }
        // Expire before considering this sample's edge; no timestamp addition/wrap.
        if let Phase::Timing(origin) = self.phase {
            let delta = now_ms - origin;
            if delta >= u64::from(self.preset) {
                self.phase = Phase::Complete;
                self.elapsed = self.preset;
            } else {
                self.elapsed = delta as u32;
            }
        }
        let q = match self.kind {
            TimerKind::Ton => {
                if !input {
                    self.phase = Phase::Idle;
                    self.elapsed = 0;
                } else if self.phase == Phase::Idle {
                    self.phase = Phase::Timing(now_ms);
                    self.elapsed = 0;
                }
                self.phase == Phase::Complete
            }
            TimerKind::Tof => {
                if input {
                    self.phase = Phase::Idle;
                    self.elapsed = 0;
                } else if self.previous {
                    self.phase = Phase::Timing(now_ms);
                    self.elapsed = 0;
                }
                input || matches!(self.phase, Phase::Timing(_))
            }
            TimerKind::Tp => {
                if input && !self.previous && !matches!(self.phase, Phase::Timing(_)) {
                    self.phase = Phase::Timing(now_ms);
                    self.elapsed = 0;
                }
                if !input && self.phase == Phase::Complete {
                    self.phase = Phase::Idle;
                    self.elapsed = 0;
                }
                matches!(self.phase, Phase::Timing(_))
            }
        };
        self.previous = input;
        self.last = Some(now_ms);
        Ok(TimerOutput {
            q,
            et_ms: self.elapsed,
        })
    }
}
