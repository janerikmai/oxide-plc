//! Experimental Rust-subset to Siemens SCL compiler. Input is parsed, never executed.
pub mod backend;
pub mod counters;
pub mod diagnostic;
pub mod execution;
mod frontend;
pub mod ir;
pub mod lifecycle;
mod scl;
pub mod source_map;
mod st;
pub mod timers;

use diagnostic::Diagnostic;

/// Selected source profile; no selection implies vendor or hardware validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    S7_1200,
    S7_1500,
    /// OxidePLC ST core v1: generic scalar Structured Text source.
    IecSt,
}

/// Maximum source size accepted by the library and CLI.
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;

/// Parse and validate a source module without executing Rust or invoking Cargo.
pub fn check(source: &str, target: Target) -> Result<ir::Module, Diagnostic> {
    let module = analyze(source)?;
    backend::validate(&module, target.capabilities())?;
    if target == Target::IecSt {
        backend::validate_st_core(&module)?;
    }
    Ok(module)
}

/// Target-independent semantic analysis, including native-only retention intent.
/// Success does not establish support by any PLC target. Input is never executed.
pub fn analyze(source: &str) -> Result<ir::Module, Diagnostic> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(Diagnostic::new(
            "OXIDE-E0001",
            proc_macro2::Span::call_site(),
            "source exceeds the 256 KiB limit",
        ));
    }
    lower_on_host(source)
}

// The browser host runs this compiler in a Web Worker with an explicit WASM
// stack reservation. wasm32-unknown-unknown does not provide Rust threads.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn lower_on_host(source: &str) -> Result<ir::Module, Diagnostic> {
    frontend::lower(source)
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn lower_on_host(source: &str) -> Result<ir::Module, Diagnostic> {
    // syn's recursive AST parser exceeds Windows' default main-thread stack even
    // within our source budgets. Give every caller the same bounded worker stack.
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("oxide-check".into())
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, || frontend::lower(source))
            .map_err(|e| {
                Diagnostic::new(
                    "OXIDE-E0011",
                    proc_macro2::Span::call_site(),
                    format!("cannot start compiler worker: {e}"),
                )
            })?;
        worker.join().map_err(|_| {
            Diagnostic::new(
                "OXIDE-E0011",
                proc_macro2::Span::call_site(),
                "compiler worker panicked; please report this compiler failure",
            )
        })?
    })
}

/// Validate all input before generating deterministic source for the selected profile.
pub fn compile(source: &str, target: Target) -> Result<String, Diagnostic> {
    Ok(emit(source, target, false)?.code)
}
/// Compile with explicit statement provenance; no input is executed.
pub fn compile_with_map(
    source: &str,
    target: Target,
) -> Result<source_map::Compilation, Diagnostic> {
    emit(source, target, true)
}
fn emit(source: &str, target: Target, mapped: bool) -> Result<source_map::Compilation, Diagnostic> {
    let module = check(source, target)?;
    Ok(match target {
        Target::S7_1200 | Target::S7_1500 => scl::emit(&module, mapped),
        Target::IecSt => st::emit(&module, mapped),
    })
}

impl Target {
    pub const fn name(self) -> &'static str {
        match self {
            Self::S7_1200 => "s7-1200",
            Self::S7_1500 => "s7-1500",
            Self::IecSt => "iec-st",
        }
    }
    /// Required output extension for this source profile.
    pub const fn output_extension(self) -> &'static str {
        match self {
            Self::S7_1200 | Self::S7_1500 => "scl",
            Self::IecSt => "st",
        }
    }
}
