use clap::{Parser, Subcommand, ValueEnum};
use oxide_compiler::Target;
use std::{path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    name = "oxideplc",
    version,
    about = "Compile a strictly validated Rust subset to experimental SCL or generic Structured Text"
)]
struct Cli {
    #[arg(long, value_enum, global = true, default_value = "text")]
    message_format: MessageFormat,
    #[command(subcommand)]
    command: Command,
}
#[derive(Clone, Copy, ValueEnum)]
enum MessageFormat {
    Text,
    Json,
}
#[derive(Subcommand)]
enum Command {
    /// Validate source without executing it or writing output.
    Check {
        input: PathBuf,
        #[arg(long, value_enum)]
        target: TargetArg,
    },
    /// Generate source; output must be a new .scl or .st file matching the target.
    Build {
        input: PathBuf,
        #[arg(long, value_enum)]
        target: TargetArg,
        #[arg(short, long)]
        output: PathBuf,
        /// Write a versioned JSON source map to stdout after successful generation.
        #[arg(long)]
        source_map: bool,
    },
}
#[derive(Clone, Copy, ValueEnum)]
enum TargetArg {
    S7_1200,
    S7_1500,
    IecSt,
}
impl From<TargetArg> for Target {
    fn from(cpu: TargetArg) -> Self {
        match cpu {
            TargetArg::S7_1200 => Self::S7_1200,
            TargetArg::S7_1500 => Self::S7_1500,
            TargetArg::IecSt => Self::IecSt,
        }
    }
}
fn run(cli: Cli) -> Result<String, oxideplc_cli::FileError> {
    let json = matches!(cli.message_format, MessageFormat::Json);
    let (input, target, output, mapped) = match cli.command {
        Command::Check { input, target } => (input, Target::from(target), None, false),
        Command::Build {
            input,
            target,
            output,
            source_map,
        } => (input, Target::from(target), Some(output), source_map),
    };
    let identity = oxide_compiler::source_map::SourceIdentity {
        package: None,
        path: input.to_string_lossy().into_owned(),
    };
    let result =
        oxideplc_cli::run_file_report(&input, target, output.as_deref(), &identity, mapped)?;
    if mapped {
        Ok(result.expect("build result").map_json(&identity, target))
    } else if json {
        Ok(oxide_compiler::source_map::success_json(
            if output.is_some() { "build" } else { "check" },
            &identity,
        ))
    } else if let Some(output) = output {
        Ok(format!("Generated {}", oxideplc_cli::display_path(&output)))
    } else {
        Ok(format!("Checked {}", oxideplc_cli::display_path(&input)))
    }
}
fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = matches!(cli.message_format, MessageFormat::Json);
    oxideplc_cli::finish(run(cli), json)
}
