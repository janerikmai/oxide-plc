use oxide_compiler::{Target, analyze, check, compile};

#[path = "../../oxideplc/tests/support/interpreter.rs"]
mod ir_oracle;

#[path = "../../../examples/iec/arithmetic.rs"]
mod native_arithmetic;
// The zero-trip fixture intentionally verifies no body execution.
#[allow(clippy::reversed_empty_ranges)]
#[path = "../../../examples/iec/control.rs"]
mod native_control;
#[path = "../../../examples/iec/order.rs"]
mod native_order;
const FIXTURES: [(&str, &str, &str); 3] = [
    (
        "arithmetic",
        include_str!("../../../examples/iec/arithmetic.rs"),
        include_str!("../../../docs/snapshots/iec-arithmetic.st"),
    ),
    (
        "control",
        include_str!("../../../examples/iec/control.rs"),
        include_str!("../../../docs/snapshots/iec-control.st"),
    ),
    (
        "order",
        include_str!("../../../examples/iec/order.rs"),
        include_str!("../../../docs/snapshots/iec-order.st"),
    ),
];

#[test]
fn scalar_profile_snapshots_are_deterministic_without_siemens_extensions() {
    assert_eq!(Target::IecSt.output_extension(), "st");
    for (_, source, snapshot) in FIXTURES {
        let output = compile(source, Target::IecSt).unwrap();
        assert_eq!(output, snapshot.replace("\r\n", "\n"));
        assert_eq!(compile(source, Target::IecSt).unwrap(), output);
        for extension in [
            "VERSION",
            "VAR_TEMP",
            "#v",
            "#ox_",
            "DATA_BLOCK",
            "BEGIN",
            "FUNCTION \"",
        ] {
            assert!(!output.contains(extension), "{extension}");
        }
    }
}

#[test]
fn scalar_profile_rejects_all_unmapped_declarations_and_preserves_physical_gates() {
    for source in [
        include_str!("../../../examples/aggregates/records.rs"),
        include_str!("../../../examples/arrays/fixed.rs"),
        include_str!("../../../examples/enums/controller.rs"),
        include_str!("../../../examples/generics/samples.rs"),
        include_str!("../../../examples/state/motor_definition.rs"),
        include_str!("../../../examples/state/instances.rs"),
        "#[derive(Clone,Copy)] struct Unused{value:bool} fn scalar()->bool{true}",
        "#[derive(Clone,Copy,PartialEq,Eq)] enum Unused{Idle} fn scalar()->bool{true}",
        "fn scalar()->bool{ let values=[true;1]; true }",
    ] {
        analyze(source).unwrap();
        let error = check(source, Target::IecSt).unwrap_err();
        assert_eq!(error.code, "OXIDE-E0021");
        assert!(error.location.line > 0 && error.location.column > 0);
        assert_eq!(compile(source, Target::IecSt).unwrap_err().code, error.code);
        // These are profile exclusions, not a relaxation of the shared validator.
        check(source, Target::S7_1500).unwrap();
    }
    for (source, code) in [
        (
            include_str!("../../../examples/lifecycle/retained.rs"),
            "OXIDE-E0016",
        ),
        (
            include_str!("../../../examples/cyclic/controller.rs"),
            "OXIDE-E0017",
        ),
        (
            include_str!("../../../examples/timers/basic.rs"),
            "OXIDE-E0018",
        ),
        (
            include_str!("../../../examples/counters/basic.rs"),
            "OXIDE-E0019",
        ),
    ] {
        assert_eq!(compile(source, Target::IecSt).unwrap_err().code, code);
    }
    for source in [
        "fn bad()->i16{32767+1}",
        "fn bad()->i16{32768}",
        "fn bad()->i16{-32769}",
    ] {
        assert_eq!(
            check(source, Target::IecSt).unwrap_err().code,
            "OXIDE-E0007"
        );
    }
}

