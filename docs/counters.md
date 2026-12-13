# Logical CTU, CTD and CTUD counters

[Counters](counters.md) defines a tested,
sampled signed-16 model informed by Siemens counter descriptions. Physical PLC
counter generation and IEC/safety certification remain unsupported.

[Native recipe source](../examples/counters/basic.rs):

```rust
use oxideplc as plc;
#[plc::counter]
pub const UP: plc::Counter = plc::Counter::ctu(2);
#[plc::counter]
pub const DOWN: plc::Counter = plc::Counter::ctd(2);
#[plc::counter]
pub const UP_DOWN: plc::Counter = plc::Counter::ctud(2);
```

| Mode | Control priority | Count/output |
| --- | --- | --- |
| CTU | R before CU edge | Increment on CU rising edge; standard Q is qu |
| CTD | LD before CD edge | Decrement on CD rising edge; standard Q is qd |
| CTUD | R before LD before edges | New CU/CD edges cancel each other; otherwise count the new edge |

CV and the fixed PV use the full i16 range. CTU counts beyond PV up to 32767;
CTD counts below zero down to -32768. Limits hold rather than wrap. Common result
fields are cv, qu=(CV>=PV) and qd=(CV<=0), including after load/reset. Zero and
negative PV are valid; consequently both predicates can be true. Different
integer widths, dynamic PV and retentive/high-speed/vendor-specific counters are
excluded. At most 16 declarations; no embedded source FB counter calls/fields or
automatic binding to source tasks. Existing scalar arithmetic rules are unchanged.

Trusted native harness code (outside the compiler source-expression subset):

```rust
use oxideplc::{LifecycleEvent, counters::CounterInputs};
let mut counter = native::UP;
counter.startup(LifecycleEvent::ColdStart);
let high = CounterInputs { cu: true, ..Default::default() };
assert_eq!(counter.step(high).unwrap().cv, 1);
assert_eq!(counter.step(high).unwrap().cv, 1); // held, no new edge
counter.step(CounterInputs::default()).unwrap();
let result = counter.step(high).unwrap();
assert_eq!((result.cv, result.qu), (2, true));
```

R and LD are level controls: every high sample resets/loads. In CTUD reset wins
when both are high. Successful reset/load samples still consume the observed
count levels, so releasing control while an input stays high does not count.
CTU rejects asserted CD/LD; CTD rejects asserted CU/R. Invalid controls fail without
state/output or edge-history changes. Simultaneous *rising edges* cancel; a new
down edge with up held high still decrements.

All three logical startup events clear CV and edge history and require no retained
image. CTD starts at zero until explicitly loaded, not automatically at PV. High
input at the first successful post-startup sample is an observed rise. Separate
instances share no edge memory. Missed input pulses are not reconstructed, and
configured task periods do not advance a counter or establish its maximum rate.

For IR, analyze() lowers the recipe into CounterDeclaration. Create
oxide_compiler::counters::CounterMachine, invoke its lifecycle startup, then step
with the same controls. Independent native/IR algorithms match
[explicit CV/QU/QD traces](snapshots/counter-traces.txt), exhaustive short control
sequences and numeric boundaries. The [tests](../crates/oxideplc/tests/counters.rs)
also demonstrate explicit host CyclicLogic adapters committing CV as scalar i16;
unsupported controls fault the task with no publication. There is no physical I/O.

Both target check/build paths refuse counter recipes with OXIDE-E0019 (earlier
gates may fail first). No IEC_COUNTER storage or physical restart/edge policy is
inferred. Exact CPU/firmware/tool and authorized simulation/bench evidence are
needed before such export. Counters do not provide a safe-state or restart policy.
