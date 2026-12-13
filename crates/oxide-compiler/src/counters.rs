//! Executable counter IR; separate from native implementation and physical blocks.
use crate::{
    ir::{CounterDeclaration, CounterKind},
    lifecycle::LifecycleEvent,
};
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterMachine {
    kind: CounterKind,
    preset: i16,
    count: i16,
    edge_memory: u8,
    ready: bool,
}
impl CounterMachine {
    pub fn new(definition: &CounterDeclaration) -> Self {
        Self {
            kind: definition.kind,
            preset: definition.preset,
            count: 0,
            edge_memory: 0,
            ready: false,
        }
    }
    pub fn startup(&mut self, _event: LifecycleEvent) {
        self.count = 0;
        self.edge_memory = 0;
        self.ready = true;
    }
    /// Errors carry no output and preserve all state. R/LD are level controls;
    /// successful scans always consume both observed edge levels, even if inhibited.
    pub fn step(&mut self, input: CounterInputs) -> Result<CounterOutput, CounterError> {
        if !self.ready {
            return Err(CounterError::NotStarted);
        }
        match self.kind {
            CounterKind::Ctu if input.cd || input.load => {
                return Err(CounterError::UnsupportedControl);
            }
            CounterKind::Ctd if input.cu || input.reset => {
                return Err(CounterError::UnsupportedControl);
            }
            _ => {}
        }
        let current = u8::from(input.cu) | (u8::from(input.cd) << 1);
        let rises = current & !self.edge_memory;
        let delta = match rises {
            1 => 1,
            2 => -1,
            _ => 0,
        };
        let next = if input.reset {
            0
        } else if input.load {
            i32::from(self.preset)
        } else {
            i32::from(self.count) + delta
        };
        self.count = next.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        self.edge_memory = current;
        Ok(CounterOutput {
            cv: self.count,
            qu: self.count >= self.preset,
            qd: self.count <= 0,
        })
    }
}