#[derive(Clone, Copy)]
enum Value {
    Int(i16),
    Bool(bool),
}
impl Value {
    fn ir(self) -> ir_oracle::Value {
        match self {
            Self::Int(n) => ir_oracle::Value::Int(n),
            Self::Bool(b) => ir_oracle::Value::Bool(b),
        }
    }
    fn literal(self) -> String {
        match self {
            Self::Int(n) => format!("INT#{n}"),
            Self::Bool(b) => format!("BOOL#{}", b.to_string().to_uppercase()),
        }
    }
    fn ty(self) -> &'static str {
        match self {
            Self::Int(_) => "INT",
            Self::Bool(_) => "BOOL",
        }
    }
    fn expected(self) -> String {
        match self {
            Self::Int(n) => n.to_string(),
            Self::Bool(b) => b.to_string().to_uppercase(),
        }
    }
}
struct Case {
    function: &'static str,
    arguments: Vec<Value>,
    expected: Value,
}

fn native_cases() -> [Vec<Case>; 3] {
    let mut cases: [Vec<Case>; 3] = Default::default();
    use Value::{Bool, Int};
    for value in [i16::MIN, -257, -3, -1, 0, 1, 3, 257, i16::MAX] {
        for flag in [false, true] {
            cases[0].push(Case {
                function: "arithmetic",
                arguments: vec![Int(value), Bool(flag)],
                expected: Int(native_arithmetic::arithmetic(value, flag)),
            });
            cases[0].push(Case {
                function: "division",
                arguments: vec![Int(value), Bool(flag)],
                expected: Int(native_arithmetic::division(value, flag)),
            });
            cases[1].push(Case {
                function: "repeated",
                arguments: vec![Bool(flag), Int(value)],
                expected: Int(native_control::repeated(flag, value)),
            });
            cases[1].push(Case {
                function: "branch_value",
                arguments: vec![Bool(flag), Int(value)],
                expected: Int(native_control::branch_value(flag, value)),
            });
        }
    }
    for a in [i16::MIN, 0, i16::MAX] {
        for b in [i16::MIN, 0, i16::MAX] {
            for mode in 0..6 {
                cases[0].push(Case {
                    function: "comparison",
                    arguments: vec![Int(a), Int(b), Int(mode)],
                    expected: Bool(native_arithmetic::comparison(a, b, mode)),
                });
            }
        }
    }
    for a in [false, true] {
        for b in [false, true] {
            cases[0].push(Case {
                function: "booleans",
                arguments: vec![Bool(a), Bool(b)],
                expected: Bool(native_arithmetic::booleans(a, b)),
            });
        }
    }
    cases[0].push(Case {
        function: "minimum",
        arguments: vec![],
        expected: Int(native_arithmetic::minimum()),
    });
    cases[0].push(Case {
        function: "maximum",
        arguments: vec![],
        expected: Int(native_arithmetic::maximum()),
    });
    for flag in [false, true] {
        cases[1].push(Case {
            function: "toggle",
            arguments: vec![Bool(flag)],
            expected: Bool(native_control::toggle(flag)),
        });
        cases[2].push(Case {
            function: "ordered",
            arguments: vec![Bool(flag)],
            expected: Int(native_order::ordered(flag)),
        });
        cases[2].push(Case {
            function: "short_circuit",
            arguments: vec![Bool(flag)],
            expected: Int(native_order::short_circuit(flag)),
        });
        cases[2].push(Case {
            function: "end_if",
            arguments: vec![Bool(flag)],
            expected: Bool(native_order::end_if(flag)),
        });
    }
    cases
}

