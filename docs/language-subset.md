# Supported language subset

Scalar compilation implemented in 1.0.0-alpha.3:

- Top-level private or `pub` ordinary functions with bool/i16 parameters and returns.
- Initialized locals with optional explicit bool/i16 types, `mut` and assignment.
- Boolean/integer literals, parentheses, Boolean negation, `&&`, `||`.
- Matching-type `==`, `!=`; i16 `<`, `<=`, `>`, `>=`.
- i16 `+`, `-`, `*`, `/` only when interval analysis proves safety.
- If/else statements, else-if chains and scalar if expressions.
- Explicit returns, tail returns and calls to functions in the same file.

See `semantics.md` for restrictions that apply to every supported construct.

Outside the exact accepted forms below, rejected: other items and
expressions, imports, attributes (including cfg and
doc comments), macros, external dependencies, modules, constants/statics, structs,
enums, arrays, tuples, unit-returning functions, strings, floats, other numeric
types, casts, references, pointers, heap allocation, Vec/Box, methods, receivers,
generics, traits/dynamic dispatch, recursion, loops, closures, match, async,
threads, unsafe, operating-system/file/network access, restricted visibility,
mutable parameters, destructuring, uninitialized locals, shadowing, compound
assignment, remainder, bitwise operators, unsupported early returns in value
expressions and unproved arithmetic.

Analysis never expands attributes. Only the exact supported annotations described
below (the documented contract and subsequent task/timer/counter recipes) are interpreted
statically. Arbitrary procedural annotations and physical cyclic scheduling,
vendor runtime/timer/counter/I/O mappings and safety programming remain unsupported.
The later logical native/IR models do not enable physical emission.

The compiler corrects identifier validation without expanding this subset: bare Rust
2024 reserved gen and all raw-prefixed spellings are rejected at declarations and
uses. Tests cover mutations inside supported if-expression operands, scoped
conditional returns and call arguments; these obey the existing evaluation rules.

The compiler supports a 256-byte literal-token resource limit before AST conversion;
longer spellings are explicitly rejected even when a value might fit. The CLI
requires plain regular .rs files and rejects input symlinks/special files. These
restrictions and the byte-before-UTF-8 order are documented in SECURITY.md.

## annotation and state checks

[Annotation API](annotations.md) and [Native annotations](annotations.md)
specify `oxideplc::function_block`, `oxideplc::cycle` and `oxideplc::data_block`
(or the exact `use oxideplc as plc;` alias). They describe flat private bool/i16
fields, a complete literal `new()` constructor, one `&mut self` scalar-returning
cycle method, and const initializer recipes for distinct root instances. Native
support macros compile this form unchanged; `oxideplc check` validates it completely.
Top-level declarations cannot shadow the annotation namespace (`oxideplc`, or
`plc` with the alias). General structs, methods, references, imports and constant
expressions remain outside the restricted forms.

Unknown/duplicate annotations, annotation arguments, raw names, aliases, macros,
generic/trait impls and borrowed fields fail with located diagnostics. Physical
restart/retention exports remain unsupported; explicit native lifecycle/retain
modeling is documented below. Existing source budgets remain unchanged. `build` now emits
complete experimental FB/DB modules, as well as definition-only FBs and scalar
functions. Each declared root has explicit independent storage and literal
initialization; no numeric DB address or general shared DB type is supported. See [FB details](function-blocks.md) and the
[validation scope](testing.md) for implementation-stage evidence.

## value structs

The exact [Language subset](language-subset.md) subset
adds private named fields, built-in derive(Clone, Copy), complete explicit struct
literals, local copies, field reads and mutable local/nested-field assignments.
Fields are bool/i16 or value structs, bounded to depth 4 and 32 scalar leaves.
Forward declarations and UDT-only modules are accepted. Other derives/attrs,
aggregate parameters/returns/state fields, shorthand/spread, aggregate operators,
manual impls, generics, tuple/empty structs, references and recursive types remain
rejected. The compiler recognizes the two built-in derives statically; it never
expands a derive or executes input macros. The earlier broad struct rejection
applies outside this exact subset. See [validation scope](testing.md).

## fixed scalar arrays

Local `[bool; N]` / `[i16; N]` and fields of bounded Copy structs now support
complete list/repeat literals, independent copies, same-shape assignments/if
values and literal-index reads/writes. N must be a literal 1..32; indices must
be literal usize (unsuffixed or usize suffix) and less than N. Zero/oversized
lengths and dynamic, expression, negative, wrong-suffix or out-of-range indices
are rejected. Slices, nested/record arrays, iterators, Vec, array parameters/returns
and persistent array fields remain excluded. See [Language subset](language-subset.md);
earlier broad array rejection applies outside this exact subset.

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

## generic target subset

`--target iec-st` selects the scalar [ST core v1 subset](iec-st.md): bool/i16
functions, initialized locals, proven arithmetic/comparisons, ordered calls,
branches/returns and bounded repeats. The shared frontend still analyzes the
entire source. This backend rejects all records/arrays/specializations/enums/FBs/
instances with E0021; retention/tasks/timers/counters retain E0016–E0019 gates.
These are target exclusions, not changes to native analysis or S7 emission.
