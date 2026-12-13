//! Logical in-memory lifecycle transitions; no target or durable storage service.
use crate::ir::{Enumeration, FunctionBlock, InitialValue, Type};

/// These model events do not identify a vendor hardware restart mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleEvent {
    ColdStart,
    WarmRestart,
    Reinitialize,
}
fn valid(value: InitialValue, ty: Type, enums: &[Enumeration]) -> bool {
    match (value, ty) {
        (InitialValue::Bool(_), Type::Bool) | (InitialValue::Integer(_), Type::I16) => true,
        (
            InitialValue::Enum {
                enumeration,
                variant,
            },
            Type::Enum(id),
        ) => enumeration == id && enums.get(id).is_some_and(|e| variant < e.variants.len()),
        _ => false,
    }
}
/// Apply one event atomically to the logical state vector, checking before writes.
/// Warm restart requires a valid current image for every retained field. Cold
/// start/reinitialization discard it. Prior outputs must not be used after events.
/// Errors leave all values unchanged. No I/O, persistence or cycle code executes.
pub fn apply_event(
    block: &FunctionBlock,
    enums: &[Enumeration],
    state: &mut [InitialValue],
    event: LifecycleEvent,
) -> Result<(), &'static str> {
    if state.len() != block.fields.len() {
        return Err("state image length does not match block");
    }
    for (id, (field, value)) in block.fields.iter().zip(state.iter()).enumerate() {
        if field.id != id || !valid(field.initial, field.ty, enums) {
            return Err("invalid block initialization metadata");
        }
        if event == LifecycleEvent::WarmRestart && field.retain && !valid(*value, field.ty, enums) {
            return Err("invalid retained state; restart refused");
        }
    }
    for (field, value) in block.fields.iter().zip(state.iter_mut()) {
        if event != LifecycleEvent::WarmRestart || !field.retain {
            *value = field.initial;
        }
    }
    Ok(())
}
