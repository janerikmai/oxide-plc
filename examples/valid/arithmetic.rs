pub fn scaled(value: i16, enabled: bool) -> i16 {
    let mut result: i16 = 0;
    if enabled {
        result = value / 2 + 10;
    }
    result
}

pub fn threshold(value: i16) -> bool {
    scaled(value, true) >= 100
}
