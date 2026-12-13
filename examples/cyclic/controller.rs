use oxideplc as plc;

#[plc::function_block]
pub struct Controller {
    running: bool,
    sample: i16,
}
impl Controller {
    pub const fn new() -> Self {
        Self {
            running: false,
            sample: 7i16,
        }
    }
    #[plc::cycle]
    pub fn update(&mut self, start: bool, stop: bool, value: i16) -> bool {
        if stop {
            self.running = false;
        } else if start {
            self.running = true;
        }
        self.sample = value;
        self.running
    }
}
#[plc::data_block]
pub const UNBOUND: Controller = Controller::new();
#[plc::data_block]
pub const CONTROL: Controller = Controller::new();
#[plc::task]
pub const SCAN: plc::Task = plc::Task::new(10, "CONTROL", &["Start", "Stop", "Value"], "Run");
