pub fn motor_control(start: bool, stop: bool, fault: bool) -> bool {
    start && !stop && !fault
}
