# Safety

OxidePLC is experimental software. Generated SCL requires independent review and
validation before use on physical machinery. Initial hardware work must use an
isolated and appropriately protected test environment. No automatic PLC deployment
is implemented or authorized.

There is no safety certification, SIL/IEC 61508/IEC 62061 compliance claim,
certified Siemens compatibility or demonstrated production readiness. F-CPU
programming and safety functions are excluded. Software tests cannot replace
engineering risk assessment or validation of a complete control system.

No execution-time guarantee is made. Ordinary Rust locals do not imply PLC
persistence. Physical cyclic scheduling, process images, startup/warm/cold restarts, durable
retentive memory, vendor PLC function-block execution and vendor timers/counters
remain unsupported. Working logical native/IR models are described below.
Native Rust instances, stateful IR test execution and experimental definition-only
FB/DB output now exist; vendor validation does not. Explicit DB initial values
do not establish when a CPU applies them or how retention is configured.

The accepted [Native annotations](annotations.md)
distinguishes logical between-call state from power-cycle retention. A literal
initial vector describes a fresh native/IR test instance, not a CPU download or
restart guarantee. Physical restart/retain mappings, shared or concurrent instance access,
implicit physical addresses and F-CPU use are excluded. External calls define no
PLC scheduler, process image or deadline. These design rules do not change the
PLC execution/retention status above or authorize deployment.

Local Copy aggregates now have depth/leaf/logical-width bounds under
[Language subset](language-subset.md). They provide no
physical allocation/packing/ABI guarantee. Aggregate FB persistence, addresses,
retention, I/O and timing policies are not inferred. Vendor UDT layout/copy behavior
remains unverified; source snapshots are not physical memory validation.

Fixed arrays use [Language subset](language-subset.md),
with zero/oversized/unproved accesses rejected before output. No unchecked access,
wrapping index or hidden PLC panic fallback is generated. Scalar array/record
leaf bounds remain logical limits, not physical memory or execution-time claims.

## unit enums and transitions

[Language subset](language-subset.md) implements
1..32 payload-free variants with built-in Clone/Copy/PartialEq/Eq derives,
qualified variant values, nominal copies/assignments and exhaustive value matches.
Enum values may be locals or direct FB state; interfaces stay bool/i16 and
record/array enum members remain rejected. No payloads, explicit discriminants,
casts, integer conversion, ordering, guards, wildcard/or/binding patterns or
implicit transitions are accepted. Match scrutinees evaluate once and only the
selected arm runs. Explicit same-enum assignments define transitions.

SCL maps declaration-order tags 0..N-1 to Int, with mapping comments and complete
initialization. This is not a Rust ABI or physical PLC layout guarantee. FBs with
enum state expose `enum_valid`: FALSE plus early RETURN for any invalid stored
tag, holding prior state/result; TRUE before a valid cycle executes. Callers must
check it each invocation. Holding outputs is not a safe-state policy or recovery.
See the [controller example](../examples/enums/controller.rs),
[generated snapshot](snapshots/enums.scl) and [validation scope](testing.md).

The compiler bounds const-length record specialization to eight concrete pairs per
module, lengths 1..32 and existing logical layout/source limits. No constant
evaluator, trait solver, input execution or physical allocation/timing claim.
The [validation scope](testing.md) is compiler evidence, not machinery
authorization or safety certification.

## logical lifecycle and retention intent

[Lifecycle](lifecycle.md) and the
[lifecycle guide](lifecycle.md) define working native/IR ColdStart, WarmRestart
and Reinitialize events. Bare retain markers on scalar/unit-enum FB fields
preserve those values only across a logical warm restart; unmarked fields reset.
Cold/reset initialize every field. Cycles remain explicit and events affect one
instance, serialized between calls. Hosts must discard prior results after events.

The native function_block macro now consumes retain markers and implements the
Lifecycle trait using the required new() constructor; cycle/data_block stay
identity annotations. `analyze` supports target-independent retention modeling;
target `check`/`compile` reject retained fields with OXIDE-E0016 for both families.
Invalid warm images fail before mutation. No durable storage, physical startup,
retention profile, automatic fallback, output actuation or safety claim. Earlier
non-retentive source output is unchanged and implies no CPU lifecycle guarantee.

## cyclic task and process-image model

[Cyclic execution](cyclic-execution.md) adds one explicit
Task constant bound to an existing root/cycle, up to 32 positional scalar input
channels and one result channel. Period 1..60000 ms is requested metadata, never a
timing guarantee. Reject duplicate/case-conflicting bindings, input/output aliases,
unknown roots, absolute addresses and multiple-task/interrupt/safety scheduling.
The task annotation is an identity marker; constructor syntax is checked statically.

