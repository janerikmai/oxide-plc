//! Explicit local project creation; no Cargo, Git, subprocess or dependency resolution.
use crate::{NewOptions, parse_target};
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

fn absolute(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("project/support paths must be nonempty and contain no .. components".into());
    }
    if !path.is_absolute()
        && (path.has_root() || path.components().any(|c| matches!(c, Component::Prefix(_))))
    {
        return Err("drive-relative and root-relative paths are unsupported".into());
    }
    if path.is_absolute() {
        Ok(path.into())
    } else {
        Ok(std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path))
    }
}
fn real_directory(path: &Path) -> Result<(), String> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        // A Windows drive/UNC prefix is not a directory until RootDir is appended.
        if matches!(component, Component::Prefix(_)) {
            continue;
        }
        let m = fs::symlink_metadata(&current).map_err(|e| {
            format!(
                "cannot inspect directory {}: {e}",
                oxideplc_cli::display_path(&current)
            )
        })?;
        if m.file_type().is_symlink() || !m.is_dir() {
            return Err(
                "project/support ancestors must be existing real directories, without symlinks"
                    .into(),
            );
        }
    }
    Ok(())
}
fn package_name(path: &Path) -> Result<&str, String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("project directory must have a UTF-8 package name")?;
    let normalized = name.replace('-', "_");
    let reserved = "as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while async await dyn abstract become box do final macro override priv typeof unsized virtual yield try gen union macro_rules std core alloc test build deps examples incremental native con prn aux nul";
    if name.len() > 48
        || !name.starts_with(|c: char| c.is_ascii_lowercase())
        || !name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
        || reserved.split_whitespace().any(|s| s == normalized)
        || (1..=9).any(|n| name == format!("com{n}") || name == format!("lpt{n}"))
    {
        return Err("package name must start with a lowercase ASCII letter, use at most 48 lowercase letters/digits/-/_, and avoid reserved names".into());
    }
    Ok(name)
}
fn write_new(path: &Path, text: &str, created: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create template file: {e}"))?;
    created.push(path.to_path_buf());
    f.write_all(text.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("cannot write template file: {e}"))
}
pub(super) fn create(options: NewOptions, json: bool) -> Result<String, oxideplc_cli::FileError> {
    let target = parse_target(&options.target)?;
    let block = options.template == "function-block";
    if block && target == oxide_compiler::Target::IecSt {
        return Err("function-block is unsupported by iec-st; use the scalar template".into());
    }
    if block != options.support_path.is_some() {
        return Err("--support-path is required only for the function-block template".into());
    }
    let destination = absolute(&options.path)?;
    let name = package_name(&destination)?;
    let parent = destination
        .parent()
        .ok_or("project parent directory is required")?;
    real_directory(parent)?;
    let dependency = if let Some(path) = options.support_path {
        let path = absolute(&path)?;
        real_directory(&path)?;
        let manifest = fs::symlink_metadata(path.join("Cargo.toml"))
            .map_err(|e| format!("support path needs a regular Cargo.toml: {e}"))?;
        if !manifest.file_type().is_file() {
            return Err("support Cargo.toml must be a regular file, not a symlink".into());
        }
        let path = path.to_str().ok_or("support path must be UTF-8")?;
        if path.chars().any(char::is_control) {
            return Err("support path cannot contain control characters".into());
        }
        // JSON string escaping is valid TOML basic-string escaping for this path subset.
        let literal = oxide_compiler::source_map::json_text(path.to_owned().into());
        format!(
            "\n[dependencies]\noxideplc = {{ path = {literal}, version = \"=1.0.0-alpha.3\" }}\n"
        )
    } else {
        String::new()
    };
    let manifest = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\nrust-version = \"1.95\"\npublish = false\n\n[workspace]\n\n[package.metadata.oxideplc]\ntarget = \"{}\"\nsource = \"src/logic.rs\"\noutput-dir = \"build/plc\"\nstrict = true\n\n[lints.rust]\nunsafe_code = \"forbid\"\n{dependency}",
        target.name()
    );
    let readme = format!(
        "# {name}\n\nPrivate, unpublished OxidePLC project. OxidePLC starter files are Apache-2.0 licensed;\nsee LICENSE-OXIDEPLC-TEMPLATE.txt and NOTICE-OXIDEPLC-TEMPLATE.txt. You choose the license for your own additions.\nProprietary PLC applications and generated SCL/ST are permitted.\n\nTarget: {}. Template: {}. src/logic.rs is PLC input; src/lib.rs is the native\nhost/test wrapper. Standard Rust edition 2024, minimum Rust 1.95.\n\nCreation only writes files. It does not invoke Cargo, Git, builds, macros, shell\nscripts, dependency resolution, downloads, uploads or physical deployment. No\ncredentials, accounts, remote dependency URLs or registry oxideplc dependency are\ncreated. Function blocks use only the explicitly selected local support checkout.\nCreation checks its directory/manifest shape, not its package identity or trust.\n\nAfter reviewing the files and trusting the project/support code, explicitly run:\n\n```sh\ncargo test --offline\ncargo clippy --all-targets --offline -- -D warnings\ncargo fmt -- --check\ncargo oxideplc check --target {}\ncargo oxideplc build --target {}\n```\n\nThe first native Cargo command may create Cargo.lock/target. Creation deliberately\ndoes not generate a lockfile or execute resolution. Dependencies must be cached\nfor offline native builds; acquiring missing dependencies is a separate explicit\naction. Native IDE Cargo/build scripts/procedural macros execute trusted code and\nare not a sandbox. PLC analysis does not execute submitted Rust. Metadata selects\nonly src/logic.rs, not the native wrapper; it supplies no physical I/O or startup.\n\nSCL/ST source and native tests do not establish vendor compatibility, physical\nretention/task/timer/counter behavior, cycle time, safe outputs, IEC certification\nor production readiness. Review generated source with the required approved\nengineering tools. All vendor/hardware and release gates still apply.\n\nDo not publish or change visibility without owner authorization. No Git repository\nis initialized. Existing project paths are always refused, including empty ones\nand symlinks. Parents must already be real directories without .. components\nor symlinks. Use an operator-controlled filesystem namespace: concurrent hostile\npath replacement and crash-level atomic project publication are not guaranteed.\nA failed write attempts to remove only files created by this command and empty\nnew directories; a crash or cleanup failure can leave a partial new project.\n",
        target.name(),
        options.template,
        target.name(),
        target.name()
    );
    let files = [
        ("Cargo.toml", manifest.as_str()),
        (
            "src/logic.rs",
            if block {
                include_str!("../templates/function-block/logic.rs")
            } else {
                include_str!("../templates/scalar/logic.rs")
            },
        ),
        (
            "src/lib.rs",
            if block {
                include_str!("../templates/function-block/lib.rs")
            } else {
                include_str!("../templates/scalar/lib.rs")
            },
        ),
        (".gitignore", "/target/\n/build/\n"),
        ("README.md", readme.as_str()),
        (
            "LICENSE-OXIDEPLC-TEMPLATE.txt",
            include_str!("../templates/LICENSE"),
        ),
        (
            "NOTICE-OXIDEPLC-TEMPLATE.txt",
            include_str!("../templates/NOTICE"),
        ),
    ];
    // Exclusive leaf creation is authoritative even after validation; never enter an existing tree.
    fs::create_dir(&destination).map_err(|e| {
        format!(
            "cannot create new project {} (destination must not exist): {e}",
            oxideplc_cli::display_path(&destination)
        )
    })?;
    let mut created = vec![];
    let mut source_created = false;
    let result = (|| -> Result<(), String> {
        fs::create_dir(destination.join("src"))
            .map_err(|e| format!("cannot create source directory: {e}"))?;
        source_created = true;
        for (relative, text) in files {
            let path = destination.join(relative);
            write_new(&path, text, &mut created)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        for file in created.iter().rev() {
            let _ = fs::remove_file(file);
        }
        if source_created {
            let _ = fs::remove_dir(destination.join("src"));
        }
        let _ = fs::remove_dir(&destination);
        return Err(error.into());
    }
    if json {
        Ok(oxide_compiler::source_map::success_json(
            "new",
            &oxide_compiler::source_map::SourceIdentity {
                package: Some(name.into()),
                path: "src/logic.rs".into(),
            },
        ))
    } else {
        Ok(format!(
            "Created {} ({}; {})",
            oxideplc_cli::display_path(&options.path),
            options.template,
            target.name()
        ))
    }
}
