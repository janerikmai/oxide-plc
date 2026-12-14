use std::{
    fs,
    io::Read,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "oxideplc-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn input(&self, source: &str) -> PathBuf {
        let path = self.0.join("input.rs");
        fs::write(&path, source).unwrap();
        path
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn bounded_output(command: &mut Command, timeout: Duration) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Drain both pipes while polling so long diagnostics cannot deadlock the child.
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = thread::spawn(move || {
        let mut bytes = vec![];
        stdout.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let err = thread::spawn(move || {
        let mut bytes = vec![];
        stderr.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            child.kill().unwrap();
            break child.wait().unwrap();
        }
        thread::sleep(Duration::from_millis(5));
    };
    let output = Output {
        status,
        stdout: out.join().unwrap(),
        stderr: err.join().unwrap(),
    };
    assert!(!timed_out, "child exceeded {timeout:?}: {command:?}");
    output
}
fn cli(args: &[&str]) -> Output {
    bounded_output(
        Command::new(env!("CARGO_BIN_EXE_oxideplc")).args(args),
        Duration::from_secs(10),
    )
}

#[test]
fn help_version_and_argument_errors() {
    for arg in ["--help", "--version"] {
        assert!(cli(&[arg]).status.success());
    }
    assert_eq!(
        String::from_utf8(cli(&["--version"]).stdout).unwrap(),
        "oxideplc 1.0.0-alpha.3\n",
        "Package renaming must preserve the executable identity used by editor clients"
    );
    assert!(
        String::from_utf8(cli(&["--help"]).stdout)
            .unwrap()
            .contains("Usage: oxideplc")
    );
    assert_eq!(cli(&[]).status.code(), Some(2));
    assert_eq!(
        cli(&["check", "input.rs", "--target", "unknown"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(cli(&["check", "input.rs"]).status.code(), Some(2));
}
#[test]
fn check_and_build_and_refuse_overwrite() {
    let dir = Directory::new();
    let input = dir.input("pub fn f(a: bool) -> bool { !a }");
    let input = input.to_str().unwrap();
    assert!(
        cli(&["check", input, "--target", "s7-1500"])
            .status
            .success()
    );
    let output = dir.0.join("output.scl");
    let output = output.to_str().unwrap();
    let args = ["build", input, "--target", "s7-1200", "--output", output];
    let built = cli(&args);
    assert!(built.status.success(), "{:?}", built);
    let bytes = fs::read(output).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("END_FUNCTION"));
    assert_eq!(cli(&args).status.code(), Some(1));
    assert_eq!(fs::read(output).unwrap(), bytes);
    assert!(fs::read_to_string(input).unwrap().contains("pub fn f"));
}
#[test]
fn invalid_input_creates_no_output() {
    let dir = Directory::new();
    let input = dir.input("fn f(a: i16) -> i16 { a + 1 }");
    let output = dir.0.join("bad.scl");
    let result = cli(&[
        "build",
        input.to_str().unwrap(),
        "--target",
        "s7-1500",
        "--output",
        output.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(1));
    assert!(!output.exists());
    let error = String::from_utf8(result.stderr).unwrap();
    assert!(error.contains("OXIDE-E0007"));
    assert!(error.contains("input.rs:1:"));
}
#[test]
fn io_and_extension_errors() {
    let dir = Directory::new();
    let input = dir.input("fn f() -> bool { true }");
    assert_eq!(
        cli(&["check", "missing.rs", "--target", "s7-1500"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(
        cli(&["check", "bad.txt", "--target", "s7-1500"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(
        cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            "s7-1500",
            "--output",
            input.to_str().unwrap()
        ])
        .status
        .code(),
        Some(1)
    );
    let invalid = dir.0.join("invalid.rs");
    fs::write(&invalid, [0xff]).unwrap();
    assert_eq!(
        cli(&["check", invalid.to_str().unwrap(), "--target", "s7-1500"])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn reserved_identifier_diagnostic_prevents_output() {
    let dir = Directory::new();
    let input = dir.input("pub fn gen() -> bool { true }");
    let output = dir.0.join("reserved.scl");
    let result = cli(&[
        "build",
        input.to_str().unwrap(),
        "--target",
        "s7-1500",
        "--output",
        output.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(1));
    assert!(!output.exists());
    let diagnostic = String::from_utf8(result.stderr).unwrap();
    assert!(diagnostic.contains("OXIDE-E0004"));
    assert!(diagnostic.contains("'gen' is reserved in Rust 2024"));
    assert!(diagnostic.contains("input.rs:1:8"));
}

#[test]
fn oversized_valid_utf8_reports_size_before_decoding() {
    let dir = Directory::new();
    let limit = oxide_compiler::MAX_SOURCE_BYTES;
    let mut source = "//".to_owned();
    source.push_str(&" ".repeat(limit - 1 - source.len()));
    source.push('€'); // The bounded read ends inside this valid three-byte scalar.
    let input = dir.input(&source);
    let output = dir.0.join("oversized.scl");
    let result = cli(&[
        "build",
        input.to_str().unwrap(),
        "--target",
        "s7-1500",
        "--output",
        output.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(1));
    let diagnostic = String::from_utf8(result.stderr).unwrap();
    assert!(
        diagnostic.contains("source exceeds the 256 KiB limit"),
        "{diagnostic}"
    );
    assert!(!diagnostic.contains("UTF-8"), "{diagnostic}");
    assert!(!output.exists());
}

#[test]
fn hostile_corpus_is_bounded_and_deterministic() {
    let dir = Directory::new();
    let limit = oxide_compiler::MAX_SOURCE_BYTES;
    let base = "fn f() -> bool { true }";
    let padded = |size: usize| format!("{base}\n//{}", " ".repeat(size - base.len() - 3));
    let locals = (0..100)
        .map(|i| format!("let v{i} = true; "))
        .collect::<String>();
    let mut cases: Vec<(&str, Vec<u8>, Option<&str>)> = vec![
        ("valid", base.as_bytes().to_vec(), None),
        ("byte_limit_minus_one", padded(limit - 1).into_bytes(), None),
        ("byte_limit", padded(limit).into_bytes(), None),
        (
            "byte_limit_plus_one",
            padded(limit + 1).into_bytes(),
            Some("256 KiB"),
        ),
        (
            "token_limit",
            format!("fn f() -> bool {{ {locals}if true {{}}; true }}").into_bytes(),
            None,
        ),
        (
            "token_limit_plus_one",
            format!("fn f() -> bool {{ {locals}if true {{}};; true }}").into_bytes(),
            Some("512 tokens"),
        ),
        (
            "nesting_limit",
            format!(
                "fn f() -> bool {{ {}true{} }}",
                "(".repeat(31),
                ")".repeat(31)
            )
            .into_bytes(),
            None,
        ),
        (
            "nesting_limit_plus_one",
            format!(
                "fn f() -> bool {{ {}true{} }}",
                "(".repeat(32),
                ")".repeat(32)
            )
            .into_bytes(),
            Some("nesting"),
        ),
        (
            "opening_limit",
            format!("{base}//{}", "()".repeat(126)).into_bytes(),
            None,
        ),
        (
            "opening_limit_plus_one",
            format!("{base}//{}", "()".repeat(127)).into_bytes(),
            Some("128 opening delimiters"),
        ),
        (
            "expression_limit",
            format!("fn f() -> bool {{ {}true }}", "!".repeat(63)).into_bytes(),
            None,
        ),
        (
            "expression_limit_plus_one",
            format!("fn f() -> bool {{ {}true }}", "!".repeat(64)).into_bytes(),
            Some("64 levels"),
        ),
        (
            "unicode_comment",
            format!("{base}//é世界🙂").into_bytes(),
            None,
        ),
        (
            "unicode_identifier",
            "fn café() -> bool { true }".as_bytes().to_vec(),
            Some("OXIDE-E0004"),
        ),
        ("invalid_utf8", vec![0xff, 0xfe], Some("UTF-8")),
        (
            "nul",
            b"fn f() -> bool { \0 }".to_vec(),
            Some("OXIDE-E0001"),
        ),
        (
            "unclosed_comment",
            b"/* unterminated".to_vec(),
            Some("OXIDE-E0001"),
        ),
        (
            "unclosed_string",
            b"fn f() -> bool { \"unterminated }".to_vec(),
            Some("OXIDE-E0001"),
        ),
        (
            "mismatched_groups",
            b"fn f() -> bool { (true] }".to_vec(),
            Some("OXIDE-E0001"),
        ),
        (
            "huge_identifier",
            format!("fn {}() -> bool {{ true }}", "x".repeat(100_000)).into_bytes(),
            Some("OXIDE-E0004"),
        ),
        (
            "huge_integer",
            format!("fn f() -> i16 {{ {} }}", "9".repeat(100_000)).into_bytes(),
            Some("256-byte limit"),
        ),
        (
            "masked_group_nesting",
            format!(
                "fn f() -> bool {{ {}true{} }}",
                "/* ) */ (".repeat(40),
                ")".repeat(40)
            )
            .into_bytes(),
            Some("nesting"),
        ),
    ];
    cases.push((
        "long_unary_chain",
        format!("fn f() -> bool {{ {}true }}", "!".repeat(500)).into_bytes(),
        Some("64 levels"),
    ));
    cases.push((
        "literal_limit",
        format!("fn f() -> i16 {{ {} }}", "0".repeat(256)).into_bytes(),
        None,
    ));
    cases.push((
        "literal_limit_plus_one",
        format!("fn f() -> i16 {{ {} }}", "0".repeat(257)).into_bytes(),
        Some("256-byte limit"),
    ));
    // Fixed generated mutations exercise truncation and unmatched groups without random seeds.
    for suffix in ["(", "{", "[", "}", ")", "]", "/*", "\"", "'", "#", "@"] {
        cases.push((
            suffix,
            format!("{base}\n{suffix}").into_bytes(),
            Some("error"),
        ));
    }
    for (case_index, (name, bytes, expected_error)) in cases.into_iter().enumerate() {
        let input = dir.0.join(format!("corpus-{case_index}.rs"));
        fs::write(&input, bytes).unwrap();
        let mut previous = None;
        for pass in 0..2 {
            let output = dir.0.join(format!("corpus-{pass}.scl"));
            let result = cli(&[
                "build",
                input.to_str().unwrap(),
                "--target",
                "s7-1500",
                "--output",
                output.to_str().unwrap(),
            ]);
            assert_eq!(
                result.status.code(),
                Some(if expected_error.is_some() { 1 } else { 0 }),
                "{name}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let generated = if let Some(message) = expected_error {
                assert!(
                    String::from_utf8_lossy(&result.stderr).contains(message),
                    "{name}: {}",
                    String::from_utf8_lossy(&result.stderr)
                );
                assert!(!output.exists(), "{name}: rejected source created output");
                None
            } else {
                let bytes = fs::read(&output).unwrap();
                fs::remove_file(&output).unwrap();
                Some(bytes)
            };
            let observed = (result.stderr, generated);
            if let Some(previous) = &previous {
                assert_eq!(previous, &observed, "{name}");
            }
            previous = Some(observed);
        }
    }
}

#[test]
fn output_creation_failures_preserve_existing_paths() {
    let dir = Directory::new();
    let input = dir.input("fn f() -> bool { true }");
    let sentinel = dir.0.join("existing.scl");
    fs::write(&sentinel, b"keep these bytes").unwrap();
    let directory = dir.0.join("directory.scl");
    fs::create_dir(&directory).unwrap();
    let child = directory.join("sentinel");
    fs::write(&child, b"keep this child").unwrap();
    let missing_parent = dir.0.join("absent").join("output.scl");
    for output in [&sentinel, &directory, &missing_parent] {
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            "s7-1500",
            "--output",
            output.to_str().unwrap(),
        ]);
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&result.stderr).contains("cannot create"));
    }
    assert_eq!(fs::read(&sentinel).unwrap(), b"keep these bytes");
    assert_eq!(fs::read(&child).unwrap(), b"keep this child");
    assert!(!missing_parent.parent().unwrap().exists());
    let directory_input = dir.0.join("directory.rs");
    fs::create_dir(&directory_input).unwrap();
    let result = cli(&[
        "check",
        directory_input.to_str().unwrap(),
        "--target",
        "s7-1500",
    ]);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("regular file"));
}

std::cfg_select! {
    unix => {
        mod unix {
            use super::*;

            #[test]
            fn refuses_output_symlinks() {
                let dir = Directory::new();
                let input = dir.input("fn f() -> bool { true }");
                let output = dir.0.join("alias.scl");
                std::os::unix::fs::symlink(&input, &output).unwrap();
                assert_eq!(
                    cli(&[
                        "build",
                        input.to_str().unwrap(),
                        "--target",
                        "s7-1500",
                        "--output",
                        output.to_str().unwrap()
                    ])
                    .status
                    .code(),
                    Some(1)
                );
                assert_eq!(
                    fs::read_to_string(input).unwrap(),
                    "fn f() -> bool { true }"
                );
            }

            #[test]
            fn nonregular_fifo_input_is_rejected_without_waiting_for_a_writer() {
                let dir = Directory::new();
                let input = dir.0.join("fifo.rs");
                assert!(
                    Command::new("mkfifo")
                        .arg(&input)
                        .status()
                        .unwrap()
                        .success()
                );
                let output = dir.0.join("fifo.scl");
                let result = bounded_output(
                    Command::new(env!("CARGO_BIN_EXE_oxideplc")).args([
                        "build",
                        input.to_str().unwrap(),
                        "--target",
                        "s7-1500",
                        "--output",
                        output.to_str().unwrap(),
                    ]),
                    Duration::from_secs(2),
                );
                assert_eq!(result.status.code(), Some(1));
                assert!(String::from_utf8_lossy(&result.stderr).contains("regular file"));
                assert!(!output.exists());
            }

            #[test]
            fn input_symlinks_and_output_aliases_are_rejected() {
                use std::os::unix::fs::symlink;
                let dir = Directory::new();
                let input = dir.input("fn f() -> bool { true }");
                let alias = dir.0.join("alias.rs");
                symlink(&input, &alias).unwrap();
                let result = cli(&["check", alias.to_str().unwrap(), "--target", "s7-1500"]);
                assert_eq!(result.status.code(), Some(1));
                assert!(String::from_utf8_lossy(&result.stderr).contains("regular file"));
                let missing_target = dir.0.join("missing");
                let dangling = dir.0.join("dangling.scl");
                symlink(&missing_target, &dangling).unwrap();
                let hard_link = dir.0.join("hard.scl");
                fs::hard_link(&input, &hard_link).unwrap();
                for output in [&dangling, &hard_link] {
                    assert_eq!(
                        cli(&[
                            "build",
                            input.to_str().unwrap(),
                            "--target",
                            "s7-1500",
                            "--output",
                            output.to_str().unwrap()
                        ])
                        .status
                        .code(),
                        Some(1)
                    );
                }
                assert!(!missing_target.exists());
                assert!(
                    fs::symlink_metadata(&dangling)
                        .unwrap()
                        .file_type()
                        .is_symlink()
                );
                assert_eq!(fs::read(&hard_link).unwrap(), fs::read(&input).unwrap());
            }

            #[test]
            fn failed_write_removes_partial_output() {
                let dir = Directory::new();
                let input = dir.input(&format!(
                    "fn f(a: bool) -> bool {{ {}a }}",
                    "a && ".repeat(20)
                ));
                let output = dir.0.join("partial.scl");
                // Ignore SIGXFSZ in this child only so a file-size limit yields a write error.
                let result = bounded_output(
                    Command::new("/bin/sh").args([
                        "-c",
                        "trap '' XFSZ; ulimit -f 1; exec \"$@\"",
                        "oxideplc-write-test",
                        env!("CARGO_BIN_EXE_oxideplc"),
                        "build",
                        input.to_str().unwrap(),
                        "--target",
                        "s7-1500",
                        "--output",
                        output.to_str().unwrap(),
                    ]),
                    Duration::from_secs(10),
                );
                assert_eq!(result.status.code(), Some(1), "{:?}", result);
                assert!(
                    String::from_utf8_lossy(&result.stderr).contains("cannot write"),
                    "{:?}",
                    result
                );
                assert!(!output.exists(), "failed write left partial output");
            }
        }
    }
    _ => {}
}

#[test]
fn annotated_check_and_build_emit_complete_instance_storage() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/state/motor.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let output = directory.0.join(format!("state-{target}.scl"));
        let checked = cli(&["check", input.to_str().unwrap(), "--target", target]);
        assert!(checked.status.success(), "{:?}", checked);
        let built = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(built.status.success(), "{built:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/motor_fb_db.scl").replace("\r\n", "\n")
        );
    }
}

#[test]
fn definition_only_fb_build_matches_snapshot_on_both_targets() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/state/motor_definition.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let output = directory.0.join(format!("{target}.scl"));
        let built = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(built.status.success(), "{built:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/motor_fb.scl").replace("\r\n", "\n")
        );
    }
}

#[test]
fn invalid_instance_declarations_create_no_output() {
    let directory = Directory::new();
    let source = include_str!("../../../examples/state/motor.rs");
    for (index, invalid) in [
        source.replace("pub const MOTOR_B", "pub const motor_a"),
        source.replace("const MOTOR_A: Motor", "const MOTOR_A: Unknown"),
        source.replace("Motor::new();", "Other::new();"),
        source.replace("last: 7i16,", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let input = directory.input(&invalid);
        let output = directory.0.join(format!("invalid-{index}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            "s7-1500",
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("error[OXIDE-"));
        assert!(!output.exists());
    }
}

#[test]
fn aggregate_udt_build_matches_snapshot_on_both_targets() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/aggregates/records.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let output = directory.0.join(format!("aggregate-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/records_udt.scl").replace("\r\n", "\n")
        );
    }
}

#[test]
fn fixed_array_snapshot_and_invalid_bounds_on_both_targets() {
    let directory = Directory::new();
    for target in ["s7-1200", "s7-1500"] {
        let input = directory.input(include_str!("../../../examples/arrays/fixed.rs"));
        let output = directory.0.join(format!("array-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/arrays.scl").replace("\r\n", "\n")
        );
        let input = directory.input("fn f()->i16 { let a=[1i16;2]; a[2] }");
        let output = directory.0.join("invalid-array.scl");
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0013"));
        assert!(!output.exists());
    }
}

#[test]
fn enum_machine_snapshot_and_invalid_transition_fail_before_output() {
    let directory = Directory::new();
    let source = include_str!("../../../examples/enums/controller.rs");
    for target in ["s7-1200", "s7-1500"] {
        let input = directory.input(source);
        let output = directory.0.join(format!("enums-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/enums.scl").replace("\r\n", "\n")
        );
        let input = directory.input(&source.replace("Phase::Fault =>", "_ =>"));
        let output = directory.0.join("invalid-enum.scl");
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0014"));
        assert!(!output.exists());
    }
}

#[test]
fn generic_specialization_snapshot_and_invalid_length_fail_before_output() {
    let directory = Directory::new();
    let source = include_str!("../../../examples/generics/samples.rs");
    for target in ["s7-1200", "s7-1500"] {
        let input = directory.input(source);
        let output = directory.0.join(format!("generics-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/generics.scl").replace("\r\n", "\n")
        );
        let input = directory.input(&source.replace("Samples::<32>", "Samples::<33>"));
        let output = directory.0.join("invalid-generic.scl");
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0010"));
        assert!(!output.exists());
    }
}

#[test]
fn retention_requests_fail_check_and_build_without_output_for_both_targets() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/lifecycle/retained.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let result = cli(&["check", input.to_str().unwrap(), "--target", target]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0016"));
        let output = directory.0.join(format!("retention-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0016"));
        assert!(!output.exists());
    }
}

#[test]
fn cyclic_task_requests_fail_target_check_and_build_without_output() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/cyclic/controller.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let result = cli(&["check", input.to_str().unwrap(), "--target", target]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0017"));
        let output = directory.0.join(format!("cyclic-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0017"));
        assert!(!output.exists());
    }
}

