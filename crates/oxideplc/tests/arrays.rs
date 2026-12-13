mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, check, compile};
use support::interpreter::{Value, scalar};
#[path = "../../../examples/arrays/fixed.rs"]
mod native;
const SOURCE: &str = include_str!("../../../examples/arrays/fixed.rs");

#[test]
fn arrays_copy_boundaries_and_initializer_order_match_native() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        for input in i16::MIN..=i16::MAX {
            for gate in [false, true] {
                let args = [Value::Int(input), Value::Bool(gate)];
                assert_eq!(
                    scalar(&module, "array_trace", &args),
                    Value::Int(native::array_trace(input, gate))
                );
                assert_eq!(
                    scalar(&module, "repeated_once", &args),
                    Value::Int(native::repeated_once(input, gate))
                );
            }
        }
        assert_eq!(
            (
                module.records[0].depth,
                module.records[0].leaf_count,
                module.records[0].logical_bits
            ),
            (2, 5, 50)
        );
        assert_eq!(
            compile(SOURCE, target).unwrap(),
            include_str!("../../../docs/snapshots/arrays.scl").replace("\r\n", "\n")
        );
        assert_eq!(
            compile(SOURCE, target).unwrap(),
            compile(SOURCE, target).unwrap()
        );
    }
}
#[test]
fn static_array_size_and_literal_index_limits_are_explicit() {
    for target in [Target::S7_1200, Target::S7_1500] {
        for length in [1, 32] {
            let source = format!(
                "fn f() -> i16 {{ let a: [i16; {length}] = [-32768i16; {length}]; a[{}usize] }}",
                length - 1
            );
            let module = check(&source, target).unwrap();
            assert_eq!(scalar(&module, "f", &[]), Value::Int(i16::MIN));
            assert!(
                compile(&source, target)
                    .unwrap()
                    .contains(&format!("Array[0..{}] of Int", length - 1))
            );
        }
        for length in [0, 33] {
            let source = format!("fn f() -> i16 {{ let a=[0i16;{length}]; 0i16 }}");
            assert_eq!(check(&source, target).unwrap_err().code, "OXIDE-E0010");
        }
        for index in [
            "3",
            "-1",
            "0i16",
            "idx",
            "1 + 1",
            "if flag { 0 } else { 1 }",
            "0..2",
            "32usize",
            "999999999999999999999999999999usize",
        ] {
            let source =
                format!("fn f(idx:i16,flag:bool)->i16 {{ let a=[1i16,2i16,3i16]; a[{index}] }}");
            assert_eq!(
                check(&source, target).unwrap_err().code,
                "OXIDE-E0013",
                "{source}"
            );
            let write = format!(
                "fn f(idx:i16,flag:bool)->i16 {{ let mut a=[1i16,2i16,3i16]; a[{index}]=0i16; a[0] }}"
            );
            assert_eq!(
                check(&write, target).unwrap_err().code,
                "OXIDE-E0013",
                "{write}"
            );
        }
        let source = "#[derive(Clone, Copy)] struct TooBig { a:[i16;32], extra:bool }";
        assert_eq!(check(source, target).unwrap_err().code, "OXIDE-E0010");
    }
}
#[test]
fn invalid_array_types_initializers_and_writes_are_rejected() {
    for source in [
        "fn f()->bool { let a=[]; true }",
        "fn f()->i16 { let a=[1i16,true]; a[0] }",
        "fn f()->i16 { let a:[[i16;2];2]=[[1i16;2];2]; 0i16 }",
        "fn f()->i16 { let a=[1i16;3]; a[0]=0i16; a[0] }",
        "fn f()->i16 { let mut a=[1i16;3]; a[0]=true; a[0] }",
        "fn f()->i16 { let a:[i16;2]=[1i16;3]; a[0] }",
        "fn f()->i16 { let a=[1i16;3]; let b=&a; a[0] }",
        "fn f(a:[i16;3])->i16 { a[0] }",
        "fn f()->[i16;3] { [1i16;3] }",
        "fn f()->i16 { let a=[1i16;3]; a[0] + 1 }",
        "fn f()->bool { let a=[true;3]; a==a }",
        "fn f()->i16 { let a=[1i16;1 + 2]; a[0] }",
    ] {
        assert!(check(source, Target::S7_1500).is_err(), "{source}");
        assert!(compile(source, Target::S7_1500).is_err());
    }
}
#[test]
fn repeat_expression_is_evaluated_once_not_once_per_element() {
    let module = check(SOURCE, Target::S7_1500).unwrap();
    assert!(native::repeat_bool_once());
    assert_eq!(
        scalar(&module, "repeat_bool_once", &[]),
        Value::Bool(native::repeat_bool_once())
    );
}

#[allow(
    clippy::new_without_default,
    reason = "existing scalar state constructor contract"
)]
#[path = "../../../examples/state/motor.rs"]
mod native_motor;
#[test]
fn local_arrays_preserve_scalar_instance_isolation() {
    let source = include_str!("../../../examples/state/motor.rs").replace(
        "self.last = sample / 2;",
        "let array = [sample; 2]; self.last = array[1] / 2;",
    );
    let module = check(&source, Target::S7_1500).unwrap();
    let mut ir = support::interpreter::Interpreter::new(&module);
    let mut native = native_motor::MOTOR_A;
    let _other = native_motor::MOTOR_B;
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
    assert!(
        compile(&source, Target::S7_1500)
            .unwrap()
            .contains("Array[0..1] of Int")
    );
}
