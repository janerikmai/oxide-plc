# Explicit instance data blocks

The compiler completes root recipe emission for the scalar state contract in
[Native annotations](annotations.md). This is
experimental source generation, not a validated PLC application or deployment.

## Declaration and generated storage

```rust
#[oxideplc::data_block]
pub const MOTOR_A: Motor = Motor::new();
#[oxideplc::data_block]
pub const MOTOR_B: Motor = Motor::new();
```

Each declaration has its own typed InstanceId and produces one symbolic DB named
`ox_` plus the original identifier. Both DBs refer to the same `ox_Motor` FB
definition while owning distinct state storage. Definitions precede all DBs;
roots retain their source declaration order, even when a root precedes its type
in Rust. No numeric DB address or global singleton registry is inferred.

The emitter writes each field's validated literal value in the DB assignment
section in field declaration order. It uses the same literal formatter as the
FB defaults. All user state fields are explicit, including false, nonzero and
negative i16 values; no missing initializer is replaced by zero. Inputs and the
scalar result are not constructor fields: the caller supplies every input on
each call, and a result is meaningful after that call returns. Per-call locals
are VAR_TEMP in the FB, never persistent DB fields or DB initializers.

See the exact snapshots: [motor](snapshots/motor_fb_db.scl),
[flow](snapshots/flow_fb_db.scl), and [forward/mixed-type instances](snapshots/instances_fb_db.scl).
The new DB form is an FB reference, not a separately invented STRUCT layout.

```sh
cargo run -p oxideplc-cli -- build examples/state/motor.rs --target s7-1500 --output build/motor.scl
```

The parent directory must exist and output must be new. Full scalar + FB + root
modules can now build; the staged OXIDE-E0012 root-storage rejection is removed.
Unsupported/invalid input still fails validation before output creation. No root
recipe is silently discarded. Definition-only builds continue to work unchanged.

## Native counterpart and ownership

A const is an immutable initializer recipe, not mutable storage. Trusted native
code binds `let mut a = MOTOR_A; let mut b = MOTOR_B;` for the two declared
logical roots. Each fresh object gets the complete constructor vector. A move
preserves that object; fresh construction replaces only the selected object.
Skipped instances keep their state and programmed resets are ordinary cycle
transitions. No implicit whole-system reset occurs.

[Native/IR tests](../crates/oxideplc/tests/data_blocks.rs) drive equivalent copied
inputs through real annotated Rust and the test interpreter, comparing every
instance's full state. The mixed-type fixture has a forward Sensor root plus
two Drive roots, true/false state and i16 MIN/MAX initial values. FB/DB linkage,
root naming/order and every emitted state initializer are checked independently
against the validated IR and exact snapshots on both target selections.

Unknown types/constructors, arguments, case-colliding/duplicate roots, incompatible
initializers, missing fields, address/path options and retention requests remain
errors. Only flat bool/i16 FB instance recipes are accepted: no general shared
DB schema, absolute memory layout, nested aggregates, references or new APIs.

## Evidence and unverified assumptions

Siemens' [start-value documentation](https://docs.tia.siemens.cloud/r/en-us/v21/programming-data-blocks/defining-start-values/basic-information-on-start-values)
distinguishes FB defaults and instance-specific start values. The official
[STEP 7 source-file manual](https://cache.industry.siemens.com/dl/files/825/109751825/att_933142/v1/STEP_7_-_Programming_with_STEP_7.pdf)
(section 13.3.2) describes DBs with an associated FB. These guide the candidate
symbolic DB reference and initial-value assignment form; they do not prove this
external SCL imports or executes on S7-1200/1500.

DB headers/version/FB reference ordering, symbolic linkage, assignment syntax,
optimized access/layout and when the CPU applies start values remain unverified
in TIA/PLCSIM/hardware. No RETAIN/NON_RETAIN policy, startup/restart/download
behavior, fixed address, scheduler, physical I/O, deadline or safety guarantee is
added. Lack of a retention directive is not a promise about CPU configuration.
See [validation scope](testing.md) and the unchanged vendor evidence
levels in the [target matrix](target-platforms.md).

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

The compiler's [task model](cyclic-execution.md) resolves an exact root name to its
typed Instance ID, including non-first roots. Only that root executes; unbound
instances are untouched. It creates no physical task, DB address or I/O binding.
