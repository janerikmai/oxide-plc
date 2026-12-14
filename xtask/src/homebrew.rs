//! Offline release-input validation. Network access and PR creation stay in CI glue.
use crate::support::{Result, read_json, require, sha};
use clap::Subcommand;
use semver::Version;
use serde_json::{Value, json};
use std::{fs, io::Write, path::PathBuf};

const REPO: &str = "https://github.com/oxide-plc/oxide-plc";
const TEMPLATE: &str = include_str!("../templates/oxideplc.rb");

#[derive(Subcommand)]
pub enum Action {
    /// Reject untrusted tag syntax before using a tag in network requests.
    ValidateTag {
        #[arg(long)]
        tag: String,
    },
    /// Check a published release and its source metadata; never writes the tap directly.
    Prepare {
        #[arg(long)]
        tag: String,
        #[arg(long)]
        release: PathBuf,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        metadata: PathBuf,
        #[arg(long)]
        archive: PathBuf,
        #[arg(long)]
        formula: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
}

pub fn run(action: Action) -> Result<()> {
    match action {
        Action::ValidateTag { tag } => {
            println!("{}", version(&tag)?);
        }
        Action::Prepare {
            tag,
            release,
            commit,
            metadata,
            archive,
            formula,
            output,
        } => {
            let (plan, content) = prepare(
                &tag,
                &read_json(&release)?,
                &commit,
                &read_json(&metadata)?,
                &fs::read(archive)?,
                &fs::read_to_string(formula)?,
            )?;
            if let Some(content) = content {
                // Separate candidate path, exclusive creation: do not overwrite the live formula.
                let mut file = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(output)?;
                file.write_all(content.as_bytes())?;
            }
            println!("{}", serde_json::to_string(&plan)?);
        }
    }
    Ok(())
}
fn version(tag: &str) -> Result<Version> {
    require(tag.len() <= 128, "Release tag is too long")?;
    let value = Version::parse(
        tag.strip_prefix('v')
            .ok_or("Release tag must start with v")?,
    )?;
    require(
        value.build.is_empty() && format!("v{value}") == tag,
        "Use a canonical release version without build metadata",
    )?;
    Ok(value)
}
fn commit_sha(commit: &str) -> Result<()> {
    require(
        matches!(commit.len(), 40 | 64)
            && commit
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "Expected an immutable 40/64-character lowercase source commit",
    )
}
fn field<'a>(formula: &'a str, key: &str) -> Result<&'a str> {
    let prefix = format!("  {key} \"");
    let values: Vec<_> = formula
        .lines()
        .filter_map(|line| line.strip_prefix(&prefix).and_then(|v| v.strip_suffix('"')))
        .collect();
    require(
        values.len() == 1,
        format!("Expected one formula {key} field"),
    )?;
    Ok(values[0])
}
fn render(version: &Version, commit: &str, digest: &str) -> String {
    TEMPLATE
        .replace("{{VERSION}}", &version.to_string())
        .replace("{{COMMIT}}", commit)
        .replace("{{SHA256}}", digest)
}
fn prepare(
    tag: &str,
    release: &Value,
    commit: &str,
    metadata: &Value,
    archive: &[u8],
    formula: &str,
) -> Result<(Value, Option<String>)> {
    let next = version(tag)?;
    commit_sha(commit)?;
    require(
        release["tag_name"] == tag
            && release["draft"] == false
            && release["published_at"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            && release["html_url"] == format!("{REPO}/releases/tag/{tag}"),
        "Expected the published upstream release (stable or prerelease)",
    )?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("Expected Cargo metadata")?;
    let cli: Vec<_> = packages
        .iter()
        .filter(|p| p["name"] == "oxideplc-cli")
        .collect();
    require(
        cli.len() == 1 && cli[0]["version"] == next.to_string(),
        "Released CLI package version does not match the release tag",
    )?;
    require(
        cli[0]["targets"].as_array().is_some_and(|targets| {
            targets.iter().any(|t| {
                t["name"] == "oxideplc"
                    && t["kind"]
                        .as_array()
                        .is_some_and(|k| k.iter().any(|v| v == "bin"))
            })
        }),
        "Released package must provide the oxideplc binary",
    )?;
    require(!archive.is_empty(), "Source archive is empty")?;
    let old = Version::parse(field(formula, "version")?)?;
    let old_url = field(formula, "url")?;
    let old_commit = old_url
        .strip_prefix(&format!("{REPO}/archive/"))
        .and_then(|s| s.strip_suffix(".tar.gz"))
        .ok_or("Current formula must use an immutable upstream source archive")?;
    commit_sha(old_commit)?;
    let old_hash = field(formula, "sha256")?;
    require(
        old_hash.len() == 64 && old_hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid current archive hash",
    )?;
    let expected = render(&old, old_commit, old_hash);
    let legacy = expected
        .replace("assert_equal", "assert_match")
        .replace(").strip", ")");
    require(
        formula == expected || formula == legacy,
        "Formula layout changed; review the template instead of discarding manual changes",
    )?;
    let digest = sha(archive);
    let mut plan = json!({"changed":false,"tag":tag,"version":next.to_string(),"source_commit":commit,
        "source_url":format!("{REPO}/archive/{commit}.tar.gz"),"archive_sha256":digest,
        "release_url":release["html_url"],"branch":format!("codex/homebrew-{next}")});
    if next < old {
        plan["reason"] = json!("Tap already has a newer version; no downgrade");
        return Ok((plan, None));
    }
    if next == old {
        require(
            old_commit == commit && old_hash == digest,
            "Refusing to replace source/checksum for an existing version",
        )?;
        plan["reason"] = json!("Tap is already current");
        return Ok((plan, None));
    }
    plan["changed"] = json!(true);
    Ok((plan, Some(render(&next, commit, &digest))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str) -> Value {
        json!({"tag_name":tag,"draft":false,"published_at":"2026-12-13T00:00:00Z","html_url":format!("{REPO}/releases/tag/{tag}")})
    }
    fn metadata(version: &str) -> Value {
        json!({"packages":[{"name":"oxideplc-cli","version":version,"targets":[{"name":"oxideplc","kind":["bin"]}]}]})
    }
    fn formula(version: &str) -> String {
        render(
            &Version::parse(version).unwrap(),
            &"a".repeat(64),
            &sha(b"old"),
        )
    }
    #[test]
    fn rejects_tag_injection_noncanonical_versions_and_mutable_refs() {
        for tag in [
            "main",
            "1.0.0",
            "v01.0.0",
            "v1.0.0+build",
            "v1.0.0\n",
            "v1.0.0\"; injected",
            "v1.0.0/../../main",
            "v$(echo injected)",
        ] {
            assert!(version(tag).is_err(), "{tag}");
        }
        assert!(commit_sha("main").is_err());
        version("v1.0.0-alpha.1").unwrap();
    }
    #[test]
    fn rejects_unpublished_or_mismatched_release_inputs() {
        let tag = "v1.0.0-alpha.1";
        let old = formula("1.0.0-alpha");
        let commit = "b".repeat(64);
        let mut draft = release(tag);
        draft["draft"] = json!(true);
        let mut other = release(tag);
        other["html_url"] = json!("https://example.com/release");
        for bad in [draft, other, release("v1.0.0")] {
            assert!(prepare(tag, &bad, &commit, &metadata("1.0.0-alpha.1"), b"new", &old).is_err());
        }
        assert!(
            prepare(
                tag,
                &release(tag),
                &commit,
                &metadata("1.0.0-alpha"),
                b"new",
                &old
            )
            .is_err()
        );
    }
    #[test]
    fn prevents_downgrades_republishing_and_manual_formula_loss() {
        let tag = "v1.0.0-alpha.1";
        let commit = "a".repeat(64);
        let meta = metadata("1.0.0-alpha.1");
        assert!(
            !prepare(
                tag,
                &release(tag),
                &commit,
                &meta,
                b"new",
                &formula("1.0.0")
            )
            .unwrap()
            .0["changed"]
                .as_bool()
                .unwrap()
        );
        assert!(
            prepare(
                tag,
                &release(tag),
                &commit,
                &meta,
                b"different",
                &formula("1.0.0-alpha.1")
            )
            .is_err()
        );
        let modified = formula("1.0.0-alpha") + "# manual change\n";
        assert!(prepare(tag, &release(tag), &commit, &meta, b"new", &modified).is_err());
        let (plan, content) = prepare(
            tag,
            &release(tag),
            &commit,
            &meta,
            b"old",
            &formula("1.0.0-alpha.1"),
        )
        .unwrap();
        assert_eq!(plan["changed"], false);
        assert!(content.is_none());
    }
    #[test]
    fn accepts_published_prerelease_and_legacy_formula() {
        let tag = "v1.0.0-alpha.1";
        let commit = "b".repeat(64);
        let old = formula("1.0.0-alpha")
            .replace("assert_equal", "assert_match")
            .replace(").strip", ")");
        let mut published = release(tag);
        published["prerelease"] = json!(true);
        let (plan, content) = prepare(
            tag,
            &published,
            &commit,
            &metadata("1.0.0-alpha.1"),
            b"new",
            &old,
        )
        .unwrap();
        assert_eq!(plan["changed"], true);
        assert!(
            content
                .unwrap()
                .contains("assert_equal \"oxideplc 1.0.0-alpha.1\"")
        );
    }
}
