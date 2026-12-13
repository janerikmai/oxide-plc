mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, check, compile};
use support::interpreter::{Interpreter, Value};
#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the existing state contract"
)]
mod native {
    include!("../../../examples/enums/controller.rs");
    pub fn tag(value: &Controller) -> i16 {
        match value.phase {
            Phase::Idle => 0,
            Phase::Running => 1,
            Phase::Fault => 2,
        }
    }
}
const SOURCE: &str = include_str!("../../../examples/enums/controller.rs");
#[test]
fn exhaustive_transitions_and_multicycle_instances_match_native() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        let mut ir = Interpreter::new(&module);
        let mut native = [native::CONTROL_A, native::CONTROL_B];
        for round in 0..8 {
            for start in [false, true] {
                for fault in [false, true] {
                    for reset in [false, true] {
                        let id = round % 2;
                        let expected = native[id].update(start, fault, reset);
                        assert_eq!(
                            ir.call(
                                id,
                                &[Value::Bool(start), Value::Bool(fault), Value::Bool(reset)]
                            ),
                            Value::Bool(expected)
                        );
                        for (i, instance) in native.iter().enumerate() {
                            assert_eq!(
                                ir.states[i],
                                [Value::Enum {
                                    enumeration: 0,
                                    variant: native::tag(instance)
                                }]
                            );
                        }
                    }
                }
            }
        }
        // Every source state x every input combination, with explicit fresh setup.
        for state in 0..3 {
            for bits in 0..8 {
                let mut n = native::Controller::new();
                ir.reconstruct(0);
                if state == 1 {
                    n.update(true, false, false);
                    ir.call(
                        0,
                        &[Value::Bool(true), Value::Bool(false), Value::Bool(false)],
                    );
                }
                if state == 2 {
                    n.update(false, true, false);
                    ir.call(
                        0,
                        &[Value::Bool(false), Value::Bool(true), Value::Bool(false)],
                    );
                }
                let (start, fault, reset) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                let expected_tag = match state {
                    0 => {
                        if fault {
                            2
                        } else if start {
                            1
                        } else {
                            0
                        }
                    }
                    1 => {
                        if fault {
                            2
                        } else if reset {
                            0
                        } else {
                            1
                        }
                    }
                    2 => {
                        if reset {
                            0
                        } else {
                            2
                        }
                    }
                    _ => unreachable!(),
                };
                assert_eq!(
                    ir.call(
                        0,
                        &[Value::Bool(start), Value::Bool(fault), Value::Bool(reset)]
                    ),
                    Value::Bool(n.update(start, fault, reset))
                );
                assert_eq!(
                    ir.states[0],
                    [Value::Enum {
                        enumeration: 0,
                        variant: native::tag(&n)
                    }]
                );
                assert_eq!(native::tag(&n), expected_tag);
            }
        }
        let emitted = compile(SOURCE, target).unwrap();
        assert_eq!(
            emitted,
            include_str!("../../../docs/snapshots/enums.scl").replace("\r\n", "\n")
        );
        assert_eq!(emitted, compile(SOURCE, target).unwrap());
    }
}
#[test]
fn invalid_external_tags_inhibit_cycle_without_state_mutation() {
    let module = check(SOURCE, Target::S7_1500).unwrap();
    let mut ir = Interpreter::new(&module);
    for tag in [-1, 3, i16::MAX] {
        ir.states[0][0] = Value::Enum {
            enumeration: 0,
            variant: tag,
        };
        let before = ir.states.clone();
        assert!(
            ir.try_call(
                0,
                &[Value::Bool(true), Value::Bool(false), Value::Bool(true)]
            )
            .is_err()
        );
        assert_eq!(ir.states, before);
    }
    let emitted = compile(SOURCE, Target::S7_1500).unwrap();
    assert!(emitted.contains("enum_valid : Bool;"));
    assert!(emitted.find("#enum_valid := FALSE;").unwrap() < emitted.find("#s0 :=").unwrap());
    assert!(emitted.contains("(#s0 < INT#0) OR (#s0 >= INT#3)"));
}
#[test]
fn enum_representation_and_match_rejections_are_bounded() {
    for (from, to) in [
        ("Idle,", "Idle = 5,"),
        ("Idle,", "Idle(i16),"),
        ("Phase::Fault =>", "Phase::Running =>"),
        ("Phase::Fault =>", "_ =>"),
        ("Phase::Fault =>", "Phase::Fault if reset =>"),
        ("Phase::Fault =>", "Phase::Missing =>"),
        (
            "self.phase == Phase::Running",
            "self.phase < Phase::Running",
        ),
        ("phase: Phase", "phase: i16"),
        ("phase: Phase::Idle", "phase: 0i16"),
        (
            "self.phase = match",
            "self.phase = 0i16; self.phase = match",
        ),
        ("PartialEq, Eq", "PartialEq"),
    ] {
        assert!(SOURCE.contains(from));
        let source = SOURCE.replace(from, to);
        assert!(check(&source, Target::S7_1500).is_err(), "{from} -> {to}");
        assert!(compile(&source, Target::S7_1500).is_err());
    }
    let prefix = "#[derive(Clone,Copy,PartialEq,Eq)]";
    for count in [1, 32] {
        let variants = (0..count).map(|i| format!("V{i},")).collect::<String>();
        assert_eq!(
            check(
                &format!("{prefix} enum E {{ {variants} }}"),
                Target::S7_1500
            )
            .unwrap()
            .enums[0]
                .variants
                .len(),
            count
        );
    }
    for count in [0, 33] {
        let variants = (0..count).map(|i| format!("V{i},")).collect::<String>();
        assert!(
            check(
                &format!("{prefix} enum E {{ {variants} }}"),
                Target::S7_1500
            )
            .is_err()
        );
    }
    let source = format!(
        "{prefix} enum E {{ A,B }} fn f()->bool {{ let e=E::A; match e {{ E::A=>true }} }}"
    );
    assert_eq!(
        check(&source, Target::S7_1500).unwrap_err().code,
        "OXIDE-E0014"
    );
}

#[test]
fn match_captures_once_runs_only_selected_arm_and_preserves_nominal_types() {
    let source = r#"
#[derive(Clone, Copy, PartialEq, Eq)] enum Choice { A, B }
fn trace(gate: bool) -> i16 {
    let mut count = 0i16;
    let mut seen = false;
    let selected: Choice = if gate { Choice::A } else { Choice::B };
    let copied = selected;
    let value = match { seen = !seen; copied } {
        Choice::B => { count = 2i16; 20i16 },
        Choice::A => { count = 3i16; 10i16 },
    };
    if seen && count == 2i16 && value == 20i16 { 23i16 }
    else if seen && count == 3i16 && value == 10i16 { 14i16 }
    else { 0i16 }
}
"#;
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(source, target).unwrap();
        for (gate, expected) in [(false, 23), (true, 14)] {
            assert_eq!(
                support::interpreter::scalar(&module, "trace", &[Value::Bool(gate)]),
                Value::Int(expected)
            );
        }
        for invalid in [
            source.replace("Choice::A =>", "Choice::A | Choice::B =>"),
            source.replace("Choice::A =>", "binding =>"),
            source.replace("let copied = selected;", "let copied = selected as i16;"),
            source.replace("enum Choice { A, B }", "enum Choice { A, B } #[derive(Clone, Copy, PartialEq, Eq)] enum Other { A, B }").replace("let copied = selected;", "let copied: Other = selected;"),
        ] {
            assert!(check(&invalid, target).is_err());
            assert!(compile(&invalid, target).is_err());
        }
    }
}
