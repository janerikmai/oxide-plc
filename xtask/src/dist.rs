//! Native release packaging and independent tests of the exact archived executables.
//! Uses the host's tar; never builds or executes input PLC source.
use crate::support::{Result, capture, command, read_json, require, root, sha, write_json};
use clap::Subcommand;
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const SAMPLE: &str = "pub fn gate(a: bool, b: bool) -> bool { a && b }\n";
const TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
];

#[derive(Subcommand)]
pub enum Action {
    /// Archive already-built native binaries and provenance; refuses overwrites.
    Pack {
        #[arg(long)]
        target: String,
        #[arg(long)]
        bin_dir: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        commit: String,
    },
    /// Check digest and contents, extract outside the checkout and exercise both tools.
    Smoke {
        #[arg(long)]
        target: String,
        #[arg(long)]
        archive: PathBuf,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        report: PathBuf,
    },
}

pub fn run(action: Action) -> Result<()> {
    match action {
        Action::Pack {
            target,
            bin_dir,
            out_dir,
            commit,
        } => pack(&target, &bin_dir, &out_dir, &commit),
        Action::Smoke {
            target,
            archive,
            commit,
            report,
        } => smoke(&target, &archive, &commit, &report),
    }
}
fn native(target: &str) -> Result<String> {
    require(TARGETS.contains(&target), "Unsupported download target")?;
    let rustc = command(Command::new("rustc").arg("-vV"), 30)?;
    require(
        rustc.lines().any(|line| line == format!("host: {target}")),
        "Download target must match native rustc host",
    )?;
    Ok(rustc)
}
fn base(target: &str) -> String {
    format!("oxideplc-{VERSION}-{target}")
}
fn exe(name: &str, target: &str) -> String {
    format!(
        "{name}{}",
        if target.contains("windows") {
            ".exe"
        } else {
            ""
        }
    )
}
fn payload(target: &str) -> Vec<String> {
    let mut names: Vec<_> = [
        "LICENSE",
        "NOTICE",
        "THIRD_PARTY_NOTICES.md",
        "README.txt",
        "sample.rs",
        "BUILD.json",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    names.extend([exe("oxideplc", target), exe("cargo-oxideplc", target)]);
    names
}
fn tar() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
            .join("System32/tar.exe")
    } else {
        PathBuf::from("/usr/bin/tar")
    }
}
fn version(binary: &Path, name: &str) -> Result<()> {
    require(
        command(Command::new(binary).arg("--version"), 30)? == format!("{name} {VERSION}"),
        "Executable version mismatch",
    )
}
fn pack(target: &str, binaries: &Path, output: &Path, commit: &str) -> Result<()> {
    let rustc = native(target)?;
    let repo = root();
    let git = |args: &[&str]| command(Command::new("git").current_dir(&repo).args(args), 30);
    require(
        git(&["rev-parse", "HEAD"])? == commit,
        "Checkout commit mismatch",
    )?;
    require(
        git(&["status", "--porcelain", "--untracked-files=no"])?.is_empty(),
        "Tracked checkout must be clean",
    )?;
    fs::create_dir_all(output)?;
    let output = output.canonicalize()?;
    let name = base(target);
    let archive_name = format!(
        "{name}.{}",
        if target.contains("windows") {
            "zip"
        } else {
            "tar.gz"
        }
    );
    let archive = output.join(&archive_name);
    require(
        !archive.exists() && !output.join(format!("{archive_name}.sha256")).exists(),
        "Refusing to overwrite release files",
    )?;
    let stage = tempfile::tempdir()?;
    let directory = stage.path().join(&name);
    fs::create_dir(&directory)?;
    for binary in ["oxideplc", "cargo-oxideplc"] {
        let file = exe(binary, target);
        version(&binaries.join(&file), binary)?;
        fs::copy(binaries.join(&file), directory.join(file))?;
    }
    for file in ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md"] {
        fs::copy(repo.join(file), directory.join(file))?;
    }
    fs::write(directory.join("sample.rs"), SAMPLE)?;
    fs::write(
        directory.join("README.txt"),
        format!(
            "OxidePLC {VERSION} experimental tools ({target})\n\n\
         Verify the archive against SHA256SUMS before extracting. Put both executables\n\
         in a directory on PATH. The direct oxideplc tool needs no Rust installation.\n\
         cargo-oxideplc new needs no Cargo; check/build require Rust/Cargo 1.95+.\n\
         Native support/macros remain source-only in this release.\n\n\
         oxideplc check sample.rs --target s7-1500\n\
         oxideplc build sample.rs --target s7-1500 --output sample.scl\n\n\
         Source generation only: TIA/PLCSIM and hardware are not validated.\n\
         Linux x64: Ubuntu 22.04/glibc 2.35 or newer. macOS ARM64: macOS 15+.\n\
         Windows x64: tested on Windows Server 2025, no Windows ARM64 claim.\n\
         macOS executables are not Developer ID signed or notarized. Downloads may\n\
         require approval in System Settings > Privacy & Security after review.\n\n\
         License: Apache-2.0; see LICENSE, NOTICE and THIRD_PARTY_NOTICES.md.\n\
         https://github.com/oxide-plc/oxide-plc\n"
        ),
    )?;
    let mut hashes = serde_json::Map::new();
    for file in payload(target).into_iter().filter(|n| n != "BUILD.json") {
        hashes.insert(file.clone(), sha(fs::read(directory.join(file))?).into());
    }
    write_json(
        &directory.join("BUILD.json"),
        &json!({
            "schema_version":1, "version":VERSION, "target":target, "commit":commit,
            "tree":git(&["rev-parse", "HEAD^{tree}"])?, "rustc":rustc,
        "cargo_lock_sha256":sha(fs::read(repo.join("Cargo.lock"))?),
            "cargo":command(Command::new("cargo").arg("--version"),30)?,
            "runner_os":std::env::var("RUNNER_OS").unwrap_or_default(),
            "runner_image":std::env::var("ImageVersion").unwrap_or_default(),
            "target_rustflags":std::env::var(format!("CARGO_TARGET_{}_RUSTFLAGS", target.replace('-', "_").to_uppercase())).unwrap_or_default(),
            "macos_deployment_target":std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_default(),
            "files":hashes
        }),
    )?;
    command(
        Command::new(tar())
            .env("COPYFILE_DISABLE", "1")
            .args(["-a", "-c", "-f"])
            .arg(&archive)
            .arg("-C")
            .arg(stage.path())
            .arg(&name),
        120,
    )?;
    fs::write(
        output.join(format!("{archive_name}.sha256")),
        format!("{}  {archive_name}\n", sha(fs::read(&archive)?)),
    )?;
    println!("Packaged {}", archive.display());
    Ok(())
}
fn check_entries(list: &str, target: &str) -> Result<()> {
    let root = base(target);
    let allowed: BTreeSet<_> = payload(target)
        .into_iter()
        .map(|n| format!("{root}/{n}"))
        .collect();
    let mut seen = BTreeSet::new();
    for entry in list.lines() {
        if entry == root || entry == format!("{root}/") {
            continue;
        }
        require(
            allowed.contains(entry) && seen.insert(entry.to_owned()),
            format!("Unexpected/duplicate archive entry: {entry}"),
        )?;
    }
    require(seen == allowed, "Archive is missing required files")
}
fn digest(archive: &Path) -> Result<()> {
    let file = archive
        .file_name()
        .ok_or("Missing archive name")?
        .to_str()
        .ok_or("Non-UTF8 archive name")?;
    let expected = fs::read_to_string(archive.with_file_name(format!("{file}.sha256")))?;
    require(
        expected == format!("{}  {file}\n", sha(fs::read(archive)?)),
        "Archive SHA-256 mismatch",
    )
}
fn isolated(binary: &Path, cwd: &Path, empty_path: &Path) -> Command {
    let mut cmd = Command::new(binary);
    cmd.current_dir(cwd)
        .env("PATH", empty_path)
        .env_remove("CARGO");
    cmd
}
fn smoke(target: &str, archive: &Path, commit: &str, report: &Path) -> Result<()> {
    let rustc = native(target)?;
    let archive = archive.canonicalize()?;
    digest(&archive)?;
    check_entries(
        &command(Command::new(tar()).arg("-t").arg("-f").arg(&archive), 60)?,
        target,
    )?;
    let temp = tempfile::tempdir()?;
    command(
        Command::new(tar())
            .arg("-x")
            .arg("-f")
            .arg(&archive)
            .arg("-C")
            .arg(temp.path()),
        60,
    )?;
    let directory = temp.path().join(base(target));
    let metadata = read_json(&directory.join("BUILD.json"))?;
    require(
        metadata["schema_version"] == 1
            && metadata["version"] == VERSION
            && metadata["target"] == target
            && metadata["commit"] == commit,
        "Build provenance mismatch",
    )?;
    for file in payload(target).into_iter().filter(|n| n != "BUILD.json") {
        let path = directory.join(&file);
        require(
            fs::symlink_metadata(&path)?.file_type().is_file(),
            "Payload must contain regular files",
        )?;
        require(
            metadata["files"][&file] == sha(fs::read(path)?),
            "Payload digest mismatch",
        )?;
    }
    let cli = directory.join(exe("oxideplc", target));
    let adapter = directory.join(exe("cargo-oxideplc", target));
    let empty = temp.path().join("empty-path");
    fs::create_dir(&empty)?;
    for (binary, name) in [(&cli, "oxideplc"), (&adapter, "cargo-oxideplc")] {
        require(
            command(isolated(binary, temp.path(), &empty).arg("--version"), 30)?
                == format!("{name} {VERSION}"),
            "Extracted version mismatch",
        )?;
    }
    let input = directory.join("sample.rs");
    let mut profiles = Vec::new();
    for (profile, extension) in [("s7-1200", "scl"), ("s7-1500", "scl"), ("iec-st", "st")] {
        command(
            isolated(&cli, temp.path(), &empty)
                .arg("check")
                .arg(&input)
                .args(["--target", profile]),
            30,
        )?;
        let output = temp.path().join(format!("{profile}.{extension}"));
        let map = command(
            isolated(&cli, temp.path(), &empty)
                .arg("build")
                .arg(&input)
                .args(["--target", profile, "--source-map", "-o"])
                .arg(&output),
            30,
        )?;
        let map: serde_json::Value = serde_json::from_str(&map)?;
        require(
            map["schema_version"] == 1 && map["kind"] == "source_map",
            "Source-map contract mismatch",
        )?;
        let bytes = fs::read(&output)?;
        require(!bytes.is_empty(), "Empty generated source")?;
        let failed = capture(
            isolated(&cli, temp.path(), &empty)
                .arg("build")
                .arg(&input)
                .args(["--target", profile, "-o"])
                .arg(&output),
            Duration::from_secs(30),
            4096,
            false,
        )?;
        require(
            !failed.status.success() && fs::read(&output)? == bytes,
            "Output overwrite protection failed",
        )?;
        profiles.push(profile);
    }
    let bad = temp.path().join("rejected.rs");
    fs::write(&bad, "pub fn recurse(x: i32) -> i32 { recurse(x) }\n")?;
    let failed = capture(
        isolated(&cli, temp.path(), &empty)
            .arg("check")
            .arg(&bad)
            .args(["--target", "s7-1500", "--message-format", "json"]),
        Duration::from_secs(30),
        8192,
        false,
    )?;
    require(
        !failed.status.success() && String::from_utf8_lossy(&failed.stderr).contains("OXIDE-E0008"),
        "Recursion rejection failed",
    )?;
    let project = temp.path().join("starter");
    command(
        isolated(&adapter, temp.path(), &empty)
            .arg("new")
            .arg(&project)
            .args(["--target", "s7-1500"]),
        30,
    )?;
    let manifest = project.join("Cargo.toml");
    for action in ["check", "build"] {
        command(
            Command::new(&adapter)
                .current_dir(temp.path())
                .arg(action)
                .arg("--manifest-path")
                .arg(&manifest),
            60,
        )?;
    }
    // The adapter and direct CLI must generate exactly the same bytes from the starter.
    let direct = temp.path().join("starter-direct.scl");
    command(
        isolated(&cli, temp.path(), &empty)
            .arg("build")
            .arg(project.join("src/logic.rs"))
            .args(["--target", "s7-1500", "-o"])
            .arg(&direct),
        30,
    )?;
    require(
        fs::read(direct)? == fs::read(project.join("build/plc/starter.scl"))?,
        "Adapter output differs from direct CLI",
    )?;
    write_json(
        report,
        &json!({"schema_version":1,"version":VERSION,"target":target,"commit":commit,
        "archive_sha256":sha(fs::read(&archive)?),"smoke_rustc":rustc,"profiles":profiles,
        "direct_cli_without_rust_on_path":true,"adapter_new_without_cargo_on_path":true,
        "adapter_check_build_with_cargo":true,"source_map":true,"overwrite_rejected":true,
        "recursion_rejected":true,"adapter_matches_direct_cli":true,
        "tia_plcsim_hardware_validated":false}),
    )?;
    println!("Extracted archive smoke passed: {target}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_allowlist_rejects_traversal_duplicates_missing_and_extra_files() {
        let target = TARGETS[0];
        let valid = payload(target)
            .iter()
            .map(|n| format!("{}/{n}", base(target)))
            .collect::<Vec<_>>()
            .join("\n");
        check_entries(&valid, target).unwrap();
        for bad in [
            format!("{valid}\n../escape"),
            format!("{valid}\n/etc/passwd"),
            format!("{valid}\n{}/LICENSE", base(target)),
            valid.replace("NOTICE", "OTHER"),
            String::new(),
        ] {
            assert!(check_entries(&bad, target).is_err());
        }
    }
    #[test]
    fn changed_archive_or_checksum_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("download.zip");
        fs::write(&file, b"original").unwrap();
        fs::write(
            temp.path().join("download.zip.sha256"),
            format!("{}  download.zip\n", sha(b"original")),
        )
        .unwrap();
        digest(&file).unwrap();
        fs::write(&file, b"tampered").unwrap();
        assert!(digest(&file).is_err());
    }
}
