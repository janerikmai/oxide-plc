mod support {
    pub mod interpreter;
}
use oxide_compiler::{
    Target, analyze, check, compile,
    ir::InitialValue,
    lifecycle::{LifecycleEvent as Event, apply_event},
};
use oxideplc::{Lifecycle, LifecycleEvent};
use support::interpreter::{Interpreter, Value};
#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the state contract"
)]
mod native {
    include!("../../../examples/lifecycle/retained.rs");
    pub fn state(memory: &Memory) -> Vec<super::Value> {
        vec![
            super::Value::Int(memory.saved),
            super::Value::Enum {
                enumeration: 0,
                variant: match memory.phase {
                    Phase::Idle => 0,
                    Phase::Active => 1,
                },
            },
            super::Value::Bool(memory.armed),
            super::Value::Bool(memory.transient),
        ]
    }
}
#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the state contract"
)]
mod ordinary {
    include!("../../../examples/state/motor.rs");
    pub fn state(m: &Motor) -> Vec<super::Value> {
        vec![super::Value::Bool(m.running), super::Value::Int(m.last)]
    }
}
const SOURCE: &str = include_str!("../../../examples/lifecycle/retained.rs");
fn native_event(event: Event) -> LifecycleEvent {
    match event {
        Event::ColdStart => LifecycleEvent::ColdStart,
        Event::WarmRestart => LifecycleEvent::WarmRestart,
        Event::Reinitialize => LifecycleEvent::Reinitialize,
    }
}
#[test]
fn cold_warm_reinitialization_traces_preserve_only_declared_fields_and_isolate_instances() {
    let module = analyze(SOURCE).unwrap();
    assert_eq!(
        module.blocks[0]
            .fields
            .iter()
            .map(|f| f.retain)
            .collect::<Vec<_>>(),
        [true, true, true, false]
    );
    let initial = vec![
        Value::Int(7),
        Value::Enum {
            enumeration: 0,
            variant: 0,
        },
        Value::Bool(false),
        Value::Bool(false),
    ];
    let mut ir = Interpreter::new(&module);
    let mut objects = [native::MEMORY_A, native::MEMORY_B];
    assert_eq!(ir.states, [initial.clone(), initial.clone()]);
    for (instance, value) in [(0, 123), (1, -456)] {
        assert_eq!(
            ir.call(instance, &[Value::Int(value), Value::Bool(true)]),
            Value::Int(objects[instance].update(value, true))
        );
    }
    let before_b = ir.states[1].clone();
    ir.lifecycle(0, Event::WarmRestart).unwrap();
    objects[0].apply_lifecycle(LifecycleEvent::WarmRestart);
    assert_eq!(
        ir.states[0],
        vec![
            Value::Int(123),
            Value::Enum {
                enumeration: 0,
                variant: 1
            },
            Value::Bool(true),
            Value::Bool(false)
        ]
    );
    assert_eq!(ir.states[1], before_b);
    for (instance, event) in [
        (0, Event::WarmRestart),
        (1, Event::Reinitialize),
        (0, Event::ColdStart),
        (1, Event::WarmRestart),
    ] {
        ir.lifecycle(instance, event).unwrap();
        objects[instance].apply_lifecycle(native_event(event));
        for (i, object) in objects.iter().enumerate() {
            assert_eq!(ir.states[i], native::state(object));
        }
    }
    assert_eq!(ir.states, [initial.clone(), initial]);
    for input in [i16::MIN, -1, 0, i16::MAX] {
        assert_eq!(
            ir.call(0, &[Value::Int(input), Value::Bool(false)]),
            Value::Int(objects[0].update(input, false))
        );
        assert_eq!(ir.states[0], native::state(&objects[0]));
    }
}
#[test]
fn unmarked_fields_reset_on_every_lifecycle_event_but_persist_between_cycles() {
    let source = include_str!("../../../examples/state/motor.rs");
    let module = analyze(source).unwrap();
    for event in [Event::ColdStart, Event::WarmRestart, Event::Reinitialize] {
        let mut ir = Interpreter::new(&module);
        let mut m = ordinary::MOTOR_A;
        let untouched = ordinary::MOTOR_B;
        m.update(true, false, 100);
        ir.call(0, &[Value::Bool(true), Value::Bool(false), Value::Int(100)]);
        m.apply_lifecycle(native_event(event));
        ir.lifecycle(0, event).unwrap();
        assert_eq!(ir.states[0], ordinary::state(&m));
        assert_eq!(ir.states[1], ordinary::state(&untouched));
        assert_eq!(ir.states[0], [Value::Bool(false), Value::Int(7)]);
    }
}
#[test]
fn invalid_retained_image_rejects_warm_without_partial_reset_and_cold_discards_it() {
    let module = analyze(SOURCE).unwrap();
    let mut ir = Interpreter::new(&module);
    ir.call(0, &[Value::Int(99), Value::Bool(true)]);
    for tag in [-1, 2, i16::MAX] {
        ir.states[0][1] = Value::Enum {
            enumeration: 0,
            variant: tag,
        };
        let before = ir.states.clone();
        assert!(ir.lifecycle(0, Event::WarmRestart).is_err());
        assert_eq!(ir.states, before);
    }
    for event in [Event::ColdStart, Event::Reinitialize] {
        ir.states[0][1] = Value::Enum {
            enumeration: 99,
            variant: -1,
        };
        ir.lifecycle(0, event).unwrap();
        assert_eq!(ir.states[0], native::state(&native::Memory::new()));
    }
    let block = &module.blocks[0];
    let mut short = vec![InitialValue::Integer(99)];
    let before = short.clone();
    assert!(apply_event(block, &module.enums, &mut short, Event::ColdStart).is_err());
    assert_eq!(short, before);
    let mut values = block.fields.iter().map(|f| f.initial).collect::<Vec<_>>();
    values[0] = InitialValue::Bool(true);
    let before = values.clone();
    assert!(apply_event(block, &module.enums, &mut values, Event::WarmRestart).is_err());
    assert_eq!(values, before);
}
#[test]
fn retention_intent_is_native_only_and_invalid_declarations_are_located() {
    assert!(analyze(SOURCE).is_ok());
    for target in [Target::S7_1200, Target::S7_1500] {
        let error = check(SOURCE, target).unwrap_err();
        assert_eq!(error.code, "OXIDE-E0016");
        assert!(error.location.line > 1);
        assert!(compile(SOURCE, target).is_err());
    }
    let canonical = SOURCE
        .replace("use oxideplc as plc;", "")
        .replace("plc::", "oxideplc::");
    assert!(analyze(&canonical).is_ok());
    for source in [
        SOURCE.replace("#[plc::retain]", "#[plc::retain(warm)]"),
        SOURCE.replace("#[plc::retain]", "#[plc::retain]\n#[plc::retain]"),
        SOURCE.replace("#[plc::retain]", "#[plc::retain = true]"),
        SOURCE.replace("#[plc::retain]", "#[other::retain]"),
        SOURCE.replace("#[plc::retain]", "#[retain]"),
        SOURCE.replace("#[plc::retain]", "#[plc::cold_start]"),
        SOURCE.replace("saved: i16,", "saved: [i16; 2],"),
        SOURCE.replace(
            "#[plc::function_block]",
            "#[plc::function_block]\n#[plc::retain]",
        ),
        "#[derive(Clone,Copy)] struct Bad { #[oxideplc::retain] x:bool }".into(),
    ] {
        let error = analyze(&source).unwrap_err();
        assert!(error.location.line > 0);
    }
}

#[test]
fn all_retained_block_preserves_fields_on_warm_and_resets_on_reinitialization() {
    #[oxideplc::function_block]
    struct Retained {
        #[oxideplc::retain]
        flag: bool,
    }
    impl Retained {
        const fn new() -> Self {
            Self { flag: false }
        }
    }
    let source = "#[oxideplc::function_block] struct Retained { #[oxideplc::retain] flag:bool } impl Retained { const fn new()->Self {Self{flag:false}} #[oxideplc::cycle] fn update(&mut self)->bool { self.flag } }";
    let module = analyze(source).unwrap();
    let mut object = Retained::new();
    object.flag = true;
    let mut state = [InitialValue::Bool(true)];
    for event in [Event::WarmRestart, Event::Reinitialize, Event::ColdStart] {
        object.apply_lifecycle(native_event(event));
        apply_event(&module.blocks[0], &module.enums, &mut state, event).unwrap();
        assert_eq!(state, [InitialValue::Bool(object.flag)]);
        assert_eq!(object.flag, event == Event::WarmRestart);
    }
}
