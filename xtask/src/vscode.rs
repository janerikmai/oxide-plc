use crate::support::*;
use serde_json::json;
use std::{fs, path::Path, process::Command, time::Duration};

pub fn run(code: &Path, oxideplc: &Path, report: &Path) -> Result<()> {
    require(
        code.is_absolute() && oxideplc.is_absolute(),
        "--code and --oxideplc require absolute installed executable paths",
    )?;
    let repo = root();
    let mut tested = files(&repo.join("editors/vscode"))?
        .into_iter()
        .filter(|p| p.extension().is_some_and(|s| s == "js"))
        .collect::<Vec<_>>();
    tested.push(repo.join("editors/vscode/package.json"));
    tested.extend(files(&repo.join("xtask/src"))?);
    let before = hashes(&tested)?;
    let compiler_hash = sha(fs::read(oxideplc)?);
    let temporary = tempfile::Builder::new()
        .prefix("oxide-vscode-host-")
        .tempdir()?;
    let mut profiles = Vec::new();
    for mode in ["trusted", "restricted"] {
        let profile = temporary.path().join(mode);
        let project = profile.join("project");
        fs::create_dir_all(project.join("src"))?;
        fs::write(
            project.join("src/logic.rs"),
            "pub fn gate(a: bool, b: bool) -> bool { a && b }\n",
        )?;
        let user = profile.join("user/User");
        fs::create_dir_all(&user)?;
        write_json(
            &user.join("settings.json"),
            &json!({"oxideplc.compilerPath":oxideplc, "telemetry.telemetryLevel":"off",
            "update.mode":"none", "extensions.autoUpdate":false, "extensions.autoCheckUpdates":false,
            "extensions.ignoreRecommendations":true, "workbench.enableExperiments":false, "chat.disableAIFeatures":true,
            "security.workspace.trust.startupPrompt":"never"}),
        )?;
        let result_path = profile.join("result.json");
        let mut cmd = Command::new(code);
        cmd.args([
            "--new-window",
            "--wait",
            "--skip-welcome",
            "--skip-release-notes",
            "--disable-extensions",
            "--user-data-dir",
        ])
        .arg(profile.join("user"))
        .arg("--extensions-dir")
        .arg(profile.join("extensions"))
        .arg(format!(
            "--extensionDevelopmentPath={}",
            repo.join("editors/vscode").display()
        ))
        .arg(format!(
            "--extensionTestsPath={}",
            repo.join("editors/vscode/test/host.js").display()
        ))
        .arg("--verbose")
        .arg(project)
        .env("OXIDEPLC_HOST_TRUST", mode)
        .env("OXIDEPLC_HOST_REPORT", &result_path);
        if mode == "trusted" {
            cmd.arg("--disable-workspace-trust");
        }
        let output = capture(&mut cmd, Duration::from_secs(120), 8 * 1024 * 1024, false)?;
        let log = std::env::temp_dir().join(format!("oxide-vscode-host-{mode}.log"));
        fs::write(&log, [output.stdout, output.stderr].concat())?;
        require(
            output.status.success() && result_path.exists(),
            format!("Editor failed; see {}", log.display()),
        )?;
        let value = read_json(&result_path)?;
        require(
            value["result"] == "PASS",
            format!("Editor host check failed: {value}"),
        )?;
        profiles.push(value);
        println!("{mode} PASS");
    }
    require(
        before == hashes(&tested)? && compiler_hash == sha(fs::read(oxideplc)?),
        "Test files/compiler changed during editor run",
    )?;
    write_json(
        report,
        &json!({"suite":"editor-host-check", "result":"PASS", "host":host(), "architecture":std::env::consts::ARCH,
        "scope":"Installed Extension Development Host and CLI; scripted selections/notifications, documents, diagnostics and navigation. Disposable trusted/restricted profiles; no manual UX certification.",
        "profiles":profiles, "tested_files_sha256":before, "compiler_sha256":compiler_hash}),
    )
}
