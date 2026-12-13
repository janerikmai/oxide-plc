use oxideplc as plc;

pub fn attenuate(input: i16) -> i16 {
    let mut value = input;
    for _ in 0..4 {
        value = value / 2;
    }
    value
}
pub fn nested(input: i16) -> i16 {
    let mut value = input;
    for _ in 0..2 {
        for _ in 0..3 {
            value = value / 2;
        }
    }
    value
}
pub fn copies(input: i16) -> i16 {
    let mut result = 0i16;
    for _ in 0..3 {
        let original = [input, 7i16];
        let mut copied = original;
        copied[0] = 9i16;
        result = if copied[0] == 9i16 { original[0] } else { 0i16 };
    }
    result
}
pub fn ordered(input: i16, gate: bool) -> i16 {
    let mut selected = gate;
    let mut result = 0i16;
    for _ in 0..3 {
        let values = [
            if selected {
                selected = false;
                input
            } else {
                selected = true;
                1i16
            },
            if selected { input } else { 2i16 },
        ];
        result = values[1];
    }
    result
}
pub fn fresh_locals() -> bool {
    let mut result = false;
    for _ in 0..2 {
        let mut local = false;
        local = !local;
        result = local;
    }
    result
}
#[plc::function_block]
pub struct Filter {
    last: i16,
}
impl Filter {
    pub const fn new() -> Self {
        Self { last: 0i16 }
    }
    #[plc::cycle]
    pub fn update(&mut self, input: i16, skip: bool) -> i16 {
        if !skip {
            for _ in 0..2 {
                self.last = (self.last / 2) + (input / 2);
            }
        }
        self.last
    }
}
#[plc::data_block]
pub const FILTER_A: Filter = Filter::new();
#[plc::data_block]
pub const FILTER_B: Filter = Filter::new();
