# Function blocks and isolated state

The compiler implements definition-only experimental FB emission and test-only
native/IR state execution under [Native annotations](annotations.md).
Package version remains 1.0.0-alpha.2; no vendor compatibility is established.

## Build a reusable definition

```sh
cargo run -p oxideplc-cli -- build examples/state/motor_definition.rs --target s7-1500 --output build/motor_fb.scl
```

The output path must be new and its parent directory must exist. The
[exact generated motor FB](snapshots/motor_fb.scl) has copied scalar inputs, one
scalar `result` output and ordered state fields with literal initial values.
The [flow snapshot](snapshots/flow_fb.scl) also shows scalar helpers, per-call
locals and explicitly lowered short-circuit/argument evaluation.

| Semantic storage | Candidate SCL spelling | Lifetime/meaning |
| --- | --- | --- |
| bool/i16 state field | `s0`, `s1`, ... in `VAR`, with literal initial value | Owned by each logical instance between calls |
| Copied cycle input | `v0`, `v1`, ... in `VAR_INPUT` | External caller must supply every input on each call |
| Source local / compiler temporary | Numeric `vN` in `VAR_TEMP` | Initialized on its source path each invocation |
| Cycle scalar return | `result` in `VAR_OUTPUT` | Assigned before every RETURN; meaningful as this call's result after invocation |
| Reusable FB symbol | Quoted `ox_` plus block name | One definition, not an allocated instance |

State writes happen immediately in source order. A skipped call leaves that
instance unchanged; an early return keeps preceding writes and skips later ones.
Locals are separate from state, including numeric IDs that happen to match.
SCL state and input/temporary/output namespaces are distinct. A field named
`result` still receives an `sN` name. The compiler does not generate per-call
state reinitialization, reset wrappers, shared globals or a scheduler.

Definitions with no root recipes can be emitted. The compiler also emits
[explicit root instance DBs](data-blocks.md) for complete annotated modules.
Every recipe has separate linked storage and complete literal state initialization;
no declaration is silently dropped. This adds storage declarations, not a
scheduler, call entrypoint or automatic deployment.

## Native/IR evidence

A test-only interpreter executes validated scalar/control/state IR with checked
arithmetic, fresh local frames, and separate vectors indexed by InstanceId.
It is not a public runtime or a compiler execution path. Real annotated native
fixtures and their IR receive identical copied inputs; tests compare the scalar
result and every field of every instance after every call, including skipped
instances. Reconstructing one test object restores its complete literal initial
vector without changing another instance. It is not a PLC restart operation.

The motor test covers every i16 value, alternating two instances, with stop/start
and early return, on both target selections. Flow/order tests cover negative
initialization, i16 outputs/boundaries, short-circuit effects, eager reads before
RHS field writes, left-to-right helper arguments, repeated calls and fresh locals.
Snapshots cover Bool and Int output, static and temporary storage, helper calls,
branches and return assignment. Existing invalid reference/aliasing checks remain;
definition-only invalid input also fails before emission.

## Vendor assumptions and safety

Siemens' [current FB-call documentation](https://docs.tia.siemens.cloud/r/en-us/v21/creating-scl-programs/entering-scl-instructions/insert-block-calls-in-scl/basic-information-on-the-block-call-in-scl/calling-function-blocks)
describes instance DB storage and output parameters. The
[legacy S7-SCL manual, section 6.4](https://support.industry.siemens.com/cs/attachments/5581793/SCL_e.pdf)
provides background for FUNCTION_BLOCK/VAR/VAR_OUTPUT source sections; it targets
S7-300/400 and is not validation for the selected S7-1200/1500 families.

The generated external-source headers, VAR static initialization, output syntax,
RETURN behavior, helper import/call ordering and exact typed expressions remain
**unverified in TIA/PLCSIM/hardware**. A declared initial value describes fresh
logical test state; when a physical CPU applies it is an unresolved lifecycle
question. No download/startup/restart/retention, physical I/O, timing, safety or
production guarantee is implied. See [target matrix](target-platforms.md) and
[validation scope](testing.md). All vendor levels remain UNTESTED.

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

The compiler can bind one logical task to a declared root and this FB's cycle. Input
channels follow parameter order; one result is published after successful compute.
[Native/IR task execution](cyclic-execution.md) requires explicit startup. Target
check/build refuse task intent; plain FB/DB output is unchanged.
