//! Sampled non-retentive timers driven solely by explicit monotonic logical time.
use crate::LifecycleEvent;
pub const MAX_PRESET_MS: u32 = 2_147_483_647;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerKind {
    Ton,
    Tof,
    Tp,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerOutput {
    pub q: bool,
    pub et_ms: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerError {
    InvalidPreset,
    NotStarted,
    TimeWentBackwards,
}
/// Owned timer instance; each use of a recipe const creates fresh independent state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timer {
    kind: TimerKind,
    preset_ms: u32,
    start: Option<u64>,
    last: Option<u64>,
    previous: bool,
    output: TimerOutput,
    ready: bool,
}
impl Timer {
    const fn new(kind: TimerKind, preset_ms: u32) -> Self {
        Self {
            kind,
            preset_ms,
            start: None,
            last: None,
            previous: false,
            output: TimerOutput { q: false, et_ms: 0 },
            ready: false,
        }
    }
    pub const fn ton(preset_ms: u32) -> Self {
        Self::new(TimerKind::Ton, preset_ms)
    }
    pub const fn tof(preset_ms: u32) -> Self {
        Self::new(TimerKind::Tof, preset_ms)
    }
    pub const fn tp(preset_ms: u32) -> Self {
        Self::new(TimerKind::Tp, preset_ms)
    }
    pub const fn kind(&self) -> TimerKind {
        self.kind
    }
    pub const fn preset_ms(&self) -> u32 {
        self.preset_ms
    }
    /// All logical startup events discard progress/edge history and begin a new epoch.
    pub fn startup(&mut self, _event: LifecycleEvent) -> Result<(), TimerError> {
        if !(1..=MAX_PRESET_MS).contains(&self.preset_ms) {
            return Err(TimerError::InvalidPreset);
        }
        *self = Self::new(self.kind, self.preset_ms);
        self.ready = true;
        Ok(())
    }
    /// Return Q/ET at this sample. Errors leave the entire instance unchanged and
    /// return no current output. No wall clock, task period or background update.
    pub fn step(&mut self, input: bool, now_ms: u64) -> Result<TimerOutput, TimerError> {
        if !self.ready {
            return Err(TimerError::NotStarted);
        }
        if self.last.is_some_and(|last| now_ms < last) {
            return Err(TimerError::TimeWentBackwards);
        }
        match self.kind {
            TimerKind::Ton => {
                if !input {
                    self.start = None;
                    self.output = TimerOutput { q: false, et_ms: 0 };
                } else {
                    let start = *self.start.get_or_insert(now_ms);
                    self.output.et_ms = (now_ms - start).min(u64::from(self.preset_ms)) as u32;
                    self.output.q = self.output.et_ms == self.preset_ms;
                }
            }
            TimerKind::Tof => {
                if input {
                    self.start = None;
                    self.output = TimerOutput { q: true, et_ms: 0 };
                } else {
                    if self.previous {
                        self.start = Some(now_ms);
                    }
                    if let Some(start) = self.start {
                        self.output.et_ms = (now_ms - start).min(u64::from(self.preset_ms)) as u32;
                        self.output.q = self.output.et_ms < self.preset_ms;
                    }
                }
            }
            TimerKind::Tp => {
                if let Some(start) = self.start {
                    self.output.et_ms = (now_ms - start).min(u64::from(self.preset_ms)) as u32;
                    if self.output.et_ms == self.preset_ms {
                        self.start = None;
                    }
                }
                if input && !self.previous && self.start.is_none() {
                    self.start = Some(now_ms);
                    self.output.et_ms = 0;
                }
                self.output.q = self.start.is_some();
                if !self.output.q && !input {
                    self.output.et_ms = 0;
                }
            }
        }
        self.previous = input;
        self.last = Some(now_ms);
        Ok(self.output)
    }
}