#[test]
fn logical_timer_requests_fail_target_check_build_without_output() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/timers/basic.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let result = cli(&["check", input.to_str().unwrap(), "--target", target]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0018"));
        let output = directory.0.join(format!("timers-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0018"));
        assert!(!output.exists());
    }
}

#[test]
fn logical_counter_requests_fail_target_check_build_without_output() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/counters/basic.rs"));
    for target in ["s7-1200", "s7-1500"] {
        let result = cli(&["check", input.to_str().unwrap(), "--target", target]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0019"));
        let output = directory.0.join(format!("counters-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0019"));
        assert!(!output.exists());
    }
}

#[test]
fn static_repeats_emit_full_snapshot_and_reject_bounds_before_output() {
    let directory = Directory::new();
    let source = include_str!("../../../examples/loops/repeats.rs");
    for target in ["s7-1200", "s7-1500"] {
        let input = directory.input(source);
        let output = directory.0.join(format!("loops-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            include_str!("../../../docs/snapshots/loops.scl").replace("\r\n", "\n")
        );
        let input = directory.input(&source.replace("0..4", "0..33"));
        let output = directory.0.join(format!("bad-loop-{target}.scl"));
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "--output",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("OXIDE-E0020"));
        assert!(!output.exists());
    }
}

#[test]
fn untrusted_diagnostic_context_and_paths_cannot_emit_terminal_controls() {
    let directory = Directory::new();
    let input = directory.input("fn f()->bool{7i16} // \x1b[2J\u{202e}\n");
    let result = cli(&["check", input.to_str().unwrap(), "--target", "s7-1500"]);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!stderr.contains('\x1b'));
    assert!(!stderr.contains('\u{202e}'));
    assert!(stderr.contains("\\u{1b}"));
    assert!(stderr.contains("\\u{202e}"));
    #[cfg(unix)]
    {
        let odd = directory.0.join("odd\x1b[2J\n.rs");
        fs::write(&odd, "fn f()->bool{true}").unwrap();
        let result = cli(&["check", odd.to_str().unwrap(), "--target", "s7-1500"]);
        assert!(result.status.success());
        assert!(!result.stdout.contains(&27));
        assert!(String::from_utf8_lossy(&result.stdout).contains("\\n.rs"));
    }
}

