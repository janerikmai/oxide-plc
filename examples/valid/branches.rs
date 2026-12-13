pub fn choose(enabled: bool, value: i16) -> i16 {
    let result = if enabled {
        let half = value / 2;
        half
    } else {
        -32768
    };
    if enabled {
        return result;
    }
    0
}
