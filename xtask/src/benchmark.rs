use crate::support::*;
use clap::Subcommand;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

#[derive(Subcommand)]
pub enum Action {
    Build {
        #[arg(long)]
        toolchain: String,
        #[arg(long)]
        directory: PathBuf,
        #[arg(long)]
        report: PathBuf,
    },
    Measure {
        #[arg(long)]
        compiler: PathBuf,
        #[arg(long)]
        provenance: PathBuf,
        #[arg(long)]
        report: PathBuf,
    },
    Compare {
        #[arg(required = true, num_args = 2..)]
        reports: Vec<PathBuf>,
        #[arg(long)]
        report: PathBuf,
    },
}
fn protocol() -> Result<Value> {
    read_json(&root().join("docs/benchmark-protocol.json"))
}
pub fn inputs() -> Result<Value> {
    let repo = root();
    let mut paths: Vec<_> = [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "docs/benchmark-protocol.json",
        "xtask/Cargo.toml",
        "xtask/templates/oxideplc.rb",
        "crates/cargo-oxideplc/templates/LICENSE",
        "crates/cargo-oxideplc/templates/NOTICE",
        ".cargo/config.toml",
    ]
    .iter()
    .map(|p| repo.join(p))
    .collect();
    for directory in ["crates", "examples", "xtask/src"] {
        paths.extend(files(&repo.join(directory))?.into_iter().filter(|p| {
            p.extension().is_some_and(|s| s == "rs")
                || p.file_name().is_some_and(|s| s == "Cargo.toml")
        }));
    }
    paths.sort();
    let mut values = serde_json::Map::new();
    for path in paths {
        let bytes = fs::read(&path)?;
        let normalized = String::from_utf8(bytes)?.replace("\r\n", "\n");
        values.insert(
            path.strip_prefix(&repo)?
                .to_string_lossy()
                .replace('\\', "/"),
            sha(normalized).into(),
        );
    }
    Ok(values.into())
}
fn fingerprint(value: &Value) -> Result<String> {
    Ok(sha(serde_json::to_vec(value)?))
}

