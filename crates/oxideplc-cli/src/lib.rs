//! Shared bounded file handling for the oxideplc executable and Cargo integration.
//! Cargo package: oxideplc-cli; Rust library: oxideplc_cli.
use oxide_compiler::{MAX_SOURCE_BYTES, Target};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

/// Render a caller-selected path without terminal controls or embedded layout.
pub fn display_path(path: &Path) -> String {
    oxide_compiler::diagnostic::escape_controls(&path.display().to_string())
}
/// Read a bounded regular .rs file; input symlinks/special files are rejected.
enum InputError {
    Operation(String),
    Oversized,
}
impl From<String> for InputError {
    fn from(s: String) -> Self {
        Self::Operation(s)
    }
}
impl From<&str> for InputError {
    fn from(s: &str) -> Self {
        Self::Operation(s.into())
    }
}
/// Original bounded read API, preserving text error context.
pub fn read_source(input: &Path) -> Result<String, String> {
    read_source_raw(input).map_err(|e| match e {
        InputError::Operation(s) => s,
        InputError::Oversized => format!(
            "error[OXIDE-E0001]: source exceeds the 256 KiB limit\n  --> {}:1:1",
            display_path(input)
        ),
    })
}
/// Bounded read with a typed source-limit diagnostic for machine consumers.
pub fn read_source_report(
    input: &Path,
    identity: &oxide_compiler::source_map::SourceIdentity,
) -> Result<String, FileError> {
    read_source_raw(input).map_err(|e| match e {
        InputError::Operation(s) => FileError::Operational(s),
        InputError::Oversized => FileError::Compiler(Box::new(CompilerFailure {
            diagnostic: oxide_compiler::diagnostic::Diagnostic {
                code: "OXIDE-E0001",
                location: oxide_compiler::diagnostic::Location { line: 1, column: 1 },
                message: "source exceeds the 256 KiB limit".into(),
            },
            identity: identity.clone(),
            source: String::new(),
        })),
    })
}
fn read_source_raw(input: &Path) -> Result<String, InputError> {
    if input.extension().is_none_or(|e| e != "rs") {
        return Err("input must have a .rs extension".into());
    }
    let shown = display_path(input);
    let metadata =
        fs::symlink_metadata(input).map_err(|e| format!("cannot read {}: {e}", shown))?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "input must be a regular file, not a symlink or special file: {}",
            shown
        )
        .into());
    }
    let file = File::open(input).map_err(|e| format!("cannot read {}: {e}", shown))?;
    if !file
        .metadata()
        .map_err(|e| format!("cannot inspect input: {e}"))?
        .is_file()
    {
        return Err("input must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take((MAX_SOURCE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read {}: {e}", shown))?;
    // Decide the byte limit before decoding: the extra byte can split a scalar.
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(InputError::Oversized);
    }
    String::from_utf8(bytes)
        .map_err(|e| InputError::Operation(format!("cannot read UTF-8 source: {e}")))
}
/// Exclusively create a new .scl file, cleaning up ordinary partial-write failures.
pub fn write_output(output: &Path, generated: &str) -> Result<(), String> {
    write_target_output(output, generated, Target::S7_1500)
}
/// Exclusively create a new source file with the selected target's extension.
pub fn write_target_output(output: &Path, generated: &str, target: Target) -> Result<(), String> {
    let shown = display_path(output);
    let extension = target.output_extension();
    if output.extension().is_none_or(|e| e != extension) {
        return Err(format!("output must have a .{extension} extension"));
    }
    // Exclusive creation refuses existing files, directories, symlinks and
    // input aliases. Validation finishes before any output is created.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|e| format!("cannot create {} (output must not exist): {e}", shown))?;
    if let Err(e) = file
        .write_all(generated.as_bytes())
        .and_then(|_| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(output);
        return Err(format!("cannot write {}: {e}", shown));
    }

    Ok(())
}
/// A compiler failure retains source only for explicitly selected text rendering.
pub struct CompilerFailure {
    pub diagnostic: oxide_compiler::diagnostic::Diagnostic,
    pub identity: oxide_compiler::source_map::SourceIdentity,
    pub source: String,
}
pub enum FileError {
    Compiler(Box<CompilerFailure>),
    Operational(String),
}
impl From<String> for FileError {
    fn from(s: String) -> Self {
        Self::Operational(s)
    }
}
impl From<&str> for FileError {
    fn from(s: &str) -> Self {
        Self::Operational(s.into())
    }
}
impl FileError {
    pub fn render(&self, json: bool) -> String {
        match self {
            Self::Compiler(f) if json => f.diagnostic.json(&f.identity),
            Self::Compiler(f) => f.diagnostic.render(&f.identity.path, &f.source),
            Self::Operational(_) if json => oxide_compiler::source_map::operational_json(),
            Self::Operational(s) => s.clone(),
        }
    }
}
/// Compile once with the caller-selected identity; structured errors never embed excerpts.
pub fn compile_report(
    source: &str,
    target: Target,
    identity: &oxide_compiler::source_map::SourceIdentity,
    mapped: bool,
) -> Result<oxide_compiler::source_map::Compilation, FileError> {
    let result = if mapped {
        oxide_compiler::compile_with_map(source, target)
    } else {
        oxide_compiler::compile(source, target).map(|code| {
            oxide_compiler::source_map::Compilation {
                code,
                mappings: vec![],
            }
        })
    };
    result.map_err(|diagnostic| {
        FileError::Compiler(Box::new(CompilerFailure {
            diagnostic,
            identity: identity.clone(),
            source: source.into(),
        }))
    })
}
/// Detailed file pipeline for explicit machine-readable reports.
pub fn run_file_report(
    input: &Path,
    target: Target,
    output: Option<&Path>,
    identity: &oxide_compiler::source_map::SourceIdentity,
    mapped: bool,
) -> Result<Option<oxide_compiler::source_map::Compilation>, FileError> {
    let source = read_source_report(input, identity)?;
    if let Some(output) = output {
        let generated = compile_report(&source, target, identity, mapped)?;
        write_target_output(output, &generated.code, target)?;
        Ok(Some(generated))
    } else {
        oxide_compiler::check(&source, target).map_err(|diagnostic| {
            FileError::Compiler(Box::new(CompilerFailure {
                diagnostic,
                identity: identity.clone(),
                source,
            }))
        })?;
        Ok(None)
    }
}
/// Original text API remains available without requesting source metadata.
pub fn run_file(input: &Path, target: Target, output: Option<&Path>) -> Result<(), String> {
    let identity = oxide_compiler::source_map::SourceIdentity {
        package: None,
        path: input.to_string_lossy().into_owned(),
    };
    run_file_report(input, target, output, &identity, false)
        .map(|_| ())
        .map_err(|e| e.render(false))
}

/// Write one report without panicking on a closed consumer pipe.
pub fn finish(report: Result<String, FileError>, json: bool) -> std::process::ExitCode {
    use std::io::Write;
    let error = match report {
        Ok(text) => {
            if writeln!(std::io::stdout().lock(), "{text}").is_ok() {
                return std::process::ExitCode::SUCCESS;
            }
            FileError::Operational("cannot write report to stdout".into())
        }
        Err(error) => error,
    };
    let _ = writeln!(
        std::io::stderr().lock(),
        "{}",
        oxide_compiler::diagnostic::terminal_text(&error.render(json))
    );
    std::process::ExitCode::FAILURE
}
