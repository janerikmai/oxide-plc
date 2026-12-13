#[derive(Clone, Copy)]
pub struct Pair {
    count: i16,
    ready: bool,
}
#[derive(Clone, Copy)]
pub struct Packet {
    left: Pair,
    right: Pair,
}
pub fn record_trace(input: i16, gate: bool) -> i16 {
    let mut counter = input;
    let mut original = Packet {
        right: Pair {
            ready: gate,
            count: if gate {
                counter = input / 2;
                counter
            } else {
                counter
            },
        },
        left: Pair {
            count: counter,
            ready: !gate,
        },
    };
    let copy = original;
    original.left.count = 0i16;
    original.right = Pair {
        count: 1i16,
        ready: false,
    };
    let chosen = if gate { copy } else { original };
    if chosen.left.ready {
        chosen.left.count
    } else {
        chosen.right.count
    }
}

pub fn copy_left(input: i16, gate: bool) -> i16 {
    let mut original = Pair {
        count: input,
        ready: gate,
    };
    let copy = original;
    original.count = 0i16;
    if copy.ready {
        copy.count
    } else {
        original.count
    }
}
