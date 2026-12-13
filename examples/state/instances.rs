#[oxideplc::data_block]
pub const SENSOR_B: Sensor = Sensor::new();

#[oxideplc::function_block]
pub struct Drive {
    enabled: bool,
    level: i16,
}
impl Drive {
    pub const fn new() -> Self {
        Self {
            level: -32768i16,
            enabled: true,
        }
    }
    #[oxideplc::cycle]
    pub fn update(&mut self, sample: i16) -> i16 {
        let before = self.level;
        self.level = sample;
        before
    }
}

#[oxideplc::function_block]
pub struct Sensor {
    healthy: bool,
    bias: i16,
}
impl Sensor {
    pub const fn new() -> Self {
        Self {
            healthy: false,
            bias: 32767i16,
        }
    }
    #[oxideplc::cycle]
    pub fn update(&mut self, trip: bool) -> bool {
        self.healthy = !trip;
        self.healthy
    }
}

#[oxideplc::data_block]
pub const DRIVE_A: Drive = Drive::new();
#[oxideplc::data_block]
pub const DRIVE_B: Drive = Drive::new();