The working host-driven TaskRunner requires explicit lifecycle startup, clears
pending input/publication on startup, samples all inputs into detached values,
computes once and publishes only a checked result. Any scan failure withholds
output and stops the task until successful startup. State writes are not rolled
back. Host adapters and in-memory images are separate from physical I/O bindings.
Target-independent analyze accepts these plans; target check/build reject them
with OXIDE-E0017. Retention gates remain in force. No clock, scheduler, physical
startup/I/O, vendor task export or safe-output policy is implied. See the
[guide](cyclic-execution.md), [native source](../examples/cyclic/controller.rs),
[plan snapshot](snapshots/cyclic-plan.txt) and [validation scope](testing.md).

## sampled timers

[Timers](timers.md) adds fixed positive
TON/TOF/TP recipes and working independent native/IR state machines. Presets are
literal 1..2147483647 ms; zero, dynamic PT, retentive/resumed variants and embedded
FB timer fields/calls remain rejected. At most 16 declarations; all names/paths
are checked without input execution. Standard native timer constants lower to
typed timer declarations, with explicit phase/edge/epoch state in the IR model.

Caller-supplied non-decreasing u64 logical milliseconds drive observations; no wall
clock or configured-period accumulation. Q/ET update only on step. Expiry precedes
new sampled edges; no intermediate edge is reconstructed. All startup events
reset non-retentive progress/history. Backward time fails without mutation/output;
elapsed clamps before conversion and timestamp addition/wrap is avoided. Native
host adapters may wire Q into cyclic images explicitly; no automatic source wiring
or new scalar TIME interfaces. Target check/build reject timer intent (E0018,
unless an earlier gate applies). See [guide](timers.md),
[recipes](../examples/timers/basic.rs), [trace snapshot](snapshots/timer-traces.txt)
and [validation scope](testing.md). No physical timer or certification claim.

## sampled counters

[Counters](counters.md) adds fixed i16
CTU/CTD/CTUD recipes and working independent native/IR machines. Presets cover
-32768..32767, including zero/negative. Observe each input's rising edge using
owned per-instance state; held inputs do not repeatedly count. Reset overrides
load; load overrides count; simultaneous new up/down edges cancel. All successful
samples consume edge levels, including while inhibited. Unsupported controls fail
without mutation/output. CV holds at i16 limits, never wraps; ordinary arithmetic
proof rules remain unchanged. QU=(CV>=PV), QD=(CV<=0), with standard per-mode mapping.

All startup events clear CV and edge memory without loading PV or retaining
progress. At most 16 declarations; shared timer/counter recipe-shape validation
never executes input. Native adapters can explicitly commit CV/predicates through
cyclic images. Embedded source counter fields/calls, dynamic PV, other widths,
retention/high-speed/vendor variants and physical exports remain rejected. Both
target check/build paths refuse counter intent with E0019 unless an earlier gate
applies. See [guide](counters.md), [recipes](../examples/counters/basic.rs),
[CV/QU/QD snapshot](snapshots/counter-traces.txt) and [validation scope](testing.md).
No physical edge-rate, restart, storage or certification guarantee.

## static repeats and work constraints

[Bounded repeats](loops.md) adds only
`for _ in 0..N`, literal N=0..32 (unsuffixed/usize), at most two lexical levels.
Bodies are fully checked even at zero trips; locals initialize per visit and
mutation/copy/evaluation order is preserved. No iterator value, dynamic/inclusive
or nonzero-start range, labels, break/continue, direct return, while/loop or
recursion. Existing arithmetic proofs and literal array indices remain unchanged.

Typed Repeat bodies are checked once, then fully expanded for SCL using existing
statements. All entries, including unused ones, pass conservative logical limits:
256 expanded iterations, 128 transitive calls, 8192 aggregate cells, 4096 steps,
depth 16, plus 8192 module local-emission units. Count both branches and complete
call multiplicity with checked arithmetic before emission. Module.execution
reports accepted per-entry bounds. These are not timing/byte/physical-stack/WCET
proofs and do not include arbitrary trusted host work. See [guide](loops.md),
[native fixture](../examples/loops/repeats.rs), [SCL](snapshots/loops.scl),
[cost snapshot](snapshots/execution-bounds.txt) and [validation scope](testing.md).
The [validation scope](testing.md); physical
lifecycle/task/I/O/timer/counter gates and separate validation blockers remain.
