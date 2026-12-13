pub fn ordered(flag: bool) -> i16 {
    let mut value = 1;
    let equal = value
        == if flag {
            value = 2;
            value
        } else {
            value = 3;
            value
        };
    if equal {
        return -1;
    }
    helper(
        value,
        if flag {
            value = 4;
            value
        } else {
            value = 5;
            value
        },
    )
}
pub fn helper(a: i16, b: i16) -> i16 {
    if a < b { a } else { b }
}
pub fn short_circuit(flag: bool) -> i16 {
    let mut count = 0;
    let first = flag
        && if flag {
            count = 7;
            true
        } else {
            false
        };
    if first
        || if !flag {
            count = -7;
            true
        } else {
            false
        }
    {
        count
    } else {
        0
    }
}
pub fn end_if(flag: bool) -> bool {
    !flag
}
