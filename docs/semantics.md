# Semantic contract: 1.0.0-alpha.3

Only the subset in `language-subset.md` is accepted. Validation is independent of
rustc; syn alone supplies no semantic checking. Accepted programs have scalar,
stateless functions plus the exact state declarations/cycles below. No input
source code, procedural macros or build scripts execute during analysis.

## Types and integer arithmetic

`bool` has two logical values. `i16` has the Rust range -32768 through 32767.
Parameters and return types must be explicit. Locals may infer bool or i16 from
an initializer. Unsuffixed literals in the accepted numeric subset are i16;
write i16 annotations/suffixes for equally explicit native Rust tests. Other
integer suffixes and all implicit numeric conversions are rejected.

Integer literals support the forms parsed by syn, including radix prefixes and
underscores. Negative integer literals include -32768. Unary negation of other
expressions is rejected. No target overflow, wrapping or saturation is permitted.

For every addition, subtraction, multiplication and division, a conservative
interval calculation must prove every possible intermediate value fits i16.
Literals have singleton intervals. Every read of a binding and every call result
has the full i16 interval; no branch refinement, constant propagation or
cross-function range inference is attempted. This deliberately rejects some
safe programs, including `let a = 1; a + 1`. It accepts `(value / 2) + 10` for
all i16 values and arithmetic on in-range constant expressions. Each nested
operation is validated independently; cancellation cannot hide overflow.

Division truncates toward zero. Denominator intervals must exclude zero, and
-32768 / -1 must be excluded. These rules hold regardless of native Rust debug
or release overflow settings. Remainder, bitwise operations, shifts, compound
assignment, wrapping/checked arithmetic APIs, floats and casts are rejected.

The backend uses explicit INT-typed literals, preventing default target literal
width from changing the intended arithmetic type. INT operations and negative
literal syntax still require confirmation by TIA Portal; see `target-platforms.md`.

## Evaluation and control flow

`!` operates only on bool. `&&` and `||` evaluate the left operand first, and
evaluate the right only when Rust would. The IR and generated SCL use conditional
control flow, rather than relying on target AND/OR evaluation rules. Comparisons
require matching operand types; ordering comparisons require i16. Equality and
inequality support bool and i16.

Function arguments evaluate left to right and are copied into temporaries before
the call. Calls evaluate once, have scalar inputs by value and return one scalar.
Only functions in the source module can be called; forward calls are supported.
All functions are checked, including unused ones. Direct and indirect recursion
are rejected. There are no external effects, arbitrary references or globals.

If conditions must be bool. If expressions need two branches with matching scalar
types. Branch-local declarations can precede their value. An explicit return
assigns the result and exits the function. Every function path must return;
unreachable statements are rejected. Returns nested as value expressions are
unsupported. Expression statements without a supported effect are rejected.

All locals must be initialized. Assignments require mutable locals and matching
types. Parameters are immutable. Lexical scope is respected. Shadowing and any
reuse of a binding name anywhere in the function are rejected, including reuse
in disjoint branches. Initialization occurs on the original execution path.

## Naming, memory and execution

Source identifiers are ASCII without raw prefixes, at most 48 characters.
Rust 2024 reserved identifiers, including `gen`, are rejected in declarations,
reads, assignment targets and calls. syn handles its supported keyword grammar;
the validator explicitly supplements it for `gen`. A raw spelling such as
`r#gen` remains unsupported under the no-raw-prefix rule. Identifier validation
errors use OXIDE-E0004; valid names such as `gen_value` and `Gen` are unaffected.
Function names differing only in ASCII case are rejected. Target function names
are `ox_` plus the original name, quoted in declarations/calls. Parameters and
locals become `v0`, `v1`, etc.; source keywords and local case collisions therefore
cannot become SCL keyword/name collisions. Numeric IDs are assigned in source
order, and output is independent of hash iteration order and filesystem location.

Source locations use one-based lines and Unicode scalar columns; diagnostic IDs
are stable within this alpha. Diagnostics report the first error. No physical
memory layout, byte addressing, ABI interoperability, persistence or retentive
state is promised. Parameter/local storage and packing are managed by Siemens.

Only the literal static-repeat subset described below is accepted; other loops
and recursive calls are rejected. Call graphs are finite, but repeated
calls can still make execution expensive. There is no worst-case execution-time
analysis, call-stack guarantee or configured cycle-time promise. The library
limits source to 256 KiB, syntax to 512 tokens, 128 opening delimiters and nesting
to 32 levels; expression lowering is limited to 64 recursive levels. Each literal
token is limited to 256 bytes before AST parsing, including radix prefixes,
underscores and suffixes. Oversized literals produce OXIDE-E0010 even if their
numeric value could fit i16. The conservative raw
nesting check also counts delimiters in comments. Limits are explicit alpha
restrictions, not a PLC execution budget.

Parsing/lowering runs on a scoped worker with a configured 32 MiB stack to keep
accepted syntax independent of the caller's default stack size. Worker startup
or internal panic failures use OXIDE-E0011 and are compiler failures, not ordinary
unsupported-source results. The 64-level expression bound and other budgets stay
unchanged; no target execution-time or process-wide memory guarantee is implied.