/// Explicit development-only oracle gate; never called by the compiler or ordinary CLI.
#[test]
#[ignore = "requires reviewed IronPLC 0.241.0 binaries; set OXIDE_IRONPLCC and OXIDE_IRONPLCVM"]
fn independent_ironplc_parses_compiles_and_executes_each_advertised_feature() {
    use std::{fs, path::PathBuf, process::Command};
    let compiler = PathBuf::from(std::env::var_os("OXIDE_IRONPLCC").expect("set OXIDE_IRONPLCC"));
    let vm = PathBuf::from(std::env::var_os("OXIDE_IRONPLCVM").expect("set OXIDE_IRONPLCVM"));
    for tool in [&compiler, &vm] {
        let output = Command::new(tool).arg("version").output().unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("version 0.241.0"));
    }
    let root = std::env::temp_dir().join(format!("oxide-st-oracle-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let _cleanup = Cleanup(root.clone());
    let cases = native_cases();
    for ((name, source, _), cases) in FIXTURES.into_iter().zip(cases) {
        let st = root.join(format!("{name}.st"));
        fs::write(&st, compile(source, Target::IecSt).unwrap()).unwrap();
        let mut harness = "PROGRAM Probe\nVAR\n".to_string();
        for (i, c) in cases.iter().enumerate() {
            harness.push_str(&format!("r{i} : {};\n", c.expected.ty()));
        }
        harness.push_str("END_VAR\n");
        for (i, c) in cases.iter().enumerate() {
            let args = c
                .arguments
                .iter()
                .enumerate()
                .map(|(i, a)| format!("v{i} := {}", a.literal()))
                .collect::<Vec<_>>()
                .join(", ");
            harness.push_str(&format!("r{i} := ox_{}({args});\n", c.function));
        }
        harness.push_str("END_PROGRAM\nCONFIGURATION Config\nRESOURCE Res ON PLC\nTASK MainTask(INTERVAL := T#1ms, PRIORITY := 1);\nPROGRAM Instance WITH MainTask : Probe;\nEND_RESOURCE\nEND_CONFIGURATION\n");
        let runner = root.join("runner.st");
        fs::write(&runner, harness).unwrap();
        for command in ["check", "compile"] {
            let mut cmd = Command::new(&compiler);
            cmd.current_dir(&root);
            cmd.args([command, "--dialect", "iec61131-3-ed3"])
                .arg(&st)
                .arg(&runner);
            if command == "compile" {
                cmd.arg("-o").arg(root.join("run.iplc"));
            }
            let out = cmd.output().unwrap();
            assert!(
                out.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let out = Command::new(&vm)
            .current_dir(&root)
            .arg("run")
            .arg(root.join("run.iplc"))
            .args(["--scans", "1", "--dump-vars"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let dump = String::from_utf8(out.stdout).unwrap();
        for (i, c) in cases.iter().enumerate() {
            assert_eq!(
                dump.lines()
                    .find(|line| line.starts_with(&format!("r{i}: "))),
                Some(format!("r{i}: {}", c.expected.expected()).as_str()),
                "{name} {}",
                c.function
            );
        }
        eprintln!("IronPLC {name}: {} native-equivalent results", cases.len());
    }
    for invalid in [
        "FUNCTION broken",
        "FUNCTION ox_bad : BOOL\nox_bad := unknown_name;\nEND_FUNCTION",
    ] {
        let path = root.join("invalid.st");
        fs::write(&path, invalid).unwrap();
        let out = Command::new(&compiler)
            .current_dir(&root)
            .args(["check", "--dialect", "iec61131-3-ed3"])
            .arg(path)
            .output()
            .unwrap();
        assert!(!out.status.success(), "validator accepted negative control");
    }
    // IronPLC 0.241.0 accepts these invalid literals: characterize the gap rather
    // than counting them as successful rejection controls or trusting its range check.
    for (literal, wrapped) in [("32768", -32768), ("-32769", 32767)] {
        let source = format!(
            "FUNCTION ox_range : INT\nox_range := INT#{literal};\nEND_FUNCTION\nPROGRAM Probe\nVAR observed:INT;END_VAR\nobserved := ox_range();\nEND_PROGRAM\nCONFIGURATION Config\nRESOURCE Res ON PLC\nTASK MainTask(INTERVAL := T#1ms,PRIORITY := 1);\nPROGRAM Instance WITH MainTask:Probe;\nEND_RESOURCE\nEND_CONFIGURATION\n"
        );
        let path = root.join("range.st");
        fs::write(&path, source).unwrap();
        let out = Command::new(&compiler)
            .current_dir(&root)
            .args(["compile", "--dialect", "iec61131-3-ed3"])
            .arg(&path)
            .arg("-o")
            .arg(root.join("range.iplc"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "review the validator range behavior if its version changes"
        );
        let out = Command::new(&vm)
            .current_dir(&root)
            .arg("run")
            .arg(root.join("range.iplc"))
            .args(["--scans", "1", "--dump-vars"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let dump = String::from_utf8(out.stdout).unwrap();
        assert!(
            dump.lines()
                .any(|line| line == format!("observed: {wrapped}"))
        );
    }
    eprintln!("IronPLC: 2 invalid controls rejected; 2 range-gap probes confirm signed-16 storage");
}

#[test]
fn common_fixture_ir_matches_native_for_every_source_profile() {
    let targets = [Target::S7_1200, Target::S7_1500, Target::IecSt];
    let mut comparisons = 0;
    for ((name, source, _), cases) in FIXTURES.into_iter().zip(native_cases()) {
        let scl = compile(source, Target::S7_1200).unwrap();
        assert_eq!(scl, compile(source, Target::S7_1500).unwrap());
        for target in targets {
            let module = check(source, target).unwrap();
            let output = compile(source, target).unwrap();
            assert_eq!(output, compile(source, target).unwrap());
            let crlf = source.replace("\r\n", "\n").replace('\n', "\r\n");
            assert_eq!(output, compile(&crlf, target).unwrap());
            for case in &cases {
                let args: Vec<_> = case.arguments.iter().map(|v| v.ir()).collect();
                assert_eq!(
                    ir_oracle::scalar(&module, case.function, &args),
                    case.expected.ir(),
                    "{name} {} {target:?}",
                    case.function
                );
                comparisons += 1;
            }
        }
    }
    assert_eq!(comparisons, 420);
    eprintln!(
        "Conformance: 420 checked-IR/native comparisons across 3 source profiles; SCL text not executed"
    );
}

#[test]
fn cross_target_failure_classification_keeps_semantic_and_mapping_boundaries() {
    let targets = [Target::S7_1200, Target::S7_1500, Target::IecSt];
    let long_literal = format!("fn bad()->i16{{{}}}", "1".repeat(257));
    let oversized_source = " ".repeat(oxide_compiler::MAX_SOURCE_BYTES + 1);
    let shared = [
        "fn broken(",
        "fn bad()->i16{32767+1}",
        "fn bad()->i16{32768}",
        "fn bad()->i16{-32769}",
        "fn bad()->i16{1/0}",
        "fn bad()->bool{bad()}",
        "fn bad()->bool{let gen=true;gen}",
        "fn bad()->bool{unknown}",
        "fn bad()->bool{while true{}true}",
        "fn bad()->bool{for _ in 0..33{}true}",
        long_literal.as_str(),
        oversized_source.as_str(),
    ];
    for source in shared {
        let error = analyze(source).unwrap_err();
        for target in targets {
            assert_eq!(check(source, target).unwrap_err(), error);
            assert_eq!(compile(source, target).unwrap_err(), error);
        }
    }
    for (source, code) in [
        (
            include_str!("../../../examples/lifecycle/retained.rs"),
            "OXIDE-E0016",
        ),
        (
            include_str!("../../../examples/cyclic/controller.rs"),
            "OXIDE-E0017",
        ),
        (
            include_str!("../../../examples/timers/basic.rs"),
            "OXIDE-E0018",
        ),
        (
            include_str!("../../../examples/counters/basic.rs"),
            "OXIDE-E0019",
        ),
    ] {
        analyze(source).unwrap();
        let reference = check(source, targets[0]).unwrap_err();
        assert_eq!(reference.code, code);
        for target in targets {
            assert_eq!(check(source, target).unwrap_err(), reference);
            assert_eq!(compile(source, target).unwrap_err(), reference);
        }
    }
    for source in [
        include_str!("../../../examples/aggregates/records.rs"),
        include_str!("../../../examples/arrays/fixed.rs"),
        include_str!("../../../examples/enums/controller.rs"),
        include_str!("../../../examples/generics/samples.rs"),
        include_str!("../../../examples/state/motor_definition.rs"),
        include_str!("../../../examples/state/instances.rs"),
    ] {
        for target in [Target::S7_1200, Target::S7_1500] {
            compile(source, target).unwrap();
        }
        assert_eq!(
            compile(source, Target::IecSt).unwrap_err().code,
            "OXIDE-E0021"
        );
    }
    eprintln!(
        "Conformance: 12 shared failures, 4 physical mapping gates and 6 explicit profile exclusions"
    );
}
