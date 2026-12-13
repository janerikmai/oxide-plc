pub fn repeated(flag: bool, value: i16) -> i16 {
    let mut result = value;
    for _ in 0..2 {
        for _ in 0..2 {
            let current = result;
            result = if flag { current / 2 } else { current / -2 };
        }
    }
    for _ in 0..0 {
        result = 0;
    }
    if flag {
        return result;
    }
    result / 2
}
pub fn branch_value(flag: bool, value: i16) -> i16 {
    let result = if flag {
        let local = value / 2;
        local / 2
    } else {
        value / -2
    };
    if result < 0 {
        return result;
    }
    if flag { result / 2 } else { result }
}
pub fn toggle(flag: bool) -> bool {
    let mut result = flag;
    for _ in 0..32 {
        result = !result;
    }
    result
}
