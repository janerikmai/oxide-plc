use oxideplc as plc;

#[plc::timer]
pub const ON_DELAY: plc::Timer = plc::Timer::ton(5);
#[plc::timer]
pub const OFF_DELAY: plc::Timer = plc::Timer::tof(5);
#[plc::timer]
pub const PULSE: plc::Timer = plc::Timer::tp(5);
