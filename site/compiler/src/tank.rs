use oxideplc as plc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FillPhase {
    Idle,
    Filling,
    Fault,
}

#[plc::function_block]
pub struct TankFill {
    phase: FillPhase,
}

impl TankFill {
    pub const fn new() -> Self {
        Self {
            phase: FillPhase::Idle,
        }
    }

    // Call once per scan. The result is a pump request.
    // level_pct is a scaled sensor reading from 0 to 100.
    #[plc::cycle]
    pub fn update(
        &mut self,
        level_pct: i16,
        auto_enabled: bool,
        supply_ok: bool,
        reset: bool,
    ) -> bool {
        let below_sensor_range = level_pct < 0;
        let above_sensor_range = level_pct > 100;
        if !supply_ok || below_sensor_range || above_sensor_range {
            self.phase = FillPhase::Fault;
            return false;
        }

        self.phase = match self.phase {
            FillPhase::Idle => {
                if auto_enabled && level_pct <= 25 {
                    FillPhase::Filling
                } else {
                    FillPhase::Idle
                }
            }
            FillPhase::Filling => {
                // Separate thresholds keep small level changes
                // around the start point from cycling the pump.
                if !auto_enabled || level_pct >= 80 {
                    FillPhase::Idle
                } else {
                    FillPhase::Filling
                }
            }
            FillPhase::Fault => {
                // The input checks above still apply to this scan.
                // Acknowledgement returns to Idle before any restart.
                if reset {
                    FillPhase::Idle
                } else {
                    FillPhase::Fault
                }
            }
        };
        self.phase == FillPhase::Filling
    }
}

// Each tank keeps its own phase between scans.
#[plc::data_block]
pub const TANK_A: TankFill = TankFill::new();
#[plc::data_block]
pub const TANK_B: TankFill = TankFill::new();
