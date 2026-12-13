use oxideplc as plc;

#[plc::function_block]
pub struct Flow {
    flag: bool,
    held: i16,
}
impl Flow {
    pub const fn new() -> Self {
        Self {
            held: -7i16,
            flag: false,
        }
    }
    #[plc::cycle]
    pub fn step(&mut self, gate: bool, value: i16) -> i16 {
        let prior = self.held;
        let fired = gate
            && if self.flag {
                self.flag = false;
                true
            } else {
                self.flag = true;
                false
            };
        self.held = helper(
            if fired {
                self.flag = false;
                value
            } else {
                self.flag = true;
                self.held
            },
            gate || if self.flag {
                self.flag = false;
                true
            } else {
                false
            },
        );
        if fired { prior } else { self.held }
    }
}
fn helper(value: i16, halve: bool) -> i16 {
    if halve { value / 2 } else { value / 4 }
}
#[plc::data_block]
pub const FLOW_A: Flow = Flow::new();
#[plc::data_block]
pub const FLOW_B: Flow = Flow::new();
