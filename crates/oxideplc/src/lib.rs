//! Trusted native annotations and explicit, in-memory lifecycle simulation.
//!
//! No scheduler, durable storage, hardware restart or power-loss guarantee.
//! Compiler analysis recognizes syntax without loading or expanding these macros.
pub mod counters;
pub use counters::Counter;
pub use oxideplc_macros::{counter, cycle, data_block, function_block, task, timer};
pub mod cyclic;
pub mod timers;
pub use cyclic::Task;
pub use timers::Timer;

/// Host-invoked logical events, serialized between cycles; not vendor CPU modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleEvent {
    /// Restore every field to its constructor value; discard any retained image.
    ColdStart,
    /// Preserve retain-marked fields in this object; initialize the others.
    WarmRestart,
    /// Explicit destructive reconstruction, including retained fields.
    Reinitialize,
}
/// Implemented by function_block; ordinary cycle calls never invoke these events.
pub trait Lifecycle {
    /// Apply the logical event to one object. The caller must discard prior outputs.
    fn apply_lifecycle(&mut self, event: LifecycleEvent);
}
