//! Explicit local development checks. No tool installation or downloads.
mod benchmark;
mod dist;
mod homebrew;
mod lsp;
mod registry;
mod support;
mod vscode;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use support::Result;

#[derive(Parser)]
#[command(about = "Local OxidePLC development checks", version)]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Check installed registry tools and the trusted registry-only starter.
    RegistrySmoke {
        #[arg(long)]
        tools_root: PathBuf,
        #[arg(long)]
        report: PathBuf,
        /// Label an explicit source replacement as staging, never public registry evidence.
        #[arg(long)]
        staged: bool,
    },
    /// Validate release inputs and prepare a reviewed Homebrew formula update offline.
    Homebrew {
        #[command(subcommand)]
        command: homebrew::Action,
    },
    /// Package or independently smoke-test native downloadable tools.
    Dist {
        #[command(subcommand)]
        command: dist::Action,
    },
    /// Clean builds, CLI measurements and cross-host comparison.
    Benchmark {
        #[command(subcommand)]
        command: benchmark::Action,
    },
    /// Check an explicitly selected, installed rust-analyzer over local stdio.
    CheckNativeIde {
        #[arg(long)]
        rust_analyzer: PathBuf,
        #[arg(long)]
        oxideplc: PathBuf,
        #[arg(long)]
        report: PathBuf,
    },
    /// Run installed VS Code in disposable trusted and restricted profiles.
    CheckVscode {
        #[arg(long)]
        code: PathBuf,
        /// Editor application binary for the host (CLI remains responsible for installation).
        #[arg(long)]
        code_executable: Option<PathBuf>,
        #[arg(long)]
        oxideplc: PathBuf,
        /// Install and exercise a reviewed VSIX in disposable editor profiles.
        #[arg(long)]
        vsix: Option<PathBuf>,
        #[arg(long)]
        report: PathBuf,
    },
}

fn run() -> Result<()> {
    match Cli::parse().command {
        Task::RegistrySmoke {
            tools_root,
            report,
            staged,
        } => registry::run(&tools_root, &report, staged),
        Task::Homebrew { command } => homebrew::run(command),
        Task::Dist { command } => dist::run(command),
        Task::Benchmark { command } => benchmark::run(command),
        Task::CheckNativeIde {
            rust_analyzer,
            oxideplc,
            report,
        } => lsp::run(&rust_analyzer, &oxideplc, &report),
        Task::CheckVscode {
            code,
            code_executable,
            oxideplc,
            vsix,
            report,
        } => vscode::run(
            &code,
            code_executable.as_deref(),
            &oxideplc,
            vsix.as_deref(),
            &report,
        ),
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
