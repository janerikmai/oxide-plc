//! The real annotated fixture is compiled by rustc and checked statically.
use oxide_compiler::{Target, check, compile, ir::*};

#[allow(
    clippy::new_without_default,
    reason = "the state contract requires explicit construction and excludes generated Default"
)]
mod native {
    include!("../../../examples/state/motor.rs");
    pub fn state(motor: &Motor) -> (bool, i16) {
        (motor.running, motor.last)
    }
}

const SOURCE: &str = include_str!("../../../examples/state/motor.rs");

#[test]
fn real_macros_preserve_native_multicycle_behavior() {
    let mut a = native::MOTOR_A;
    let mut b = native::MOTOR_B;
    assert_eq!(native::state(&a), (false, 7));
    assert_eq!(native::state(&b), (false, 7));
    assert!(a.update(true, false, 10));
    assert_eq!(native::state(&a), (true, 5));
    assert_eq!(native::state(&b), (false, 7));
    assert!(!b.update(false, false, -3));
    assert_eq!(native::state(&b), (false, -1));
    assert!(a.update(false, false, i16::MIN));
    assert_eq!(native::state(&a), (true, -16384));
    assert!(!a.update(true, true, i16::MAX));
    assert_eq!(native::state(&a), (false, -16384));
    assert!(b.update(true, false, i16::MAX));
    assert_eq!(native::state(&b), (true, 16383));
    let mut moved = b;
    assert!(moved.update(false, false, 0));
    b = native::Motor::new();
    assert!(!b.update(false, false, 0));
    assert!(moved.update(false, false, 0));
}

#[test]
fn both_spellings_validate_into_complete_typed_state() {
    // Preserve pre-annotation scalar names when there is no annotation namespace.
    assert!(
        compile(
            "fn oxideplc() -> bool { true } fn plc() -> bool { false }",
            Target::S7_1500
        )
        .is_ok()
    );
    for source in [
        SOURCE.to_owned(),
        SOURCE
            .replace("use oxideplc as plc;", "")
            .replace("plc::", "oxideplc::"),
    ] {
        for target in [Target::S7_1200, Target::S7_1500] {
            let module = check(&source, target).unwrap();
            assert!(module.functions.is_empty());
            assert_eq!(module.blocks.len(), 1);
            let block = &module.blocks[0];
            assert_eq!((block.id, block.name.as_str()), (0, "Motor"));
            assert_eq!(
                (
                    block.fields[0].name.as_str(),
                    block.fields[0].ty,
                    block.fields[0].initial
                ),
                ("running", Type::Bool, InitialValue::Bool(false))
            );
            assert_eq!(
                (block.fields[1].id, block.fields[1].initial),
                (1, InitialValue::Integer(7))
            );
            assert_eq!(
                (
                    block.cycle.name.as_str(),
                    block.cycle.parameters.len(),
                    block.cycle.result
                ),
                ("update", 3, Type::Bool)
            );
            assert!(matches!(block.cycle.body[0], Statement::If { .. }));
            assert!(
                block
                    .cycle
                    .body
                    .iter()
                    .any(|s| matches!(s, Statement::StateAssign { field: 1, .. }))
            );
            assert_eq!(
                module
                    .instances
                    .iter()
                    .map(|i| (i.id, i.name.as_str(), i.block))
                    .collect::<Vec<_>>(),
                [(0, "MOTOR_A", 0), (1, "MOTOR_B", 0)]
            );
            assert_eq!(
                format!("{module:?}"),
                format!("{:?}", check(&source, target).unwrap())
            );
            let emitted = compile(&source, target).unwrap();
            assert_eq!(emitted.matches("\nDATA_BLOCK ").count(), 2);
        }
    }
}

