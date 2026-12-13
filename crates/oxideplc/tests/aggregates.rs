mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, check, compile, ir::Type};
use support::interpreter::Value;
#[path = "../../../examples/aggregates/records.rs"]
mod native;
const SOURCE: &str = include_str!("../../../examples/aggregates/records.rs");

#[test]
fn struct_fields_copies_and_source_initializer_order_match_native() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        // Reuse the test interpreter's scalar-call entry, with record locals.
        for input in i16::MIN..=i16::MAX {
            for gate in [false, true] {
                assert_eq!(
                    support::interpreter::scalar(
                        &module,
                        "record_trace",
                        &[Value::Int(input), Value::Bool(gate)]
                    ),
                    Value::Int(native::record_trace(input, gate))
                );
                assert_eq!(
                    support::interpreter::scalar(
                        &module,
                        "copy_left",
                        &[Value::Int(input), Value::Bool(gate)]
                    ),
                    Value::Int(native::copy_left(input, gate))
                );
            }
        }
        assert_eq!(
            (
                module.records[0].depth,
                module.records[0].leaf_count,
                module.records[0].logical_bits
            ),
            (1, 2, 17)
        );
        assert_eq!(
            (
                module.records[1].depth,
                module.records[1].leaf_count,
                module.records[1].logical_bits
            ),
            (2, 4, 34)
        );
        assert_eq!(module.records[1].fields[0].ty, Type::Record(0));
        let emitted = compile(SOURCE, target).unwrap();
        assert_eq!(
            emitted,
            include_str!("../../../docs/snapshots/records_udt.scl").replace("\r\n", "\n")
        );
        assert_eq!(emitted, compile(SOURCE, target).unwrap());
    }
}

#[test]
fn aggregate_layout_limits_forward_types_and_recursion_are_checked() {
    let prefix = "#[derive(Clone, Copy)] ";
    let fields = (0..32).map(|i| format!("f{i}: i16,")).collect::<String>();
    let source = format!("{prefix}struct Wide {{ {fields} }}");
    let module = check(&source, Target::S7_1500).unwrap();
    assert_eq!(module.records[0].logical_bits, 512);
    assert!(
        check(
            &source.replace("f31: i16,", "f31: i16, f32: bool,"),
            Target::S7_1500
        )
        .is_err()
    );
    let chain = |depth: usize| {
        (0..depth)
            .map(|i| {
                format!(
                    "{prefix}struct T{i} {{ v: {} }}",
                    if i + 1 == depth {
                        "bool".into()
                    } else {
                        format!("T{}", i + 1)
                    }
                )
            })
            .collect::<String>()
    };
    let module = check(&chain(4), Target::S7_1500).unwrap();
    assert_eq!(module.records[0].depth, 4);
    let emitted = compile(&chain(4), Target::S7_1500).unwrap();
    assert!(emitted.find("TYPE \"ox_T3\"").unwrap() < emitted.find("TYPE \"ox_T0\"").unwrap());
    assert!(check(&chain(5), Target::S7_1500).is_err());
    for source in [
        format!("{prefix}struct A {{ v:A }}"),
        format!("{prefix}struct A {{ v:B }} {prefix}struct B {{ v:A }}"),
        format!("{prefix}struct A {{ v:Unknown }}"),
        format!("{prefix}struct A {{ v:bool }} {prefix}struct a {{ v:i16 }}"),
    ] {
        assert!(check(&source, Target::S7_1500).is_err());
    }
    // Repeated nested types cannot multiply beyond the same leaf budget.
    let source =
        format!("{prefix}struct Child {{ {fields} }} {prefix}struct Parent {{ a:Child,b:Child }}");
    assert!(check(&source, Target::S7_1500).is_err());
}

#[test]
fn invalid_initialization_copy_contract_and_aliases_remain_rejected() {
    for (from, to) in [
        ("#[derive(Clone, Copy)]", ""),
        ("#[derive(Clone, Copy)]", "#[derive(Clone)]"),
        (
            "#[derive(Clone, Copy)]",
            "#[derive(Clone, Copy, PartialEq)]",
        ),
        ("count: i16", "count: &i16"),
        ("count: i16", "pub count: i16"),
        ("count: counter,", ""),
        ("count: counter,", "unknown: counter,"),
        ("count: counter,", "count: true,"),
        ("count: counter,", "count: counter, count: 1i16,"),
        ("let mut original", "let original"),
        ("original.left.count = 0i16;", "original.left.count = true;"),
        ("chosen.left.count", "&chosen.left.count"),
        (
            "chosen.left.count",
            "if chosen == copy { 1i16 } else { 0i16 }",
        ),
        ("pub struct Pair", "pub struct Pair<T>"),
        ("pub struct Pair", "pub struct i16"),
    ] {
        assert!(SOURCE.contains(from));
        let source = SOURCE.replace(from, to);
        assert!(check(&source, Target::S7_1500).is_err(), "{from} -> {to}");
        assert!(compile(&source, Target::S7_1500).is_err());
    }
}

#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the existing ADR contract"
)]
#[path = "../../../examples/state/motor.rs"]
mod native_motor;

#[test]
fn aggregate_locals_coexist_with_scalar_instance_state() {
    let source = include_str!("../../../examples/state/motor.rs").replace(
        "self.last = sample / 2;",
        "let scratch = Scratch { value: sample }; self.last = scratch.value / 2;",
    );
    let source = format!("{source}\n#[derive(Clone, Copy)] struct Scratch {{ value: i16 }}");
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(&source, target).unwrap();
        let mut ir = support::interpreter::Interpreter::new(&module);
        let mut native = native_motor::MOTOR_A;
        let _unused_second_native = native_motor::MOTOR_B;
        for sample in [i16::MIN, -3, 0, i16::MAX] {
            assert_eq!(
                ir.call(
                    0,
                    &[Value::Bool(true), Value::Bool(false), Value::Int(sample)]
                ),
                Value::Bool(native.update(true, false, sample))
            );
            assert_eq!(ir.states[0], [Value::Bool(true), Value::Int(sample / 2)]);
            assert_eq!(ir.states[1], [Value::Bool(false), Value::Int(7)]);
        }
        let emitted = compile(&source, target).unwrap();
        assert!(emitted.contains("TYPE \"ox_Scratch\""));
        assert_eq!(emitted.matches("\nDATA_BLOCK ").count(), 2);
    }
}
