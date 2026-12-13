# Logical TON, TOF and TP timers

[Timers](timers.md) defines a tested,
sampled non-retentive subset, informed by Siemens timer descriptions. **Physical
PLC timer generation and IEC/safety certification are not supported.**

[Native recipe source](../examples/timers/basic.rs):

```rust
use oxideplc as plc;
#[plc::timer]
pub const ON_DELAY: plc::Timer = plc::Timer::ton(5);
#[plc::timer]
pub const OFF_DELAY: plc::Timer = plc::Timer::tof(5);
#[plc::timer]
pub const PULSE: plc::Timer = plc::Timer::tp(5);
```

| Mode | Input behavior | Completion / elapsed behavior |
| --- | --- | --- |
| TON | High starts on-delay, low cancels/resets | Q becomes high at PT; ET capped at PT |
| TOF | High sets Q, falling edge starts off-delay; high cancels delay | Q becomes low at PT; ET held until high |
| TP | Rising edge starts pulse; active pulse ignores input changes | Q drops at PT; ET resets when expired and IN low |

Only fixed positive literal presets 1..2147483647 ms; zero is explicitly rejected.
No dynamic PT, TONR, retained/resumed timers, embedded FB timer calls/fields,
LTIME, implicit casts or vendor reset variants. At most 16 timer declarations;
names and constructor paths follow the existing strict identifier/namespace rules.

Trusted native harness code (outside the compiler source-expression subset):

```rust
use oxideplc::LifecycleEvent;
let mut timer = native::ON_DELAY;
timer.startup(LifecycleEvent::ColdStart).unwrap();
assert_eq!(timer.step(true, 100).unwrap().q, false);
assert_eq!(timer.step(true, 104).unwrap().et_ms, 4);
assert_eq!(timer.step(true, 105).unwrap().q, true);
assert_eq!(timer.step(false, 106).unwrap().et_ms, 0);
```

Time is an explicit u64 logical millisecond timestamp, non-decreasing per epoch.
Equal stamps are accepted. No sleeping, host clock read or task-period accumulation.
Skipped scans/input edges are not reconstructed. At each observed sample, expire
before considering a new edge: TP can retrigger at an expiry-coincident rising
edge, while an earlier rise during an active pulse has no effect. This coincidence
rule is specified by the model and has not been validated on vendor hardware.

All three lifecycle events reset progress, edge history and the clock epoch; warm
restart does not retain/resume timing. An initially high input is a fresh observed
rise after startup. New instances require startup before stepping. Clock regression
returns an error without mutation/output; standalone retry may use non-decreasing
time, whereas a cyclic adapter faults the task and withholds publication until
explicit successful startup. Timer errors never silently reset state.

For IR, analyze() lowers the recipe to a typed TimerDeclaration. Construct
oxide_compiler::timers::TimerMachine from it, invoke its lifecycle startup, then
step with the same input/time sequence. The independent native/IR implementations
match [explicit reference traces](snapshots/timer-traces.txt) and exhaustive short
sequences. The [tests](../crates/oxideplc/tests/timers.rs) also show a trusted
CyclicLogic host adapter feeding timer Q into a process-image output. That adapter
supplies time explicitly; source declarations do not automatically wire timers to
FBs or tasks. ET is u32; existing scalar process images stay bool/i16 without casts.

Target check/build reject timer recipes with OXIDE-E0018 (earlier lifecycle/task
gates may fail first). There is no SCL timer implementation, physical I/O access
or hardware clock mapping. Before any such mapping, exact CPU/firmware/tool and
clock/update/restart behavior need separate authorized validation. No timing,
safe-state, power-loss, storage-layout or production-readiness guarantee.
