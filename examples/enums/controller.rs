use oxideplc as plc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Running,
    Fault,
}
#[plc::function_block]
pub struct Controller {
    phase: Phase,
}
impl Controller {
    pub const fn new() -> Self {
        Self { phase: Phase::Idle }
    }
    #[plc::cycle]
    pub fn update(&mut self, start: bool, fault: bool, reset: bool) -> bool {
        self.phase = match self.phase {
            Phase::Idle => {
                if fault {
                    Phase::Fault
                } else if start {
                    Phase::Running
                } else {
                    Phase::Idle
                }
            }
            Phase::Running => {
                if fault {
                    Phase::Fault
                } else if reset {
                    Phase::Idle
                } else {
                    Phase::Running
                }
            }
            Phase::Fault => {
                if reset {
                    Phase::Idle
                } else {
                    Phase::Fault
                }
            }
        };
        self.phase == Phase::Running
    }
}
#[plc::data_block]
pub const CONTROL_A: Controller = Controller::new();
#[plc::data_block]
pub const CONTROL_B: Controller = Controller::new();
