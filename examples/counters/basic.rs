use oxideplc as plc;

#[plc::counter]
pub const UP: plc::Counter = plc::Counter::ctu(2);
#[plc::counter]
pub const DOWN: plc::Counter = plc::Counter::ctd(2);
#[plc::counter]
pub const UP_DOWN: plc::Counter = plc::Counter::ctud(2);
