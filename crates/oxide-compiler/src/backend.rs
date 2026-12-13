//! Source-emission capabilities, separate from semantic IR and physical validation.
use crate::{Target, diagnostic::Diagnostic, ir::Module};

/// Additional mappings a backend can emit after common semantic validation.
/// A true flag would describe source generation only, never certified runtime support.
/// Caller-created values cannot enable features in check() or compile().
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// Target-specific retentive storage and startup mapping.
    pub retention: bool,
    /// Target-specific task and process-image bindings.
    pub cyclic_tasks: bool,
    /// Mapping of sampled logical timer recipes to target timers.
    pub timers: bool,
    /// Mapping of sampled logical counter recipes to target counters.
    pub counters: bool,
}
impl Target {
    /// Current source-emission support; neither CPU selection has a validated profile.
    pub const fn capabilities(self) -> Capabilities {
        match self {
            Self::S7_1200 | Self::S7_1500 | Self::IecSt => Capabilities {
                retention: false,
                cyclic_tasks: false,
                timers: false,
                counters: false,
            },
        }
    }
}

/// Validate only semantically checked modules; preserve stable diagnostic precedence.
pub(crate) fn validate(module: &Module, capabilities: Capabilities) -> Result<(), Diagnostic> {
    if !capabilities.retention
        && let Some(field) = module
            .blocks
            .iter()
            .flat_map(|b| &b.fields)
            .find(|f| f.retain)
    {
        return Err(Diagnostic {
            code: "OXIDE-E0016",
            location: field.location,
            message: "PLC retention is unsupported without a validated CPU/firmware/tool profile; analyze() supports native lifecycle modeling only".into(),
        });
    }
    if !capabilities.cyclic_tasks
        && let Some(task) = module.tasks.first()
    {
        return Err(Diagnostic {
            code: "OXIDE-E0017",
            location: task.location,
            message: "physical cyclic task scheduling/process-image bindings are unsupported; analyze() supports the host-driven scan model only".into(),
        });
    }
    if !capabilities.timers
        && let Some(timer) = module.timers.first()
    {
        return Err(Diagnostic {
            code: "OXIDE-E0018",
            location: timer.location,
            message: "physical IEC timer mapping is unsupported; analyze() supports explicit native/IR logical timers only".into(),
        });
    }
    if !capabilities.counters
        && let Some(counter) = module.counters.first()
    {
        return Err(Diagnostic {
            code: "OXIDE-E0019",
            location: counter.location,
            message: "physical IEC counter mapping is unsupported; analyze() supports explicit native/IR logical counters only".into(),
        });
    }
    Ok(())
}

/// Initial generic profile excludes every aggregate/state declaration, even unused.
pub(crate) fn validate_st_core(module: &Module) -> Result<(), Diagnostic> {
    let location = module
        .records
        .first()
        .map(|r| r.location)
        .or_else(|| module.enums.first().map(|e| e.location))
        .or_else(|| module.blocks.first().map(|b| b.location))
        .or_else(|| module.instances.first().map(|i| i.location))
        .or_else(|| {
            module.functions.iter().find_map(|f| {
                f.parameters
                    .iter()
                    .chain(&f.locals)
                    .find(|v| !matches!(v.ty, crate::ir::Type::Bool | crate::ir::Type::I16))
                    .map(|v| v.location)
            })
        });
    if let Some(location) = location {
        return Err(Diagnostic {
            code: "OXIDE-E0021",
            location,
            message: "iec-st (ST core v1) supports scalar functions only; records, arrays, enums, function blocks and instance storage are unsupported".into(),
        });
    }
    Ok(())
}
