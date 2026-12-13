pub fn arithmetic(value: i16, enabled: bool) -> i16 {
    let mut result: i16 = -32768;
    if enabled {
        result = (value / 4 + 20) * 2 - 3;
    }
    result
}
pub fn division(value: i16, negative: bool) -> i16 {
    if negative { value / -2 } else { value / 2 }
}
pub fn comparison(a: i16, b: i16, mode: i16) -> bool {
    if mode == 0 {
        a == b
    } else if mode == 1 {
        a != b
    } else if mode == 2 {
        a < b
    } else if mode == 3 {
        a <= b
    } else if mode == 4 {
        a > b
    } else {
        a >= b
    }
}
pub fn minimum() -> i16 {
    -32768
}
pub fn maximum() -> i16 {
    32767
}
pub fn booleans(a: bool, b: bool) -> bool {
    (a == b) && !(a != b)
}
