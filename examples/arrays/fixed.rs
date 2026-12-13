#[derive(Clone, Copy)]
pub struct Samples {
    values: [i16; 3],
    flags: [bool; 2],
}
pub fn array_trace(input: i16, gate: bool) -> i16 {
    let mut counter = input;
    let mut original = Samples {
        values: [
            counter,
            if gate {
                counter = input / 2;
                counter
            } else {
                counter
            },
            counter,
        ],
        flags: [gate, !gate],
    };
    let copy = original;
    original.values[0] = 0i16;
    original.values[2usize] = 1i16;
    let selected = if gate { copy } else { original };
    if selected.flags[0] {
        selected.values[0]
    } else {
        selected.values[2]
    }
}
pub fn repeated_once(input: i16, gate: bool) -> i16 {
    let mut value = input;
    let mut array: [i16; 3] = [if gate {
        value = input / 2;
        value
    } else {
        value
    }; 3usize];
    let copy = array;
    array[0] = 0i16;
    array[2] = 1i16;
    if gate { copy[0] } else { array[2] }
}

pub fn repeat_bool_once() -> bool {
    let mut flag = false;
    let array = [if flag {
        flag = false;
        false
    } else {
        flag = true;
        true
    }; 2];
    array[1] && flag
}
