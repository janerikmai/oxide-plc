# Cyclic tasks and process images

[Cyclic execution](cyclic-execution.md) implements a
single-task native/IR scan model. It does not configure a PLC or physical I/O.

The [real example](../examples/cyclic/controller.rs) declares CONTROL and an
unused UNBOUND instance, then binds only CONTROL to the SCAN task:

```rust
#[plc::task]
pub const SCAN: plc::Task =
    plc::Task::new(10, "CONTROL", &["Start", "Stop", "Value"], "Run");
```

The inputs map in order to update(start: bool, stop: bool, value: i16); Run is
the Boolean return. The period is a request in milliseconds, not a timer or
execution-time guarantee. Unknown roots, duplicate/case-conflicting channels,
input/output aliases, invalid arity, absolute addresses, extra tasks and unsupported
annotation arguments fail validation. Up to 32 copied scalar inputs; one scalar
output. No custom traits/functions execute during compiler analysis.

Native trusted harness code implements CyclicLogic separately from analyzed
source. It supplies the exact root identity/signature, invokes the real cycle,
and delegates startup to Lifecycle::apply_lifecycle. See the executable native
and IR adapters in [cyclic tests](../crates/oxideplc/tests/cyclic.rs). The corresponding
IR adapter uses the plan's resolved Instance ID; it does not choose by filename
or assume that the bound root is the first declared instance.

A native harness uses the adapter as follows (Adapter is the implementation
just described, not an automatically generated hardware binding):

```rust
use oxideplc::{LifecycleEvent, cyclic::{TaskRunner, ProcessImage, Scalar}};
let mut runner = TaskRunner::new(native::SCAN, adapter).unwrap();
let mut image = ProcessImage::default();
runner.startup(LifecycleEvent::ColdStart, &mut image).unwrap();
image.set_input("Start", Scalar::Bool(true)).unwrap();
image.set_input("Stop", Scalar::Bool(false)).unwrap();
image.set_input("Value", Scalar::I16(42)).unwrap();
let result = runner.scan(&mut image).unwrap();
assert_eq!(result, Scalar::Bool(true));
assert_eq!(image.published(), Some(("Run", Scalar::Bool(true))));
```

Each startup event clears pending inputs and publication, invokes the logical
lifecycle hook, then enables scanning on success. Each scan withholds old output,
samples all configured inputs once, executes one cycle and commits a checked
result. ProcessImage::sample also exposes the detached snapshot for host testing;
later set_input calls cannot modify its values. There is no physical I/O access.

A failed scan leaves no publication and stops the task. Fixing an input alone
cannot resume it: explicit successful startup and repopulation are required.
Missing/wrong-type input fails before compute. Failed compute or wrong output
also cannot publish. State writes already performed are not rolled back. A failed
startup remains stopped, with inputs/output invalidated. Cold recovery is an
explicit host choice, not an automatic fallback for failed warm restart.

Both target check/build selections reject task requests with OXIDE-E0017; use
analyze() for target-independent plan validation. Retentive source still encounters
the documented contract's unsupported-target gate. There is no SCL cyclic-task export or vendor
process-image mapping, and no override to imply one. Existing plain FB/DB modules
continue to emit their reviewed source snapshots.

One runner/image pair, one task per analyzed module, serial host calls. There is
no multi-task ordering, priority, interrupt/safety task, preemption, wall clock,
background loop, overrun/deadline promise or physical deployment. Withholding
in-memory output is not physical output deactivation or a safe machinery policy.
See [validation scope](testing.md) and [target limits](target-platforms.md).

The [timer adapters](timers.md) supply explicit logical timestamps during
compute. Requested task periods never advance timer state. A clock regression
returns no timer output; adapters map it into stopped/no-publication task behavior.
For multiple timers in a host scan, capture time once and pass that timestamp to
each intended observation. No automatic source-level timer wiring or wall clock.

The [counter adapters](counters.md) count only explicitly observed rising
edges, never requested periods or missed physical pulses. Unsupported controls
produce no counter output and map to stopped/no-publication task behavior. CV can
be committed as i16; no automatic source binding or high-speed counter is added.

The [source work limits](loops.md) cover analyzed scalar/cycle logic and
transitive helpers. They do not prove a task period or bound arbitrary trusted
adapter, startup, scheduler or I/O work. No physical scheduling gate is lifted.