#[test]
fn generic_st_cli_uses_explicit_target_extension_and_exclusive_output() {
    let directory = Directory::new();
    let input = directory.input(include_str!("../../../examples/iec/order.rs"));
    let output = directory.0.join("result.st");
    let args = [
        "build",
        input.to_str().unwrap(),
        "--target",
        "iec-st",
        "-o",
        output.to_str().unwrap(),
    ];
    assert!(
        cli(&["check", input.to_str().unwrap(), "--target", "iec-st"])
            .status
            .success()
    );
    assert!(!output.exists());
    assert!(cli(&args).status.success());
    let text = fs::read_to_string(&output).unwrap();
    assert_eq!(
        text,
        include_str!("../../../docs/snapshots/iec-order.st").replace("\r\n", "\n")
    );
    assert!(!cli(&args).status.success());
    assert_eq!(fs::read_to_string(&output).unwrap(), text);
    for (target, name) in [("iec-st", "wrong.scl"), ("s7-1500", "wrong.st")] {
        let wrong = directory.0.join(name);
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "-o",
            wrong.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(!wrong.exists());
        assert!(String::from_utf8_lossy(&result.stderr).contains("extension"));
    }
}

#[test]
fn generic_st_rejections_never_create_output_or_fall_back_to_scl() {
    let directory = Directory::new();
    for (source, code) in [
        (
            include_str!("../../../examples/arrays/fixed.rs"),
            "OXIDE-E0021",
        ),
        (
            include_str!("../../../examples/state/motor_definition.rs"),
            "OXIDE-E0021",
        ),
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
        let input = directory.input(source);
        let output = directory.0.join("invalid.st");
        let result = cli(&[
            "build",
            input.to_str().unwrap(),
            "--target",
            "iec-st",
            "-o",
            output.to_str().unwrap(),
        ]);
        assert!(!result.status.success());
        assert!(!output.exists());
        assert!(String::from_utf8_lossy(&result.stderr).contains(code));
    }
    let input = directory.input("fn valid()->bool{true}");
    assert_eq!(
        cli(&["check", input.to_str().unwrap(), "--target", "iec-st-v2"])
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn structured_reports_and_maps_are_json_without_implicit_source_disclosure() {
    let directory = Directory::new();
    let input = directory.input("fn invalid()->bool{7i16} // PRIVATE_EXCERPT\n");
    let result = cli(&[
        "check",
        input.to_str().unwrap(),
        "--target",
        "iec-st",
        "--message-format",
        "json",
    ]);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let j: serde_json::Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(j["schema_version"], 1);
    assert_eq!(j["code"], "OXIDE-E0003");
    assert_eq!(j["source"]["path"], input.to_string_lossy().as_ref());
    assert!(!String::from_utf8_lossy(&result.stderr).contains("PRIVATE_EXCERPT"));
    let input = directory.input("fn valid(flag:bool)->bool{!flag}");
    for (target, extension) in [("s7-1500", "scl"), ("iec-st", "st")] {
        let output = directory.0.join(format!("mapped.{extension}"));
        let args = [
            "build",
            input.to_str().unwrap(),
            "--target",
            target,
            "-o",
            output.to_str().unwrap(),
            "--source-map",
            "--message-format",
            "json",
        ];
        let result = cli(&args);
        assert!(result.status.success(), "{result:?}");
        assert!(result.stderr.is_empty());
        let j: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(j["kind"], "source_map");
        assert_eq!(j["target"], target);
        assert_eq!(j["generated_bytes"], fs::read(&output).unwrap().len());
        assert!(!j["mappings"].as_array().unwrap().is_empty());
        let failed = cli(&args);
        assert!(!failed.status.success());
        assert!(failed.stdout.is_empty());
        let j: serde_json::Value = serde_json::from_slice(&failed.stderr).unwrap();
        assert_eq!(j["kind"], "diagnostic");
        assert!(j["code"].is_null());
    }
    let success = cli(&[
        "check",
        input.to_str().unwrap(),
        "--target",
        "iec-st",
        "--message-format",
        "json",
    ]);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&success.stdout).unwrap()["kind"],
        "success"
    );
}

