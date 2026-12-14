use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "cargo-oxide-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn package(&self, name: &str, extra: &str) {
        self.file("Cargo.toml", &format!("[package]\nname={name:?}\nversion=\"0.0.0\"\nedition=\"2024\"\npublish=false\n{extra}"));
        self.file("src/main.rs", SOURCE);
    }
    fn run(&self, args: &[&str]) -> Output {
        run_at(&self.0, args)
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
const SOURCE: &str = "pub fn f(value: i16) -> i16 { value / 2 }";
fn run_at(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-oxideplc"))
        .current_dir(path)
        .args(args)
        .output()
        .unwrap()
}
fn success(output: Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn failure(output: Output, expected: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
#[test]
fn cargo_invocation_and_shared_oxideplc_pipeline_produce_identical_output() {
    let p = Project::new();
    p.package(
        "plant",
        "[package.metadata.oxideplc]\ntarget=\"s7-1500\"\nstrict=true\n",
    );
    let binary = Path::new(env!("CARGO_BIN_EXE_cargo-oxideplc"))
        .parent()
        .unwrap();
    let mut paths = vec![binary.to_path_buf()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    success(
        Command::new(env!("CARGO"))
            .current_dir(&p.0)
            .env("PATH", std::env::join_paths(paths).unwrap())
            .args(["oxideplc", "check"])
            .output()
            .unwrap(),
    );
    assert!(!p.0.join("build").exists());
    success(p.run(&["oxideplc", "build"]));
    let output = fs::read_to_string(p.0.join("build/plc/plant.scl")).unwrap();
    oxideplc_cli::run_file(
        &p.0.join("src/main.rs"),
        oxide_compiler::Target::S7_1500,
        Some(&p.0.join("direct.scl")),
    )
    .unwrap();
    assert_eq!(output, fs::read_to_string(p.0.join("direct.scl")).unwrap());
    failure(p.run(&["build"]), "output must not exist");
    assert_eq!(
        output,
        fs::read_to_string(p.0.join("build/plc/plant.scl")).unwrap()
    );
}
#[test]
fn metadata_and_cli_overrides_are_package_relative_and_strict() {
    let p = Project::new();
    p.package("override-test","[package.metadata.oxideplc]\ntarget=\"s7-1200\"\nsource=\"plc/source.rs\"\noutput-dir=\"generated\"\n");
    p.file(
        "plc/source.rs",
        include_str!("../../../examples/state/motor.rs"),
    );
    success(p.run(&["build"]));
    assert!(
        fs::read_to_string(p.0.join("generated/override-test.scl"))
            .unwrap()
            .contains("DATA_BLOCK")
    );
    success(p.run(&[
        "build",
        "--source",
        "src/main.rs",
        "--output-dir",
        "other",
        "--target",
        "s7-1500",
    ]));
    assert_eq!(
        fs::read_to_string(p.0.join("other/override-test.scl")).unwrap(),
        oxide_compiler::compile(SOURCE, oxide_compiler::Target::S7_1500).unwrap()
    );
    // Correct overrides do not hide malformed package metadata.
    p.package("bad", "[package.metadata.oxideplc]\ntarget=12\n");
    failure(p.run(&["check", "--target", "s7-1500"]), "must be a string");
}
#[test]
fn workspace_and_source_ambiguity_require_explicit_selection() {
    let p = Project::new();
    p.file(
        "Cargo.toml",
        "[workspace]\nmembers=[\"a\",\"b\"]\nresolver=\"3\"\n",
    );
    for name in ["a", "b"] {
        p.file(&format!("{name}/Cargo.toml"),&format!("[package]\nname={name:?}\nversion=\"0.0.0\"\nedition=\"2024\"\n[package.metadata.oxideplc]\ntarget=\"s7-1500\"\n"));
        p.file(&format!("{name}/src/lib.rs"), SOURCE);
    }
    failure(p.run(&["check"]), "ambiguous workspace");
    success(p.run(&["check", "--package", "a"]));
    success(p.run(&["check", "--manifest-path", "b/Cargo.toml"]));
    success(run_at(&p.0.join("a/src"), &["check"]));
    failure(
        p.run(&["check", "--package", "missing"]),
        "unknown workspace package",
    );
    p.file("a/src/main.rs", SOURCE);
    failure(p.run(&["check", "--package", "a"]), "ambiguous source");
    success(p.run(&["check", "--package", "a", "--source", "src/lib.rs"]));
}
#[test]
fn invalid_configuration_and_paths_never_produce_output() {
    for config in [
        "target=\"unknown\"",
        "target=\"s7-1500\"\nsource=\"../secret.rs\"",
        "target=\"s7-1500\"\noutput-dir=\"../outside\"",
        "target=\"s7-1500\"\nstrict=false",
        "target=\"s7-1500\"\nunknown=true",
    ] {
        let p = Project::new();
        p.package(
            "invalid",
            &format!("[package.metadata.oxideplc]\n{config}\n"),
        );
        assert!(!p.run(&["build"]).status.success());
        assert!(!p.0.join("build").exists());
    }
    let p = Project::new();
    p.package("invalid", "");
    failure(p.run(&["check"]), "set --target");
    failure(
        p.run(&["build", "--target", "s7-1500", "--source", "../secret.rs"]),
        "package-relative",
    );
    failure(
        p.run(&[
            "build",
            "--target",
            "s7-1500",
            "--output-dir",
            p.0.to_str().unwrap(),
        ]),
        "package-relative",
    );
    p.file("src/main.rs", "fn invalid() -> i16 { 32767 + 1 }");
    failure(p.run(&["build", "--target", "s7-1500"]), "OXIDE-E0007");
    assert!(!p.0.join("build").exists());
}
#[test]
fn metadata_does_not_build_scripts_macros_or_resolve_registry_dependencies() {
    let p = Project::new();
    p.package("untrusted", "[dependencies]\nmissing-oxide-test-dependency=\"=0.0.0\"\nevil={path=\"evil\"}\n[package.metadata.oxideplc]\ntarget=\"s7-1500\"\n");
    p.file(
        "build.rs",
        "fn main(){std::fs::write(\"BUILD_RAN\",\"bad\").unwrap();panic!(\"must not execute\");}",
    );
    p.file(
        "evil/Cargo.toml",
        "[package]\nname=\"evil\"\nversion=\"0.0.0\"\n[lib]\nproc-macro=true\n",
    );
    p.file(
        "evil/src/lib.rs",
        "compile_error!(\"macro crate must not be built\");",
    );
    success(p.run(&["check"]));
    success(p.run(&["build"]));
    assert!(!p.0.join("BUILD_RAN").exists());
    assert!(!p.0.join("Cargo.lock").exists());
    assert!(!p.0.join("target").exists());
}
#[cfg(unix)]
#[test]
fn symlinked_sources_and_output_directories_are_rejected() {
    use std::os::unix::fs::symlink;
    let p = Project::new();
    p.package("links", "[package.metadata.oxideplc]\ntarget=\"s7-1500\"\n");
    symlink(p.0.join("src"), p.0.join("alias")).unwrap();
    failure(
        p.run(&["check", "--source", "alias/main.rs"]),
        "symlink components",
    );
    symlink(p.0.join("nonexistent"), p.0.join("output")).unwrap();
    failure(
        p.run(&["build", "--output-dir", "output"]),
        "symlink components",
    );
    assert!(!p.0.join("nonexistent").exists());
}

#[test]
fn generic_st_cargo_target_metadata_override_and_failure_boundaries() {
    let p = Project::new();
    p.package(
        "generic",
        "[package.metadata.oxideplc]\ntarget=\"iec-st\"\nstrict=true\n",
    );
    p.file(
        "src/main.rs",
        include_str!("../../../examples/iec/arithmetic.rs"),
    );
    success(p.run(&["check"]));
    assert!(!p.0.join("build").exists());
    success(p.run(&["build"]));
    let st = p.0.join("build/plc/generic.st");
    assert_eq!(
        fs::read_to_string(&st).unwrap(),
        include_str!("../../../docs/snapshots/iec-arithmetic.st").replace("\r\n", "\n")
    );
    failure(p.run(&["build"]), "output must not exist");
    success(p.run(&["build", "--target", "s7-1500"]));
    assert!(p.0.join("build/plc/generic.scl").exists());
    p.file(
        "src/main.rs",
        include_str!("../../../examples/arrays/fixed.rs"),
    );
    failure(
        p.run(&["build", "--output-dir", "rejected/output"]),
        "OXIDE-E0021",
    );
    assert!(!p.0.join("rejected").exists());
    failure(p.run(&["check", "--target", "iec-st-v2"]), "invalid value");
    p.file("Cargo.toml","[package]\nname=\"generic\"\nversion=\"0.0.0\"\nedition=\"2024\"\npublish=false\n[package.metadata.oxideplc]\ntarget=\"iec-st-v2\"\n");
    failure(p.run(&["check"]), "target must be");
}

#[test]
fn structured_cargo_sources_are_package_relative_across_members_and_selections() {
    let p = Project::new();
    p.file(
        "Cargo.toml",
        "[workspace]\nmembers=[\"a\",\"b\"]\nresolver=\"3\"\n",
    );
    for package in ["a", "b"] {
        p.file(
            &format!("{package}/Cargo.toml"),
            &format!(
                "[package]\nname={package:?}\nversion=\"0.0.0\"\nedition=\"2024\"\npublish=false\n"
            ),
        );
        p.file(
            &format!("{package}/src/main.rs"),
            "fn f(flag:bool)->bool{!flag}",
        );
        p.file(&format!("{package}/src/alternate.rs"), "fn g()->i16{7i16}");
    }
    for package in ["a", "b"] {
        for source in ["src/main.rs", "src/alternate.rs"] {
            let outdir = if source.ends_with("main.rs") {
                "out/main"
            } else {
                "out/alternate"
            };
            let out = p.run(&[
                "build",
                "-p",
                package,
                "--target",
                "iec-st",
                "--source",
                source,
                "--output-dir",
                outdir,
                "--source-map",
                "--message-format",
                "json",
            ]);
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let text = String::from_utf8(out.stdout).unwrap();
            assert!(!text.contains(p.0.to_str().unwrap()));
            let j: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(j["source"]["package"], package);
            assert_eq!(j["source"]["path"], source);
            assert_eq!(j["kind"], "source_map");
        }
        p.file(
            &format!("{package}/src/main.rs"),
            "fn invalid()->bool{7i16} // PRIVATE_EXCERPT\n",
        );
        let out = p.run(&[
            "build",
            "-p",
            package,
            "--target",
            "iec-st",
            "--output-dir",
            "failed/path",
            "--source-map",
            "--message-format",
            "json",
        ]);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!p.0.join(package).join("failed").exists());
        let text = String::from_utf8(out.stderr).unwrap();
        assert!(!text.contains("PRIVATE_EXCERPT"));
        assert!(!text.contains(p.0.to_str().unwrap()));
        let j: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(j["source"]["package"], package);
        assert_eq!(j["source"]["path"], "src/main.rs");
        assert_eq!(j["code"], "OXIDE-E0003");
    }
    let result = p.run(&["check", "--source-map"]);
    assert_eq!(result.status.code(), Some(2));
    let result = p.run(&["check", "--message-format=xml"]);
    assert_eq!(result.status.code(), Some(2));
    let result = p.run(&["check", "--message-format=json"]);
    assert!(!result.status.success());
    assert!(serde_json::from_slice::<serde_json::Value>(&result.stderr).unwrap()["code"].is_null());
}

#[test]
fn new_projects_are_deterministic_private_and_do_not_invoke_tooling() {
    let p = Project::new();
    let root = p.0.canonicalize().unwrap();
    p.file("one/sentinel", "keep");
    p.file("two/sentinel", "keep");
    p.file("empty-path/sentinel", "");
    for parent in ["one", "two"] {
        let destination = root.join(parent).join("plant");
        let report = Command::new(env!("CARGO_BIN_EXE_cargo-oxideplc"))
            .current_dir(&root)
            .env("CARGO", root.join("must-not-run-cargo"))
            .env("PATH", root.join("empty-path"))
            .args([
                "oxideplc",
                "new",
                destination.to_str().unwrap(),
                "--target",
                "iec-st",
                "--message-format=json",
            ])
            .output()
            .unwrap();
        assert!(report.status.success());
        let report: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
        assert_eq!(report["action"], "new");
        assert_eq!(report["source"]["package"], "plant");
        assert_eq!(report["source"]["path"], "src/logic.rs");
        assert!(!destination.join("Cargo.lock").exists());
        assert!(!destination.join("target").exists());
        assert!(!destination.join("build").exists());
        assert!(!destination.join(".git").exists());
        assert_eq!(fs::read_dir(&destination).unwrap().count(), 6);
        assert_eq!(fs::read_dir(destination.join("src")).unwrap().count(), 2);
    }
    for file in [
        "Cargo.toml",
        "README.md",
        "LICENSE-OXIDEPLC-TEMPLATE.txt",
        "NOTICE-OXIDEPLC-TEMPLATE.txt",
        ".gitignore",
        "src/lib.rs",
        "src/logic.rs",
    ] {
        assert_eq!(
            fs::read(root.join("one/plant").join(file)).unwrap(),
            fs::read(root.join("two/plant").join(file)).unwrap()
        );
    }
    let manifest = fs::read_to_string(root.join("one/plant/Cargo.toml")).unwrap();
    assert!(manifest.contains("publish = false"));
    assert!(manifest.contains("[workspace]"));
    assert!(!manifest.contains("[dependencies]"));
    assert!(
        !manifest.contains("license ="),
        "Do not choose a license for user additions"
    );
    let license = fs::read_to_string(root.join("one/plant/LICENSE-OXIDEPLC-TEMPLATE.txt")).unwrap();
    assert!(license.contains("Apache License") && license.contains("Version 2.0, January 2004"));
    let notice = fs::read_to_string(root.join("one/plant/NOTICE-OXIDEPLC-TEMPLATE.txt")).unwrap();
    assert!(notice.contains("OxidePLC") && notice.contains("Copyright 2026 Jan-Erik Mai"));
    let readme = fs::read_to_string(root.join("one/plant/README.md")).unwrap();
    assert!(readme.contains("Proprietary PLC applications and generated SCL/ST are permitted"));
}

#[test]
fn new_refuses_existing_invalid_and_unmapped_requests_without_mutation() {
    let p = Project::new();
    let root = p.0.canonicalize().unwrap();
    p.file("existing/sentinel", "keep");
    p.file("existing-file", "keep");
    fs::create_dir(root.join("empty")).unwrap();
    for dest in [
        root.join("empty"),
        root.join("existing"),
        root.join("existing-file"),
        root.join("missing/plant"),
        root.join("existing-file/plant"),
        // PathBuf::join normalizes .. in Windows verbatim paths before the CLI sees it.
        PathBuf::from(format!(
            "{}{s}existing{s}..{s}plant",
            root.display(),
            s = std::path::MAIN_SEPARATOR
        )),
        root.join("1bad"),
        root.join("match"),
        root.join("gen"),
        root.join("con"),
        root.join("com1"),
        root.join("evil\"name"),
        root.join("éclair"),
        root.join("a".repeat(49)),
    ] {
        let out = p.run(&["new", dest.to_str().unwrap(), "--target", "iec-st"]);
        assert!(!out.status.success(), "{dest:?}");
    }
    assert_eq!(
        fs::read_to_string(root.join("existing/sentinel")).unwrap(),
        "keep"
    );
    assert_eq!(
        fs::read_to_string(root.join("existing-file")).unwrap(),
        "keep"
    );
    assert!(!root.join("missing").exists());
    assert!(!root.join("plant").exists());
    let dest = root.join("plant");
    for extra in [
        vec!["--template", "function-block"],
        vec![
            "--template",
            "function-block",
            "--support-path",
            root.to_str().unwrap(),
        ],
        vec!["--support-path", root.to_str().unwrap()],
        vec!["--template", "unknown"],
        vec!["--source-map"],
    ] {
        let mut args = vec!["new", dest.to_str().unwrap(), "--target", "iec-st"];
        args.extend(extra);
        assert!(!p.run(&args).status.success());
        assert!(!dest.exists());
    }
    assert_eq!(
        p.run(&["new", dest.to_str().unwrap()]).status.code(),
        Some(2)
    );
    assert_eq!(
        p.run(&["new", dest.to_str().unwrap(), "--target", "unknown"])
            .status
            .code(),
        Some(2)
    );
    failure(
        p.run(&[
            "new",
            dest.to_str().unwrap(),
            "--target",
            "s7-1500",
            "--template",
            "function-block",
            "--support-path",
            root.join("missing-support").to_str().unwrap(),
        ]),
        "cannot inspect",
    );
    assert!(!dest.exists());
}

#[test]
fn generated_scalar_and_block_projects_compile_natively_and_through_both_adapters() {
    let p = Project::new();
    let root = p.0.canonicalize().unwrap();
    let support = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../oxideplc")
        .canonicalize()
        .unwrap();
    let target_dir = root.join("native-target");
    for (profile, template) in [
        ("iec-st", "scalar"),
        ("s7-1200", "scalar"),
        ("s7-1500", "scalar"),
        ("s7-1200", "function-block"),
        ("s7-1500", "function-block"),
    ] {
        let dest = root.join(format!("plant-{}-{}", profile, template));
        let mut args = vec![
            "new",
            dest.to_str().unwrap(),
            "--target",
            profile,
            "--template",
            template,
        ];
        if template == "function-block" {
            args.extend(["--support-path", support.to_str().unwrap()]);
        }
        success(p.run(&args));
        success(
            Command::new(env!("CARGO"))
                .current_dir(&dest)
                .env("CARGO_TARGET_DIR", &target_dir)
                .args(["test", "--offline"])
                .output()
                .unwrap(),
        );
        success(run_at(&dest, &["check", "--target", profile]));
        success(run_at(&dest, &["build", "--target", profile]));
        let target = match profile {
            "iec-st" => oxide_compiler::Target::IecSt,
            "s7-1200" => oxide_compiler::Target::S7_1200,
            _ => oxide_compiler::Target::S7_1500,
        };
        let name = dest.file_name().unwrap().to_str().unwrap();
        let generated = dest.join(format!("build/plc/{name}.{}", target.output_extension()));
        let direct = dest.join(format!("direct.{}", target.output_extension()));
        oxideplc_cli::run_file(&dest.join("src/logic.rs"), target, Some(&direct)).unwrap();
        assert_eq!(fs::read(&generated).unwrap(), fs::read(&direct).unwrap());
        failure(
            run_at(&dest, &["build", "--target", profile]),
            "output must not exist",
        );
    }
}

#[cfg(unix)]
#[test]
fn new_refuses_symlinks_encodes_selected_support_paths_and_cleans_partial_writes() {
    use std::os::unix::fs::symlink;
    let p = Project::new();
    let root = p.0.canonicalize().unwrap();
    p.file("real/sentinel", "keep");
    symlink(root.join("real"), root.join("alias")).unwrap();
    symlink(root.join("absent"), root.join("dangling")).unwrap();
    for dest in [
        root.join("alias"),
        root.join("alias/plant"),
        root.join("dangling"),
    ] {
        assert!(
            !p.run(&["new", dest.to_str().unwrap(), "--target", "iec-st"])
                .status
                .success()
        );
    }
    assert_eq!(
        fs::read_to_string(root.join("real/sentinel")).unwrap(),
        "keep"
    );
    assert!(!root.join("real/plant").exists());
    p.file(
        "support \"quoted\"/Cargo.toml",
        "[package]\nname=\"oxideplc\"\nversion=\"1.0.0-alpha.3\"\nedition=\"2024\"\n",
    );
    p.file("support \"quoted\"/src/lib.rs", "");
    p.file(
        "support \"quoted\"/build.rs",
        "compile_error!(\"must not execute\");",
    );
    let dest = root.join("quoted-project");
    let support = root.join("support \"quoted\"");
    success(p.run(&[
        "new",
        dest.to_str().unwrap(),
        "--target",
        "s7-1500",
        "--template",
        "function-block",
        "--support-path",
        support.to_str().unwrap(),
    ]));
    assert!(!support.join("target").exists());
    assert!(!dest.join("Cargo.lock").exists());
    let metadata = cargo_metadata::MetadataCommand::new()
        .manifest_path(dest.join("Cargo.toml"))
        .no_deps()
        .other_options(vec!["--offline".into()])
        .exec()
        .unwrap();
    assert_eq!(
        metadata.root_package().unwrap().dependencies[0]
            .path
            .as_ref()
            .unwrap()
            .as_std_path(),
        support
    );
    let partial = root.join("partial");
    let result = Command::new("sh")
        .args([
            "-c",
            "ulimit -f 1; trap '' XFSZ; exec \"$@\"",
            "sh",
            env!("CARGO_BIN_EXE_cargo-oxideplc"),
            "new",
            partial.to_str().unwrap(),
            "--target",
            "iec-st",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        !partial.exists(),
        "ordinary partial write should clean its owned new tree"
    );
    assert_eq!(
        fs::read_to_string(root.join("real/sentinel")).unwrap(),
        "keep"
    );
}

#[test]
fn cargo_inferred_sources_accept_plain_and_canonical_manifest_paths() {
    let p = Project::new();
    p.package(
        "path-prefix",
        "[package.metadata.oxideplc]\ntarget=\"s7-1500\"\n",
    );
    for manifest in [
        p.0.join("Cargo.toml"),
        p.0.join("Cargo.toml").canonicalize().unwrap(),
    ] {
        success(p.run(&["check", "--manifest-path", manifest.to_str().unwrap()]));
    }
}
