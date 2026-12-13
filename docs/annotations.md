# Native annotations and static state checking

Native annotations support the documented state/cycle/instance forms. Compiler
analysis recognizes their syntax statically and never loads native macros. Native
Cargo builds execute trusted support macros separately.

## API

Use `#[oxideplc::function_block]`, `#[oxideplc::cycle]` and
`#[oxideplc::data_block]`, or exactly `use oxideplc as plc;` with the `plc::`
spellings. No annotation arguments or additional aliases/attributes are accepted.
The [motor fixture](../examples/state/motor.rs) is a complete source example:

- `function_block`: one nonempty named-field struct, private bool/i16 fields only.
- One plain inherent impl: a `const fn new() -> Self` containing only a complete
  literal `Self { ... }` initializer, and one annotated cycle method.
- `cycle`: `fn NAME(&mut self, scalar_inputs...) -> bool/i16`, with immutable
  by-value inputs. Only direct `self.field` reads/writes; existing scalar locals,
  branches, helpers and provably safe arithmetic are allowed. Field reads use the
  full scalar range. Inputs/locals cannot shadow field names.
- `data_block`: a typed const recipe `const A: Motor = Motor::new();`. Each
  declaration gets a separate logical instance identity. Native code explicitly
  binds `let mut a = A;` once for a matching trace; const evaluation itself does
  not create a mutable singleton. Fresh evaluation constructs a fresh object.

Bare/public visibility follows the documented contract; fields stay private. Raw identifiers,
unknown fields/blocks, bool/i16 type-name shadowing, duplicate or case-colliding
top-level names, unsupported
references, generic/trait impls, other methods, constructor calls inside cycles,
restart/retain/storage/path options and arbitrary macros are errors. There is no
scheduler, retention, shared-state API, implicit reset or hardware access.

## Native builds and compiler checks

Trusted native Cargo projects use a local path dependency on `crates/oxideplc`.
The reexports invoke real procedural macros that preserve items unchanged after
local shape validation. Rust performs ordinary native type checking. Macros do
not provide complete PLC validation; native Rust outside the compiler subset may
still compile. Run `oxideplc check` separately. Native Cargo executes trusted build
code and must not be used by the compiler to analyze untrusted input.

```sh
cargo test -p oxideplc --locked
cargo run -p oxideplc-cli -- check examples/state/motor.rs --target s7-1500
```

The native fixture's explicit `new()` intentionally has no generated Default;
its test module scopes a Clippy `new_without_default` allowance with that reason.
All other applicable workspace lints remain enabled. The native trace checks
independent instances, full field states, early-return effects and moves/fresh
construction. These are native tests, not PLC retention/restart evidence.

`oxideplc check` parses and validates declarations, constructors, cycle bodies,
types, arithmetic and linkage into complete typed state IR. It never imports
support crates, expands annotations/macros, executes source, runs Cargo or reads
paths found in source. Both definition-only sources and modules with root recipes
now build complete FB/DB output. Every root references its validated FB and
initializes all user state fields. Invalid modules fail before opening output;
no recipe is omitted. See [DB ownership/initialization](data-blocks.md).
Existing scalar modules continue to generate the same SCL snapshots.

## Evidence and remaining work

[validation scope](testing.md) include native positive and real
Cargo compile-fail fixtures, static semantic mutation tests, both target
selections, deterministic typed models and CLI no-output checks. Executable
stateful IR/native differential comparisons and definition-only FB snapshots are
recorded in [validation scope](testing.md). [validation scope](testing.md)
adds root DB linkage/initialization snapshots and mixed-type instance traces. TIA, PLCSIM, hardware, lifecycle and timing evidence remain absent;
passing native compilation or `check` does not establish Siemens compatibility.

The compiler separately recognizes the exact built-in Clone/Copy derive pair for
[Language subset](language-subset.md).
It adds no PLC procedural annotation or persistent aggregate field support, and
performs no input derive expansion. The scalar cycle API above is unchanged; The compiler below extends native lifecycle support.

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

The compiler permits [Language subset](language-subset.md)
as local values, including inside cycles. It adds no annotation, generic FB or
persistent aggregate field. Native derive handling and static compiler analysis
remain separate.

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

The compiler supports no annotation. The [bounded repetition subset](loops.md) may be
used in accepted scalar functions and cycle bodies with full semantic/resource
checking. Native execution uses normal Rust; analysis never expands input macros.

## native IDE evidence