use oxideplc as plc;

#[plc::function_block]
pub struct Motor {
    running: bool,
    last: i16,
}

impl Motor {
    pub const fn new() -> Self {
        Self {
            running: false,
            last: 7i16,
        }
    }

    #[plc::cycle]
    pub fn update(&mut self, start: bool, stop: bool, sample: i16) -> bool {
        if stop {
            self.running = false;
            return false;
        }
        if start {
            self.running = true;
        }
        self.last = sample / 2;
        self.running
    }
}

#[plc::data_block]
pub const MOTOR_A: Motor = Motor::new();
#[plc::data_block]
pub const MOTOR_B: Motor = Motor::new();
