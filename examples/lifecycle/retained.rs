use oxideplc as plc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Active,
}
#[plc::function_block]
pub struct Memory {
    #[plc::retain]
    saved: i16,
    #[plc::retain]
    phase: Phase,
    #[plc::retain]
    armed: bool,
    transient: bool,
}
impl Memory {
    pub const fn new() -> Self {
        Self {
            saved: 7i16,
            phase: Phase::Idle,
            armed: false,
            transient: false,
        }
    }
    #[plc::cycle]
    pub fn update(&mut self, value: i16, active: bool) -> i16 {
        self.saved = value;
        self.phase = if active { Phase::Active } else { Phase::Idle };
        self.armed = active;
        self.transient = active;
        self.saved
    }
}
#[plc::data_block]
pub const MEMORY_A: Memory = Memory::new();
#[plc::data_block]
pub const MEMORY_B: Memory = Memory::new();
