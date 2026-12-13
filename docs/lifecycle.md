# Startup, restart and retention

[Lifecycle](lifecycle.md) defines a
working native/IR model. **Physical PLC lifecycle and retention are unsupported.**

Use the [retained-state example](../examples/lifecycle/retained.rs). A bare
`#[plc::retain]` on a private FB field requests preservation across a logical warm
restart. Bool, i16 and supported unit enums are accepted for native modeling;
ordinary fields still persist between cycle calls but reset at every modeled
startup. Every field has an explicit constructor value.

| Operation | Ordinary fields | Retain-marked fields |
| --- | --- | --- |
| ColdStart / fresh object | Initialize | Initialize |
| WarmRestart on existing valid object | Initialize | Preserve |
| Reinitialize | Initialize | Initialize |
| Cycle | Execute source assignments | Execute source assignments |

Explicit trusted native harness code (outside the compiler source subset):

```rust
use oxideplc::{Lifecycle, LifecycleEvent};
let mut memory = native::MEMORY_A;
memory.update(123, true);
memory.apply_lifecycle(LifecycleEvent::WarmRestart);
// saved=123, phase=Active, armed=true, transient=false; no cycle ran.
// Discard earlier results, apply application restart policy, supply fresh inputs.
let result = memory.update(0, false);
```

The native function_block annotation now generates the Lifecycle implementation
and consumes retain helper attributes. It preserves fields/layout and does not
schedule or automatically invoke events. It uses the required new() constructor;
standalone native types without that constructor no longer compile. Only the
standard oxideplc dependency name (optionally imported as plc) is supported.

For target-independent inspection use `oxide_compiler::analyze(source)`; for IR
modeling use `oxide_compiler::lifecycle::{LifecycleEvent, apply_event}` with a typed
state vector and the analyzed block/enums. Warm validation is complete before
writes: bad retained types/tags or image shape fail without partial changes.
Cold/reset discard current values, including corrupt enum tags, with valid
constructor metadata. They are never selected automatically after an error.

`analyze` success is **not** target validation. Both `oxideplc check` and `build`
(and Cargo delegation) reject retentive source with OXIDE-E0016. No output file
is created, no RETAIN configuration/startup OB is generated, and no deployment
exists. Removing the marker changes semantics; it is not a retention workaround.
Previously accepted non-retentive source keeps its generated output, with no
new CPU-startup guarantee. Other startup/retention attributes remain rejected.

All events apply to one object between serial cycles. They invalidate prior
results by contract; callers must stop consuming earlier values until a new cycle
has run. No physical output is reset by this API. A retained armed/running state
requires application restart interlocks. There is no durable storage, external
image restoration, crash/power-loss guarantee, image migration or hardware mode
mapping. Reconstructing from a root const always initializes every field.

The [validation scope](testing.md) covers cold/warm/reset, two roots,
all-retained/no-retained blocks, corruption and invalid declarations. The
[target matrix](target-platforms.md) records unsupported physical guarantees;
future evidence must identify exact CPU, firmware, tool and DB/startup settings.

The compiler binds these explicit events to one host-driven task startup hook.
Task startup clears pending inputs and publication, invokes this lifecycle model,
and enables scans only on success. Inputs must then be repopulated. See the
[cyclic execution contract](cyclic-execution.md); it adds no physical mode mapping.

The [logical timers](timers.md) require startup and reset on all three
events, including warm restart. Timer progress, previous input and epoch are
never retained/resumed. An initially high input is a fresh observed edge after
startup; this is not physical restart authorization or a safe-output guarantee.

The [logical counters](counters.md) reset CV=0 and previous CU/CD=false on
all events, including warm restart. Startup never loads PV implicitly. A high
count input on the first observation is a fresh edge; no retained resume or
physical restart policy is implied. Other instances keep their own edge state.