#[test]
fn static_checks_reject_invalid_shapes_types_and_semantics() {
    let source = SOURCE.replace("\r\n", "\n");
    let mutations = [
        ("#[plc::function_block]", "#[plc::function_block(retain)]"),
        ("#[plc::cycle]", "#[plc::unknown]"),
        ("#[plc::cycle]", "#[plc::cycle]\n#[plc::cycle]"),
        ("use oxideplc as plc;", "use other as plc;"),
        ("use oxideplc as plc;", "use oxideplc::*;"),
        (
            "use oxideplc as plc;",
            "use oxideplc as plc; use oxideplc as plc;",
        ),
        ("running: bool", "pub running: bool"),
        ("running: bool", "running: i32"),
        ("running: bool", "running: Motor"),
        ("last: 7i16", "last: 32768i16"),
        ("last: 7i16", "last: true"),
        ("last: 7i16,", ""),
        ("last: 7i16", "last: 7i16, last: 8i16"),
        ("last: 7i16", "last: helper()"),
        ("pub const fn new()", "pub fn new()"),
        ("-> Self", "-> Motor"),
        ("&mut self", "&self"),
        ("&mut self", "self"),
        ("sample: i16", "sample: &mut i16"),
        ("sample: i16", "mut sample: i16"),
        ("sample: i16", "last: i16"),
        ("self.last = sample / 2", "self.last = self.last + 1"),
        ("self.last = sample / 2", "self.last = sample / 0"),
        ("self.last = sample / 2", "self.last = sample / -1"),
        ("self.last = sample / 2", "self.missing = sample / 2"),
        ("self.running = true", "self.running = 1i16"),
        ("self.running\n    }", "&self.running\n    }"),
        (
            "self.running\n    }",
            "self.update(start, stop, sample)\n    }",
        ),
        ("self.running\n    }", "MOTOR_B.running\n    }"),
        (
            "self.running\n    }",
            "include_str!(\"missing-secret-file\")\n    }",
        ),
        ("self.running\n    }", "Motor::new()\n    }"),
        ("self.running\n    }", "loop {}\n    }"),
        ("self.running\n    }", "\n    }"),
        ("pub const MOTOR_A: Motor", "pub const MOTOR_A: Unknown"),
        ("= Motor::new();", "= Other::new();"),
        ("= Motor::new();", "= Motor::new(1);"),
        ("pub const MOTOR_B", "pub const motor_a"),
        (
            "#[plc::data_block]",
            "#[plc::data_block(restart = \"warm\")]",
        ),
        ("pub struct Motor", "pub struct Motor<T>"),
        ("Motor", "i16"),
        ("Motor", "bool"),
        ("impl Motor {", "impl<T> Motor {"),
        ("impl Motor {", "#[cfg(any())] impl Motor {"),
        ("pub fn update", "pub async fn update"),
        ("pub fn update", "pub const fn update"),
        ("pub fn update", "pub unsafe fn update"),
        ("pub fn update", "pub fn gen"),
        ("pub fn update", "pub default fn update"),
        ("pub const fn new", "pub default const fn new"),
        ("running: false", "missing: false"),
        ("running: bool", "#[cfg(any())] running: bool"),
        ("#[plc::function_block]", "#[plc::r#function_block]"),
        ("use oxideplc as plc;", "use oxideplc as r#plc;"),
    ];
    for (from, to) in mutations {
        assert!(source.contains(from), "fixture mutation must apply: {from}");
        let source = source.replace(from, to);
        let diagnostic = check(&source, Target::S7_1500).expect_err(&source);
        assert!(diagnostic.location.line > 0);
        assert!(diagnostic.location.column > 0);
        assert!(!diagnostic.message.is_empty());
        assert!(compile(&source, Target::S7_1500).is_err());
    }
}

#[test]
fn initializer_order_forward_resolution_and_scalar_helpers() {
    let source = SOURCE
        .replace("\r\n", "\n")
        .replace(
            "running: false,\n            last: 7i16,",
            "last: -7i16,\n            running: false,",
        )
        .replace("sample / 2", "helper(sample)");
    let source = format!(
        "#[oxideplc::data_block] const FIRST: Motor = Motor::new();\n{source}\nfn helper(value: i16) -> i16 {{ value / 2 }}"
    );
    let module = check(&source, Target::S7_1500).unwrap();
    assert_eq!(
        module.blocks[0].fields[1].initial,
        InitialValue::Integer(-7)
    );
    assert_eq!(module.instances[0].name, "FIRST");
    assert_eq!(module.functions.len(), 1);
    // Recursive helpers remain invalid even if invoked only from a cycle.
    let recursive = source.replace("value / 2", "helper(value)");
    assert_eq!(
        check(&recursive, Target::S7_1500).unwrap_err().code,
        "OXIDE-E0008"
    );
}

#[test]
fn canonical_native_annotations_preserve_scalar_result() {
    #[oxideplc::function_block]
    struct Flag {
        state: bool,
    }
    impl Flag {
        const fn new() -> Self {
            Self { state: false }
        }
        #[oxideplc::cycle]
        fn step(&mut self, next: bool) -> bool {
            let before = self.state;
            self.state = next;
            before && self.state
        }
    }
    #[oxideplc::data_block]
    const FLAG: Flag = Flag::new();
    let mut flag = FLAG;
    assert!(!flag.step(true));
    assert!(flag.step(true));
    assert!(!flag.step(false));
}