## State checking and native annotations

[Native annotations](annotations.md) defines owned
scalar function-block state, literal construction, explicit root-instance recipes
and serial cycle transitions. The three native attributes are implemented; static
checking validates their complete restricted module into typed state IR without
macro expansion. See [annotation API](annotations.md) for exact accepted forms.

Each bool/i16 field has one literal initializer in `new()`. Reads of i16 fields
use the full i16 range for arithmetic proof even when initially constant. Only
`self.field` reads and writes in an exclusive cycle receiver are accepted. Input
and local names cannot reuse field names. State writes are immediate in source
order, separate from local assignments; cycle calls to scalar helpers preserve
existing call order and short-circuit rules. No method/instance calls, borrowed
state, whole-self replacement, dynamic dispatch or constructor calls in cycles.

The native instance carries state between explicit calls; locals initialize per
call, skipped instances retain state, and early returns preserve preceding writes.
No ordinary reference implies PLC storage. Fresh construction, a programmed reset
and CPU restart are different operations; physical CPU restart/retention exports remain
rejected; explicit native lifecycle events are described below. The compiler native/IR differential tests now validate the lowered state
transitions and definition-only FB generation. Fields map to static sN storage,
locals to temporary vN storage and the scalar return to result. Each call must
supply all inputs; result is meaningful after that call. The compiler emits
separate linked DBs for root recipes, with the full literal state vector in each
DB assignment section. This is source initialization, not per-call reset code.
No test establishes vendor compatibility or CPU lifecycle behavior.

## local Copy values

[Language subset](language-subset.md) defines complete
named-field local values with exactly Clone/Copy derives, bool/i16 or bounded
nested fields, depth <=4 and <=32 scalar leaves. Copies are independent; writes
require a mutable root local. All initializer fields are explicit, type checked
and evaluated in written order. Field arithmetic uses full scalar ranges.
Aggregate signatures/state, equality/operators, references and general trait
semantics remain unsupported. Logical width is not Rust/PLC byte layout.

## fixed arrays

[Language subset](language-subset.md) adds bool/i16 local
arrays and Copy-record array fields with literal lengths 1..32. List literals
evaluate left to right; repeats evaluate their scalar once and copy it. Copies
are independent; element writes require a mutable root. Read/write indices must
be unsuffixed/usize literals in 0..N; unproved/out-of-range indices fail E0013.
Zero/oversized/nonliteral sizes fail E0010. No dynamic index trap or wrap is
generated. Combined record/array values retain the 32-leaf/depth-4 logical budget;
interfaces and persistent state remain scalar. No physical memory/ABI guarantee.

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

## finite const-length records

[Language subset](language-subset.md) adds ordinary
Clone/Copy records with exactly one const usize parameter sizing scalar-array
fields. Explicit literal arguments 1..32 select at most eight concrete records
per module; repeated pairs deduplicate. Types/UDTs carry deterministic nominal
(template, length) identity. Copies, initialization and static indexing reuse
existing checks and combined depth-4/32-leaf limits. Values may be locals or
fields of ordinary records; interfaces and persistent aggregate state stay excluded.
No type/lifetime parameters, trait bounds/solver, defaults, inferred/computed
lengths, generic functions/FBs or recursive/nested generic templates are accepted.
The [native example](../examples/generics/samples.rs),
[snapshot](snapshots/generics.scl) and [validation scope](testing.md) provide evidence.
The [validation scope](testing.md); this
establishes no physical layout, vendor execution, lifecycle or safety guarantee.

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

## backend policy

Complete semantic analysis still precedes target policy. The working
[capability contract](backend-capabilities.md) exposes the four existing extra
mapping gates; both CPU selections keep retention/tasks/timers/counters disabled.
Stable E0016–E0019 precedence, messages and source locations are unchanged. Shared
IR semantics and SCL output are unchanged; The compiler implements the separate
ST core v1 emitter described below.

## generic scalar source

`iec-st` uses the same validated scalar semantics and execution bounds. Its
[ST core v1 profile](iec-st.md) emits explicit ordered temporaries/branches,
scalar function results and fully expanded repeats. E0021 rejects every aggregate,
enum, FB and instance declaration, including unused forms; existing E0016–E0019
physical mapping gates still take precedence. No common Rust rule is relaxed.
Independent strict IEC-2013 checker/VM results cover finite fixtures, not every
reference-edition-2025 program or vendor runtime. Existing SCL behavior is unchanged.

## original source provenance

Original expression/repeat/state source ranges are half-open scalar-coordinate
metadata, independent of target syntax. Emission optionally associates generated
statement byte ranges with those origins, including captures and repeated expansion.
Neither maps nor structured error points change accepted Rust semantics, resource
limits, physical mapping rejections or generated source bytes. Maps are not runtime
traces or physical instruction positions; see [the schema](reporting.md).

[API compatibility](api-stability.md) and the
[API policy](api-stability.md) govern compatibility changes without altering this
semantic subset or waiving any target validation gate.
