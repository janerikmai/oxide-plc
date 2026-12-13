#[derive(Clone, Copy)]
struct Samples<const N: usize> {
    values: [i16; N],
}
#[derive(Clone, Copy)]
struct Flags<const N: usize> {
    values: [bool; N],
}
pub fn sample_trace(input: i16, gate: bool) -> i16 {
    let original: Samples<2> = Samples::<2> {
        values: [input, 7i16],
    };
    let mut copied = original;
    copied.values[0] = 9i16;
    let flags = Flags::<1> { values: [gate; 1] };
    let wide = Samples::<32> {
        values: [input; 32],
    };
    if flags.values[0] {
        original.values[0]
    } else if copied.values[0] == 9i16 {
        wide.values[31]
    } else {
        0i16
    }
}
