//! Sampled signed-16 IEC-style counters with explicit owned edge memory.
use crate::LifecycleEvent;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterKind {
    Ctu,
    Ctd,
    Ctud,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CounterInputs {
    pub cu: bool,
    pub cd: bool,
    pub reset: bool,
    pub load: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CounterOutput {
    pub cv: i16,
    pub qu: bool,
    pub qd: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterError {
    NotStarted,
    UnsupportedControl,
}
/// A recipe const produces a fresh owned counter each time it is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counter {
    kind: CounterKind,
    preset: i16,
    value: i16,
    previous_up: bool,
    previous_down: bool,
    ready: bool,
}
impl Counter {
    const fn new(kind: CounterKind, preset: i16) -> Self {
        Self {
            kind,
            preset,
            value: 0,
            previous_up: false,
            previous_down: false,
            ready: false,
        }
    }
    pub const fn ctu(preset: i16) -> Self {
        Self::new(CounterKind::Ctu, preset)
    }
    pub const fn ctd(preset: i16) -> Self {
        Self::new(CounterKind::Ctd, preset)
    }
    pub const fn ctud(preset: i16) -> Self {
        Self::new(CounterKind::Ctud, preset)
    }
    pub const fn kind(&self) -> CounterKind {
        self.kind
    }
    pub const fn preset(&self) -> i16 {
        self.preset
    }
    /// All logical startup events clear CV and both edge memories; no retention.
    pub fn startup(&mut self, _event: LifecycleEvent) {
        *self = Self::new(self.kind, self.preset);
        self.ready = true;
    }
    /// Reset > load > edge count. Unsupported controls fail before mutation.
    /// Saturation at i16 limits is deliberate counter behavior, never wrapping.
    pub fn step(&mut self, input: CounterInputs) -> Result<CounterOutput, CounterError> {
        if !self.ready {
            return Err(CounterError::NotStarted);
        }
        if self.kind == CounterKind::Ctu && (input.cd || input.load)
            || self.kind == CounterKind::Ctd && (input.cu || input.reset)
        {
            return Err(CounterError::UnsupportedControl);
        }
        let up = input.cu && !self.previous_up;
        let down = input.cd && !self.previous_down;
        if input.reset {
            self.value = 0;
        } else if input.load {
            self.value = self.preset;
        } else if up && !down {
            self.value = self.value.saturating_add(1);
        } else if down && !up {
            self.value = self.value.saturating_sub(1);
        }
        self.previous_up = input.cu;
        self.previous_down = input.cd;
        Ok(CounterOutput {
            cv: self.value,
            qu: self.value >= self.preset,
            qd: self.value <= 0,
        })
    }
}
