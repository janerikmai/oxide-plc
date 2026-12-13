//! Executable static state-contract fixtures, separate from physical PLC validation.
//! Keep the transition body aligned with the annotated source fixture.
use oxide_compiler::{Target, check};

struct Motor {
    running: bool,
    last: i16,
}

impl Motor {
    pub const fn new() -> Self {
        Self {
            running: false,
            last: 7i16,
        }
    }

    pub fn update(&mut self, start: bool, stop: bool, sample: i16) -> bool {
        if stop {
            self.running = false;
            return false;
        }
        if start {
            self.running = true;
        }
        self.last = sample / 2;
        self.running
    }
}

const MOTOR_A: Motor = Motor::new();
const MOTOR_B: Motor = Motor::new();

#[test]
fn independent_instances_follow_the_declared_trace() {
    let mut a = MOTOR_A;
    let mut b = MOTOR_B;
    assert_eq!((a.running, a.last, b.running, b.last), (false, 7, false, 7));
    // Selected instance, inputs, output and complete post-call state.
    let trace = [
        (true, true, false, 10, true, true, 5, false, 7),
        (false, false, false, -3, false, true, 5, false, -1),
        (true, false, false, -32768, true, true, -16384, false, -1),
        (true, true, true, 32767, false, false, -16384, false, -1),
        (false, true, false, 32767, true, false, -16384, true, 16383),
    ];
    for (select_a, start, stop, sample, output, ar, al, br, bl) in trace {
        let actual = if select_a {
            a.update(start, stop, sample)
        } else {
            b.update(start, stop, sample)
        };
        assert_eq!(actual, output);
        assert_eq!((a.running, a.last, b.running, b.last), (ar, al, br, bl));
    }
    // Move preserves state; a new value reinitializes all fields, not CPU restart.
    let mut moved = b;
    assert!(moved.update(false, false, 0));
    assert_eq!(moved.last, 0);
    b = Motor::new();
    assert_eq!((b.running, b.last), (false, 7));
    assert_eq!((moved.running, moved.last), (true, 0));
}

#[test]
fn local_storage_and_sequential_field_reads_follow_rust() {
    fn step(state: &mut bool, input: bool) -> bool {
        let before = *state;
        *state = input;
        before && *state
    }
    // Test-only reference transition: translated syntax uses self.field instead.
    let mut state = false;
    assert!(!step(&mut state, true));
    assert!(step(&mut state, true));
    assert!(!step(&mut state, false));
    assert!(!state);
}

#[test]
fn incomplete_or_invalid_state_declarations_remain_rejected() {
    // Syntax-only inspection must not expand the hostile attribute argument.
    for (source, expected) in [
        (
            "#[oxideplc::function_block] pub struct Motor { running: bool }",
            "OXIDE-E0002",
        ),
        (
            "#[oxideplc::data_block] pub const MOTOR_A: Motor = Motor::new();",
            "OXIDE-E0006",
        ),
        (
            "#[oxideplc::cycle] pub fn update() -> bool { true }",
            "OXIDE-E0002",
        ),
        (
            "#[oxideplc::function_block(retain)] pub struct Motor { running: bool }",
            "OXIDE-E0002",
        ),
        (
            "#[oxideplc::function_block(include_str!(\"missing-secret-file\"))] pub struct Motor { running: bool }",
            "OXIDE-E0002",
        ),
    ] {
        for target in [Target::S7_1200, Target::S7_1500] {
            let diagnostic = check(source, target).expect_err("incomplete/invalid state must fail");
            assert_eq!(diagnostic.code, expected);
        }
    }
}

#[test]
fn annotated_design_example_is_standard_syntax_and_statically_checked() {
    let source = include_str!("fixtures/state_design.rs");
    syn::parse_file(source).expect("ordinary Rust syntax, not native type validation");
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(source, target).expect("annotated state checks must pass");
        assert_eq!(module.blocks.len(), 1);
        assert_eq!(module.instances.len(), 2);
    }
}
