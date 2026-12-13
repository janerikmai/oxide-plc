mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, check, compile, ir::InitialValue};
use support::interpreter::{Interpreter, Value};

#[allow(
    clippy::new_without_default,
    reason = "explicit constructor is the ADR contract"
)]
mod native {
    include!("../../../examples/state/instances.rs");
    use super::Value;
    pub fn drive_state(value: &Drive) -> Vec<Value> {
        vec![Value::Bool(value.enabled), Value::Int(value.level)]
    }
    pub fn sensor_state(value: &Sensor) -> Vec<Value> {
        vec![Value::Bool(value.healthy), Value::Int(value.bias)]
    }
}
const SOURCE: &str = include_str!("../../../examples/state/instances.rs");

#[test]
fn full_modules_match_db_snapshots_and_resolved_linkage() {
    let fixtures = [
        (
            include_str!("../../../examples/state/motor.rs"),
            include_str!("../../../docs/snapshots/motor_fb_db.scl"),
        ),
        (
            include_str!("../../../examples/state/flow.rs"),
            include_str!("../../../docs/snapshots/flow_fb_db.scl"),
        ),
        (
            SOURCE,
            include_str!("../../../docs/snapshots/instances_fb_db.scl"),
        ),
    ];
    for (source, snapshot) in fixtures {
        for target in [Target::S7_1200, Target::S7_1500] {
            let module = check(source, target).unwrap();
            let emitted = compile(source, target).unwrap();
            assert_eq!(emitted, snapshot.replace("\r\n", "\n"));
            assert_eq!(emitted, compile(source, target).unwrap());
            let dbs: Vec<_> = emitted.split("\nDATA_BLOCK ").skip(1).collect();
            assert_eq!(dbs.len(), module.instances.len());
            let first_db = emitted.find("\nDATA_BLOCK ").unwrap();
            for block in &module.blocks {
                assert!(
                    emitted
                        .find(&format!("FUNCTION_BLOCK \"ox_{}\"", block.name))
                        .unwrap()
                        < first_db
                );
            }
            for (db, instance) in dbs.iter().zip(&module.instances) {
                let block = &module.blocks[instance.block];
                assert!(db.starts_with(&format!(
                    "\"ox_{}\"\nVERSION : 0.1\n\"ox_{}\"\nBEGIN\n",
                    instance.name, block.name
                )));
                assert_eq!(db.matches(" := ").count(), block.fields.len());
                for field in &block.fields {
                    let value = match field.initial {
                        InitialValue::Bool(b) => {
                            if b {
                                "TRUE".into()
                            } else {
                                "FALSE".into()
                            }
                        }
                        InitialValue::Integer(n) => format!("INT#{n}"),
                        InitialValue::Enum { variant, .. } => format!("INT#{variant}"),
                    };
                    assert!(db.contains(&format!("    s{} := {};\n", field.id, value)));
                }
                assert!(!db.contains("VAR_TEMP"));
                assert!(!db.contains("RETAIN"));
            }
        }
    }
}

#[test]
fn forward_roots_and_different_block_types_have_independent_initial_state() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        assert_eq!(
            module
                .instances
                .iter()
                .map(|i| (i.id, i.name.as_str(), i.block))
                .collect::<Vec<_>>(),
            [(0, "SENSOR_B", 1), (1, "DRIVE_A", 0), (2, "DRIVE_B", 0)]
        );
        let mut ir = Interpreter::new(&module);
        let mut sensor = native::SENSOR_B;
        let mut a = native::DRIVE_A;
        let b = native::DRIVE_B;
        assert_eq!(
            ir.states,
            [
                native::sensor_state(&sensor),
                native::drive_state(&a),
                native::drive_state(&b)
            ]
        );
        for sample in [i16::MIN, -1, 0, 1, i16::MAX] {
            assert_eq!(
                ir.call(1, &[Value::Int(sample)]),
                Value::Int(a.update(sample))
            );
            assert_eq!(
                ir.call(0, &[Value::Bool(sample < 0)]),
                Value::Bool(sensor.update(sample < 0))
            );
            assert_eq!(
                ir.states,
                [
                    native::sensor_state(&sensor),
                    native::drive_state(&a),
                    native::drive_state(&b)
                ]
            );
        }
        ir.reconstruct(1);
        a = native::Drive::new();
        assert_eq!(
            ir.states,
            [
                native::sensor_state(&sensor),
                native::drive_state(&a),
                native::drive_state(&b)
            ]
        );
    }
}

#[test]
fn invalid_roots_and_initializers_fail_before_emission() {
    for (from, to) in [
        ("pub const DRIVE_B", "pub const drive_a"),
        ("pub const DRIVE_B", "pub const Sensor"),
        ("pub const DRIVE_B", "pub const gen"),
        ("const SENSOR_B: Sensor", "const SENSOR_B: Unknown"),
        ("= Sensor::new();", "= Drive::new();"),
        ("= Sensor::new();", "= Sensor::new(1);"),
        ("= Sensor::new();", "= Sensor::missing();"),
        ("level: -32768i16,", ""),
        ("level: -32768i16", "level: 32768i16"),
        ("level: -32768i16", "level: true"),
        ("level: -32768i16", "level: 0i16, level: 1i16"),
        ("level: -32768i16", "level: helper()"),
        (
            "#[oxideplc::data_block]",
            "#[oxideplc::data_block(address = 1)]",
        ),
        (
            "#[oxideplc::data_block]",
            "#[oxideplc::data_block(path = \"secret.scl\")]",
        ),
        ("#[oxideplc::data_block]", "#[oxideplc::data_block(retain)]"),
    ] {
        assert!(SOURCE.contains(from));
        let source = SOURCE.replace(from, to);
        for target in [Target::S7_1200, Target::S7_1500] {
            let error = check(&source, target).expect_err(&source);
            assert!(error.location.line > 0 && error.location.column > 0);
            assert!(compile(&source, target).is_err());
        }
    }
}
