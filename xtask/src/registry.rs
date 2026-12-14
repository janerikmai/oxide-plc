//! Explicit checks of installed tools and a trusted registry-only application.
use crate::support::{Result, command as capture, require, root, write_json};
use serde_json::json;
use std::{fs, path::Path, process::Command};

pub fn run(tools: &Path, report: &Path, staged: bool) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let bin = tools.canonicalize()?.join("bin");
    let exe = |name: &str| bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let compiler = exe("oxideplc");
    let adapter = exe("cargo-oxideplc");
    for (path, name) in [(&compiler, "oxideplc"), (&adapter, "cargo-oxideplc")] {
        let identity = capture(Command::new(path).arg("--version"), 30)?;
        require(
            identity.trim() == format!("{name} {version}"),
            "installed tool version mismatch",
        )?;
    }
    let temporary = tempfile::tempdir()?;
    // Canonicalize before Cargo metadata comparison, including Windows verbatim paths.
    let project = temporary.path().canonicalize()?;
    fs::create_dir(project.join("src"))?;
    for file in ["Cargo.toml", "src/lib.rs", "src/logic.rs"] {
        fs::copy(
            root().join("examples/registry-starter").join(file),
            project.join(file),
        )?;
    }
    let cargo = |args: &[&str]| {
        let mut command = Command::new("cargo");
        command.current_dir(&project).args(args);
        command
    };
    capture(&mut cargo(&["test"]), 600)?;
    capture(
        &mut cargo(&[
            "clippy",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ]),
        600,
    )?;
    capture(&mut cargo(&["fmt", "--", "--check"]), 60)?;
    let metadata: serde_json::Value = serde_json::from_str(&capture(
        &mut cargo(&["metadata", "--locked", "--format-version", "1"]),
        120,
    )?)?;
    for name in ["oxideplc", "oxideplc-macros"] {
        let package = metadata["packages"]
            .as_array()
            .ok_or("missing packages")?
            .iter()
            .find(|p| p["name"] == name)
            .ok_or("missing native package")?;
        require(
            package["version"] == version,
            "native package version mismatch",
        )?;
        require(
            package["source"].as_str()
                == Some("registry+https://github.com/rust-lang/crates.io-index"),
            "native dependency must resolve from crates.io",
        )?;
    }
    let mut outputs = Vec::new();
    for target in ["s7-1200", "s7-1500"] {
        let output_dir = format!("build/{target}");
        capture(
            Command::new(&adapter)
                .current_dir(&project)
                .args(["check", "--target", target]),
            120,
        )?;
        capture(
            Command::new(&adapter).current_dir(&project).args([
                "build",
                "--target",
                target,
                "--output-dir",
                &output_dir,
                "--source-map",
            ]),
            120,
        )?;
        let output = project.join(&output_dir).join("oxide-registry-starter.scl");
        let direct = project.join(format!("{target}.scl"));
        capture(
            Command::new(&compiler)
                .current_dir(&project)
                .args(["build", "src/logic.rs", "--target", target, "--output"])
                .arg(&direct),
            120,
        )?;
        require(
            fs::read(&output)? == fs::read(&direct)?,
            "adapter/direct SCL mismatch",
        )?;
        outputs.push(json!({"target": target, "sha256": crate::support::sha(fs::read(output)?)}));
    }
    require(
        !crate::support::capture(
            Command::new(&adapter)
                .current_dir(&project)
                .args(["check", "--target", "iec-st"]),
            std::time::Duration::from_secs(120),
            4 * 1024 * 1024,
            false,
        )?
        .status
        .success(),
        "stateful example must reject scalar ST",
    )?;
    write_json(
        report,
        &json!({
            "version": version,
            "source": if staged { "checksummed local staging registry" } else { "crates.io" },
            "native_tests": "passed", "adapter_direct_parity": outputs,
            "stateful_st_rejected": true,
            "scope": "software source/native tests; no TIA, PLCSIM or hardware validation"
        }),
    )
}
