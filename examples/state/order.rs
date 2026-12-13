#[oxideplc::function_block]
pub struct Order {
    flag: bool,
}
impl Order {
    pub const fn new() -> Self {
        Self { flag: true }
    }
    #[oxideplc::cycle]
    pub fn step(&mut self, gate: bool) -> bool {
        let same = self.flag
            == if gate {
                self.flag = false;
                false
            } else {
                self.flag = true;
                true
            };
        self.flag = same
            || if self.flag {
                self.flag = false;
                false
            } else {
                self.flag = true;
                true
            };
        self.flag
    }
}
#[oxideplc::data_block]
pub const ORDER_INSTANCE: Order = Order::new();
