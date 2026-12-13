mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, check, compile};
use support::interpreter::{Interpreter, Value};
#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the ADR contract"
)]
mod motor {
    include!("../../../examples/state/motor.rs");
    pub fn state(value: &Motor) -> Vec<Value> {
        vec![Value::Bool(value.running), Value::Int(value.last)]
    }
    use super::Value;
}
#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the ADR contract"
)]
mod flow {
    include!("../../../examples/state/flow.rs");
    pub fn state(value: &Flow) -> Vec<Value> {
        vec![Value::Bool(value.flag), Value::Int(value.held)]
    }
    use super::Value;
}
const MOTOR: &str = include_str!("../../../examples/state/motor.rs");
const FLOW: &str = include_str!("../../../examples/state/flow.rs");

#[test]
fn motor_instances_match_native_over_repeated_calls_and_reconstruction() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(MOTOR, target).unwrap();
        let mut ir = Interpreter::new(&module);
        let mut native = [motor::MOTOR_A, motor::MOTOR_B];
        assert_eq!(
            ir.states,
            native.iter().map(motor::state).collect::<Vec<_>>()
        );
        for (index, sample) in (i16::MIN..=i16::MAX).enumerate() {
            let id = index % 2;
            let start = index % 3 == 0;
            let stop = index % 7 == 0;
            let actual = ir.call(
                id,
                &[Value::Bool(start), Value::Bool(stop), Value::Int(sample)],
            );
            assert_eq!(actual, Value::Bool(native[id].update(start, stop, sample)));
            // Includes the skipped instance's entire state on every call.
            assert_eq!(
                ir.states,
                native.iter().map(motor::state).collect::<Vec<_>>()
            );
            if index == 32768 {
                ir.reconstruct(0);
                native[0] = motor::Motor::new();
            }
        }
        assert_eq!(
            ir.states,
            native.iter().map(motor::state).collect::<Vec<_>>()
        );
    }
}

#[test]
fn state_order_short_circuit_helpers_and_fresh_locals_match_native() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(FLOW, target).unwrap();
        let mut ir = Interpreter::new(&module);
        let mut native = [flow::FLOW_A, flow::FLOW_B];
        assert_eq!(
            ir.states,
            native.iter().map(flow::state).collect::<Vec<_>>()
        );
        for round in 0..8 {
            for (index, sample) in [i16::MIN, -32767, -3, -1, 0, 1, 2, 32766, i16::MAX]
                .into_iter()
                .enumerate()
            {
                for gate in [false, true] {
                    let id = (round + index) % 2;
                    assert_eq!(
                        ir.call(id, &[Value::Bool(gate), Value::Int(sample)]),
                        Value::Int(native[id].step(gate, sample))
                    );
                    assert_eq!(
                        ir.states,
                        native.iter().map(flow::state).collect::<Vec<_>>()
                    );
                }
            }
        }
        ir.reconstruct(1);
        native[1] = flow::Flow::new();
        assert_eq!(
            ir.states,
            native.iter().map(flow::state).collect::<Vec<_>>()
        );
    }
}

#[test]
fn definition_only_blocks_emit_deterministically_and_roots_are_complete() {
    let source = include_str!("../../../examples/state/motor_definition.rs");
    let expected = include_str!("../../../docs/snapshots/motor_fb.scl").replace("\r\n", "\n");
    for target in [Target::S7_1200, Target::S7_1500] {
        let actual = compile(source, target).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual, compile(source, target).unwrap());
        assert_eq!(
            compile(MOTOR, target)
                .unwrap()
                .matches("\nDATA_BLOCK ")
                .count(),
            2
        );
        // Helpers, local temporaries, short-circuit code and i16 result emission.
        let definition = FLOW.split("#[plc::data_block]").next().unwrap();
        let emitted = compile(definition, target).unwrap();
        assert!(emitted.contains("FUNCTION \"ox_helper\""));
        assert_eq!(
            emitted,
            include_str!("../../../docs/snapshots/flow_fb.scl").replace("\r\n", "\n")
        );
        assert!(emitted.contains("VAR_TEMP"));
        assert!(emitted.contains("result : Int;"));
        assert!(emitted.contains("s1 : Int := INT#-7;"));
        assert!(emitted.contains("#result :="));
        assert!(!emitted.contains("DATA_BLOCK"));
        let extra = "#[oxideplc::function_block] struct Extra { value: i16 } impl Extra { const fn new() -> Self { Self { value: -1i16 } } #[oxideplc::cycle] fn update(&mut self, input: i16) -> i16 { self.value = input / 2; self.value } }";
        let combined = compile(&format!("{source}\n{extra}"), target).unwrap();
        assert_eq!(combined.matches("\nFUNCTION_BLOCK ").count(), 2);
        assert!(combined.contains("s0 : Int := INT#-1;"));
    }
}

#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the ADR contract"
)]
mod order {
    include!("../../../examples/state/order.rs");
    pub fn state(value: &Order) -> Vec<super::Value> {
        vec![super::Value::Bool(value.flag)]
    }
}

#[test]
fn eager_state_read_is_captured_before_rhs_state_changes() {
    let source = include_str!("../../../examples/state/order.rs");
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(source, target).unwrap();
        let mut ir = Interpreter::new(&module);
        let mut native = order::ORDER_INSTANCE;
        for gate in [true, false, false, true, true, false, true, false] {
            assert_eq!(
                ir.call(0, &[Value::Bool(gate)]),
                Value::Bool(native.step(gate))
            );
            assert_eq!(ir.states[0], order::state(&native));
        }
        let definition = source.split("#[oxideplc::data_block]").next().unwrap();
        let emitted = compile(definition, target).unwrap();
        assert!(emitted.contains("#v2 := #s0;"));
    }
}

#[test]
fn invalid_state_aliasing_is_rejected_before_definition_emission() {
    let source = include_str!("../../../examples/state/motor_definition.rs").replace("\r\n", "\n");
    for replacement in [
        "&self.running",
        "&mut self.running",
        "self",
        "self.update(start, stop, sample)",
    ] {
        let source = source.replace("self.running\n    }", &format!("{replacement}\n    }}"));
        for target in [Target::S7_1200, Target::S7_1500] {
            assert!(check(&source, target).is_err());
            assert!(compile(&source, target).is_err());
        }
    }
}