pub fn corpus() -> Result<Vec<(String, String, String)>> {
    let mut cases = Vec::new();
    for name in [
        "valid/motor_control",
        "iec/arithmetic",
        "iec/control",
        "iec/order",
        "state/motor",
        "aggregates/records",
        "arrays/fixed",
        "enums/controller",
        "generics/samples",
        "loops/repeats",
    ] {
        let text =
            fs::read_to_string(root().join(format!("examples/{name}.rs")))?.replace("\r\n", "\n");
        let aggregate = [
            "state",
            "aggregates",
            "arrays",
            "enums",
            "generics",
            "loops",
        ]
        .contains(&name.split('/').next().unwrap());
        cases.push((
            name.replace('/', "-"),
            text,
            if aggregate { "aggregate" } else { "ok" }.to_owned(),
        ));
    }
    let small = "fn f()->bool{true}";
    for (name, text, expected) in [
        ("crlf-twin", cases[0].1.replace('\n', "\r\n"), "ok"),
        (
            "bytes-exact",
            format!("{small}{}", " ".repeat(256 * 1024 - small.len())),
            "ok",
        ),
        (
            "bytes-over",
            format!("{small}{}", " ".repeat(256 * 1024 + 1 - small.len())),
            "OXIDE-E0001",
        ),
        (
            "literal-exact",
            format!("fn f()->i16{{{}i16}}", "0".repeat(253)),
            "ok",
        ),
        (
            "literal-over",
            format!("fn f()->i16{{{}i16}}", "0".repeat(254)),
            "OXIDE-E0010",
        ),
        (
            "depth-exact",
            format!("fn f()->bool{{{}true}}", "!".repeat(63)),
            "ok",
        ),
        (
            "depth-over",
            format!("fn f()->bool{{{}true}}", "!".repeat(64)),
            "OXIDE-E0010",
        ),
        (
            "calls-exact",
            format!(
                "fn leaf()->bool{{true}}fn f()->bool{{let mut b=false;for _ in 0..32{{{}}}b}}",
                "b=leaf();".repeat(4)
            ),
            "ok",
        ),
        (
            "calls-over",
            format!(
                "fn leaf()->bool{{true}}fn f()->bool{{let mut b=false;for _ in 0..32{{{}}}b}}",
                "b=leaf();".repeat(5)
            ),
            "OXIDE-E0010",
        ),
        (
            "repeat-over",
            "fn f()->bool{for _ in 0..33{}true}".into(),
            "OXIDE-E0020",
        ),
        ("overflow", "fn f()->i16{32767+1}".into(), "OXIDE-E0007"),
        ("recursion", "fn f()->bool{f()}".into(), "OXIDE-E0008"),
        (
            "retention",
            fs::read_to_string(root().join("examples/lifecycle/retained.rs"))?
                .replace("\r\n", "\n"),
            "OXIDE-E0016",
        ),
    ] {
        cases.push((name.into(), text, expected.into()));
    }
    Ok(cases)
}
pub fn expected_code<'a>(outcome: &'a str, target: &str) -> Option<&'a str> {
    match outcome {
        "aggregate" if target == "iec-st" => Some("OXIDE-E0021"),
        "ok" | "aggregate" => None,
        other => Some(other),
    }
}
pub fn summary(samples: &[f64]) -> Value {
    let mut ordered = samples.to_vec();
    ordered.sort_by(f64::total_cmp);
    let n = ordered.len();
    let median = if n.is_multiple_of(2) {
        (ordered[n / 2 - 1] + ordered[n / 2]) / 2.0
    } else {
        ordered[n / 2]
    };
    json!({"median": median, "p95": ordered[(95*n).div_ceil(100)-1], "maximum": ordered[n-1]})
}
fn build(toolchain: &str, directory: &Path) -> Result<Value> {
    let before = inputs()?;
    fs::create_dir(directory)?; // Never reuse, remove or clean an existing tree.
    let rust = command(
        Command::new("rustup").args(["run", toolchain, "rustc", "-Vv"]),
        30,
    )?;
    let cargo = command(
        Command::new("rustup").args(["run", toolchain, "cargo", "-V"]),
        30,
    )?;
    let mut hashes = Vec::new();
    let mut durations = Vec::new();
    for name in ["first", "second"] {
        let start = Instant::now();
        let output = capture(
            Command::new("rustup")
                .args([
                    "run",
                    toolchain,
                    "cargo",
                    "build",
                    "-p",
                    "oxideplc-cli",
                    "--release",
                    "--locked",
                    "--offline",
                    "--target-dir",
                ])
                .arg(directory.join(name))
                .current_dir(root())
                .env("CARGO_INCREMENTAL", "0")
                .env("CARGO_NET_OFFLINE", "true"),
            Duration::from_secs(600),
            4 * 1024 * 1024,
            false,
        )?;
        fs::write(
            directory.join(format!("{name}.log")),
            [output.stdout, output.stderr].concat(),
        )?;
        require(
            output.status.success(),
            format!("Clean build failed; see {name}.log"),
        )?;
        durations.push(start.elapsed().as_secs_f64());
        hashes.push(sha(fs::read(
            directory
                .join(name)
                .join("release")
                .join(format!("oxideplc{}", std::env::consts::EXE_SUFFIX)),
        )?));
    }
    require(
        inputs()? == before,
        "Candidate inputs changed during clean builds",
    )?;
    Ok(
        json!({"kind":"builds", "input_files":before, "input_fingerprint":fingerprint(&before)?, "rustc":rust, "cargo":cargo,
        "host":host(), "architecture":std::env::consts::ARCH, "commands":"rustup run TOOLCHAIN cargo build -p oxideplc-cli --release --locked --offline --target-dir FRESH",
        "controls":{"CARGO_INCREMENTAL":"0", "CARGO_NET_OFFLINE":"true"}, "hermetic":false, "executable_sha256":hashes,
        "identical":hashes[0]==hashes[1], "build_seconds":durations, "result":if hashes[0]==hashes[1] {"IDENTICAL"} else {"DIFFERENT"}}),
    )
}
fn strings(value: &Value) -> Result<Vec<&str>> {
    value
        .as_array()
        .ok_or("Expected array")?
        .iter()
        .map(|v| v.as_str().ok_or_else(|| "Expected string".into()))
        .collect()
}
fn number(value: &Value) -> Result<u64> {
    value
        .as_u64()
        .ok_or_else(|| "Expected unsigned integer".into())
}
fn measure(compiler: &Path, provenance: &Path) -> Result<Value> {
    let protocol = protocol()?;
    let before = inputs()?;
    let binary_hash = sha(fs::read(compiler)?);
    require(
        command(Command::new(compiler).arg("--version"), 10)?
            == format!("oxideplc {}", env!("CARGO_PKG_VERSION")),
        "Unexpected compiler version",
    )?;
    let provenance = read_json(provenance)?;
    require(
        provenance["schema_version"] == 2
            && provenance["kind"] == "builds"
            && provenance["input_files"] == before
            && provenance["input_fingerprint"] == fingerprint(&before)?
            && strings(&provenance["executable_sha256"])?.contains(&binary_hash.as_str()),
        "Build provenance does not match candidate/compiler",
    )?;
    let warmups = number(&protocol["warmups"])?;
    let samples_count = number(&protocol["samples"])?;
    require(samples_count > 0, "Protocol must include samples")?;
    let temporary = tempfile::Builder::new()
        .prefix("oxide-benchmark-")
        .tempdir()?;
    let mut series = Vec::new();
    for (name, text, expected) in corpus()? {
        let case = temporary.path().join(&name);
        fs::create_dir(&case)?;
        fs::write(case.join("input.rs"), &text)?;
        for target in strings(&protocol["targets"])? {
            let code = expected_code(&expected, target);
            for action in strings(&protocol["actions"])? {
                let output = case.join(if target == "iec-st" {
                    "output.st"
                } else {
                    "output.scl"
                });
                let mut samples = Vec::new();
                let mut peaks = Vec::new();
                let mut signature = None;
                for run in 0..warmups + samples_count {
                    let mut cmd = Command::new(compiler);
                    cmd.args([
                        action,
                        "input.rs",
                        "--target",
                        target,
                        "--message-format",
                        "json",
                    ])
                    .current_dir(&case);
                    if action == "build" {
                        cmd.arg("-o")
                            .arg(output.file_name().unwrap())
                            .arg("--source-map");
                    }
                    let capture = capture(
                        &mut cmd,
                        Duration::from_secs(number(&protocol["process_timeout_seconds"])?),
                        number(&protocol["capture_limit_bytes"])?,
                        true,
                    )?;
                    let bytes = if code.is_some() {
                        &capture.stderr
                    } else {
                        &capture.stdout
                    };
                    let report: Value = serde_json::from_slice(bytes)?;
                    require(
                        capture.status.code() == Some(i32::from(code.is_some()))
                            && report["schema_version"] == 1
                            && if let Some(code) = code {
                                report["code"] == code && capture.stdout.is_empty()
                            } else {
                                report["kind"]
                                    == if action == "build" {
                                        "source_map"
                                    } else {
                                        "success"
                                    }
                                    && capture.stderr.is_empty()
                            },
                        format!("Unexpected outcome: {name}/{target}/{action}: {report}"),
                    )?;
                    require(
                        output.exists() == (action == "build" && code.is_none()),
                        "Unexpected output creation",
                    )?;
                    let generated = if output.exists() {
                        Some(sha(fs::read(&output)?))
                    } else {
                        None
                    };
                    let current = json!({"exit_code":capture.status.code(), "report_sha256":sha(bytes), "generated_sha256":generated});
                    require(
                        signature.as_ref().is_none_or(|s| *s == current),
                        "Nondeterministic result within repeated series",
                    )?;
                    signature = Some(current);
                    if output.exists() {
                        fs::remove_file(&output)?;
                    }
                    if run >= warmups {
                        samples.push(capture.elapsed_ms);
                        peaks.push(capture.peak);
                    }
                }
                let stats = summary(&samples);
                let peak = if peaks.iter().all(Option::is_some) {
                    peaks.iter().copied().flatten().max()
                } else {
                    None
                };
                let budget = &protocol["regression_budgets"];
                let passed = stats["p95"].as_f64().unwrap()
                    <= budget["p95_wall_ms"].as_f64().ok_or("Missing p95 budget")?
                    && stats["maximum"].as_f64().unwrap()
                        <= budget["max_wall_ms"]
                            .as_f64()
                            .ok_or("Missing wall budget")?
                    && peak.is_none_or(|p| p <= budget["max_peak_rss_bytes"].as_u64().unwrap_or(0));
                series.push(json!({"case":name, "target":target, "action":action, "source_bytes":text.len(), "source_sha256":sha(&text),
                    "wall_ms":stats, "peak_rss_bytes":peak, "samples_wall_ms":samples, "samples_peak_rss_bytes":peaks, "signature":signature,
                    "budget_result":if passed {"PASS"} else {"FAIL"}}));
            }
        }
        println!("{name} measured");
    }
    require(
        inputs()? == before && sha(fs::read(compiler)?) == binary_hash,
        "Candidate/compiler changed during measurement",
    )?;
    let os_release = if cfg!(unix) {
        command(Command::new("uname").arg("-r"), 10)?
    } else {
        command(Command::new("cmd").args(["/C", "ver"]), 10)?
    };
    Ok(
        json!({"kind":"measurements", "protocol_sha256":sha(fs::read(root().join("docs/benchmark-protocol.json"))?), "input_files":before,
        "input_fingerprint":fingerprint(&before)?, "compiler_sha256":binary_hash, "rustc":provenance["rustc"], "host":host(), "architecture":std::env::consts::ARCH,
        "os_release":os_release, "cpu_count":std::thread::available_parallelism().ok().map(|n| n.get()), "harness":"cargo xtask (Rust)",
        "warmups":warmups, "samples":samples_count, "memory_available":series.iter().all(|s| !s["peak_rss_bytes"].is_null()),
        "result":if series.iter().all(|s| s["budget_result"] == "PASS") {"PASS"} else {"FAIL"}, "series":series}),
    )
}
fn signatures(value: &Value) -> Result<BTreeMap<(String, String, String), Value>> {
    let mut result = BTreeMap::new();
    for s in value["series"].as_array().ok_or("Missing series")? {
        let key = (
            s["case"].as_str().ok_or("Missing case")?.into(),
            s["target"].as_str().ok_or("Missing target")?.into(),
            s["action"].as_str().ok_or("Missing action")?.into(),
        );
        require(
            result
                .insert(key, json!([s["source_sha256"], s["signature"]]))
                .is_none(),
            "Duplicate series",
        )?;
    }
    Ok(result)
}
fn compare(values: &[Value]) -> Result<Value> {
    require(
        values.len() >= 2,
        "Compare requires at least two measurement reports",
    )?;
    let input = inputs()?;
    let protocol_hash = sha(fs::read(root().join("docs/benchmark-protocol.json"))?);
    let mut expected = BTreeSet::new();
    for (name, _, _) in corpus()? {
        for target in ["s7-1200", "s7-1500", "iec-st"] {
            for action in ["check", "build"] {
                expected.insert((name.clone(), target.into(), action.into()));
            }
        }
    }
    for value in values {
        require(
            value["schema_version"] == 2
                && value["kind"] == "measurements"
                && value["input_files"] == input
                && value["input_fingerprint"] == fingerprint(&input)?
                && value["protocol_sha256"] == protocol_hash
                && signatures(value)?.keys().cloned().collect::<BTreeSet<_>>() == expected,
            "Incompatible candidate/protocol or incomplete series",
        )?;
        require(
            matches!(value["result"].as_str(), Some("PASS" | "FAIL"))
                && value["memory_available"].is_boolean(),
            "Invalid report result",
        )?;
    }
    let baseline = signatures(&values[0])?;
    let same = values
        .iter()
        .map(signatures)
        .collect::<Result<Vec<_>>>()?
        .iter()
        .all(|s| *s == baseline);
    let protocol = protocol()?;
    let missing: BTreeSet<_> = strings(&protocol["required_platforms"])?
        .into_iter()
        .filter(|host| !values.iter().any(|v| v["host"] == *host))
        .collect();
    Ok(
        json!({"kind":"comparison", "outputs_identical":same, "missing_platforms":missing,
        "hosts":values.iter().map(|v| json!({"host":v["host"], "architecture":v["architecture"], "rustc":v["rustc"], "result":v["result"]})).collect::<Vec<_>>(),
        "result":if !same || values.iter().any(|v| v["result"] == "FAIL") {"FAIL"} else if !missing.is_empty() || values.iter().any(|v| v["memory_available"] != true) {"BLOCKED"} else {"PASS"},
        "scope":"Generated sources/reports, not cross-OS binary identity or equal timing. Memory uses each OS kernel accounting, not compiler-only heap."}),
    )
}

pub fn run(action: Action) -> Result<()> {
    let (mut value, report) = match action {
        Action::Build {
            toolchain,
            directory,
            report,
        } => {
            let directory = if directory.is_absolute() {
                directory
            } else {
                std::env::current_dir()?.join(directory)
            };
            (build(&toolchain, &directory)?, report)
        }
        Action::Measure {
            compiler,
            provenance,
            report,
        } => (measure(&compiler.canonicalize()?, &provenance)?, report),
        Action::Compare { reports, report } => (
            compare(
                &reports
                    .iter()
                    .map(|p| read_json(p))
                    .collect::<Result<Vec<_>>>()?,
            )?,
            report,
        ),
    };
    value["schema_version"] = json!(2);
    value["suite"] = json!("compiler-benchmark");
    write_json(&report, &value)?;
    require(
        !matches!(value["result"].as_str(), Some("FAIL" | "BLOCKED")),
        format!("{}; see {}", value["result"], report.display()),
    )
}

#[cfg(test)]
mod tests;
