mod new;
use cargo_metadata::{MetadataCommand, Package, TargetKind};
use clap::{Parser, Subcommand};
use oxide_compiler::Target;
use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = "Create PLC projects or check/build source using offline Cargo metadata"
)]
struct Cli {
    #[arg(long, global=true, default_value="text", value_parser=["text","json"])]
    message_format: String,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Create a new local project without running Cargo, Git or build scripts.
    New(NewOptions),
    Check(Options),
    Build(BuildOptions),
}
#[derive(clap::Args)]
struct NewOptions {
    path: PathBuf,
    #[arg(long, value_parser=["s7-1200","s7-1500","iec-st"])]
    target: String,
    #[arg(long, default_value="scalar", value_parser=["scalar","function-block"])]
    template: String,
    #[arg(long)]
    support_path: Option<PathBuf>,
}
#[derive(clap::Args)]
struct BuildOptions {
    #[command(flatten)]
    options: Options,
    #[arg(long)]
    source_map: bool,
}
#[derive(clap::Args)]
struct Options {
    #[arg(long)]
    manifest_path: Option<PathBuf>,
    #[arg(short, long)]
    package: Option<String>,
    #[arg(long, value_parser = ["s7-1200", "s7-1500", "iec-st"])]
    target: Option<String>,
    #[arg(long)]
    source: Option<PathBuf>,
    #[arg(long)]
    output_dir: Option<PathBuf>,
}
fn parse_target(value: &str) -> Result<Target, String> {
    match value {
        "s7-1200" => Ok(Target::S7_1200),
        "s7-1500" => Ok(Target::S7_1500),
        "iec-st" => Ok(Target::IecSt),
        _ => Err("target must be s7-1200, s7-1500 or iec-st".into()),
    }
}
fn relative(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(
            "source/output-dir must be nonempty package-relative paths without . or ..".into(),
        );
    }
    Ok(())
}
/// Reject existing symlink components, including dangling links; no race defense.
fn contained(root: &Path, path: &Path) -> Result<PathBuf, String> {
    relative(path)?;
    let mut full = root.to_path_buf();
    for component in path.components() {
        full.push(component);
        match fs::symlink_metadata(&full) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "symlink components are unsupported: {}",
                    oxideplc_cli::display_path(&full)
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "cannot inspect {}: {e}",
                    oxideplc_cli::display_path(&full)
                ));
            }
        }
    }
    Ok(full)
}
#[derive(Default)]
struct Config {
    target: Option<String>,
    source: Option<PathBuf>,
    output: Option<PathBuf>,
}
fn config(package: &Package) -> Result<Config, String> {
    let Some(value) = package.metadata.get("oxideplc") else {
        return Ok(Config::default());
    };
    let table = value
        .as_object()
        .ok_or("package.metadata.oxideplc must be a table")?;
    let mut config = Config::default();
    for (key, value) in table {
        if key == "strict" {
            if value.as_bool() != Some(true) {
                return Err("only strict = true is supported".into());
            }
            continue;
        }
        let value = value
            .as_str()
            .ok_or_else(|| format!("oxideplc.{key} must be a string"))?;
        match key.as_str() {
            "target" => {
                parse_target(value)?;
                config.target = Some(value.into());
            }
            "source" => {
                relative(Path::new(value))?;
                config.source = Some(value.into());
            }
            "output-dir" => {
                relative(Path::new(value))?;
                config.output = Some(value.into());
            }
            _ => return Err(format!("unknown oxideplc configuration key: {key}")),
        }
    }
    Ok(config)
}
fn run(cli: Cli) -> Result<String, oxideplc_cli::FileError> {
    let json = cli.message_format == "json";
    let (options, build, mapped) = match cli.command {
        Action::New(options) => return new::create(options, json),
        Action::Check(o) => (o, false, false),
        Action::Build(o) => (o.options, true, o.source_map),
    };
    let mut command = MetadataCommand::new();
    command.no_deps().other_options(vec!["--offline".into()]);
    if let Some(path) = &options.manifest_path {
        command.manifest_path(path);
    }
    let selected_manifest = if let Some(path) = &options.manifest_path {
        Some(path.clone())
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .ancestors()
            .map(|p| p.join("Cargo.toml"))
            .find(|p| p.is_file())
    };
    let selected_manifest = selected_manifest
        .map(fs::canonicalize)
        .transpose()
        .map_err(|e| format!("cannot resolve manifest: {e}"))?;
    let metadata = command
        .exec()
        .map_err(|e| format!("offline project metadata failed: {e}"))?;
    let members: Vec<_> = metadata
        .packages
        .iter()
        .filter(|p| metadata.workspace_members.contains(&p.id))
        .collect();
    let package = if let Some(name) = &options.package {
        members
            .iter()
            .find(|p| p.name.as_str() == name)
            .copied()
            .ok_or_else(|| format!("unknown workspace package: {name}"))?
    } else if let Some(package) = members.iter().find(|p| {
        selected_manifest
            .as_ref()
            .is_some_and(|m| fs::canonicalize(&p.manifest_path).ok().as_ref() == Some(m))
    }) {
        *package
    } else if let Some(root) = metadata.root_package() {
        root
    } else if members.len() == 1 {
        members[0]
    } else {
        return Err("ambiguous workspace; select a member using --package".into());
    };
    let config = config(package)?;
    let target = options
        .target
        .as_deref()
        .or(config.target.as_deref())
        .ok_or("set --target or package.metadata.oxideplc.target")?;
    let target = parse_target(target)?;
    let package_root = package
        .manifest_path
        .parent()
        .ok_or("manifest has no parent")?
        .as_std_path();
    let root = fs::canonicalize(package_root)
        .map_err(|e| format!("cannot resolve package directory: {e}"))?;
    let source = if let Some(source) = options.source.or(config.source) {
        source
    } else {
        let targets: Vec<_> = package
            .targets
            .iter()
            .filter(|t| {
                t.kind
                    .iter()
                    .any(|k| matches!(k, TargetKind::Lib | TargetKind::Bin))
            })
            .collect();
        if targets.len() != 1 {
            return Err(
                "ambiguous source; set --source or package.metadata.oxideplc.source".into(),
            );
        }
        let path = targets[0].src_path.as_std_path();
        // Cargo's paths share a representation; canonicalization adds a Windows prefix.
        path.strip_prefix(package_root)
            .map_err(|_| "Cargo target source must be inside selected package")?
            .to_path_buf()
    };
    let identity = oxide_compiler::source_map::SourceIdentity {
        package: Some(package.name.to_string()),
        path: source
            .iter()
            .map(|part| part.to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
    };
    let source = contained(&root, &source)?;
    let output = contained(
        &root,
        &options
            .output_dir
            .or(config.output)
            .unwrap_or_else(|| PathBuf::from("build/plc")),
    )?;
    if build {
        // Validate once before creating any output directory or reporting a map.
        let text = oxideplc_cli::read_source_report(&source, &identity)?;
        let generated = oxideplc_cli::compile_report(&text, target, &identity, mapped)?;
        fs::create_dir_all(&output).map_err(|e| format!("cannot create output directory: {e}"))?;
        let output = output.join(format!("{}.{}", package.name, target.output_extension()));
        oxideplc_cli::write_target_output(&output, &generated.code, target)?;
        if mapped {
            Ok(generated.map_json(&identity, target))
        } else if json {
            Ok(oxide_compiler::source_map::success_json("build", &identity))
        } else {
            Ok(format!("Generated {}", oxideplc_cli::display_path(&output)))
        }
    } else {
        oxideplc_cli::run_file_report(&source, target, None, &identity, false)?;
        if json {
            Ok(oxide_compiler::source_map::success_json("check", &identity))
        } else {
            Ok(format!("Checked {}", oxideplc_cli::display_path(&source)))
        }
    }
}

fn main() -> ExitCode {
    // Cargo invokes cargo-oxideplc with an extra 'oxideplc' argument.
    let mut args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|s| s == "oxideplc") {
        args.remove(1);
    }
    let cli = Cli::parse_from(args);
    let json = cli.message_format == "json";
    oxideplc_cli::finish(run(cli), json)
}