#[test]
fn structured_limits_and_invalid_report_options_fail_before_output() {
    let directory = Directory::new();
    let input = directory.input(&" ".repeat(oxide_compiler::MAX_SOURCE_BYTES + 1));
    let output = directory.0.join("oversized.st");
    let result = cli(&[
        "build",
        input.to_str().unwrap(),
        "--target",
        "iec-st",
        "-o",
        output.to_str().unwrap(),
        "--source-map",
        "--message-format",
        "json",
    ]);
    assert!(!result.status.success());
    assert!(!output.exists());
    assert!(result.stdout.is_empty());
    let j: serde_json::Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(j["code"], "OXIDE-E0001");
    for extra in ["--source-map", "--message-format=xml"] {
        assert_eq!(
            cli(&[
                "check",
                input.to_str().unwrap(),
                "--target",
                "iec-st",
                extra
            ])
            .status
            .code(),
            Some(2)
        );
    }
}

#[test]
fn a_closed_map_consumer_reports_failure_without_panicking_or_removing_completed_source() {
    // Create the pipe after re-exec: other tests' child processes must not inherit
    // a transient read endpoint and make this supposedly closed sink writable.
    const HELPER: &str = "OXIDE_TEST_CLOSED_MAP_HELPER";
    if std::env::var_os(HELPER).is_none() {
        let result = bounded_output(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "a_closed_map_consumer_reports_failure_without_panicking_or_removing_completed_source",
                    "--nocapture",
                ])
                .env(HELPER, "1"),
            Duration::from_secs(10),
        );
        assert!(
            result.status.success(),
            "isolated closed-consumer probe failed: {}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let directory = Directory::new();
    let input = directory.input("fn f()->bool{true}");
    let output = directory.0.join("result.st");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let result = Command::new(env!("CARGO_BIN_EXE_oxideplc"))
        .args([
            "build",
            input.to_str().unwrap(),
            "--target",
            "iec-st",
            "-o",
            output.to_str().unwrap(),
            "--source-map",
            "--message-format=json",
        ])
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(output.exists());
    let j: serde_json::Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(j["kind"], "diagnostic");
    assert!(j["code"].is_null());
}
