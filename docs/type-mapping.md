# Type mapping

| Rust | SCL | Status |
| --- | --- | --- |
| bool | Bool | Emitted and snapshot tested; not TIA compiled |
| i16 | Int | Bounds checked and snapshot tested; not TIA compiled |
| Exact annotated scalar FB type | — | Native/IR traces and experimental FB + instance DB emission |
| Bounded local Copy value struct | Quoted ox_ UDT / numeric fields | Native/IR tested and snapshot emitted; physical layout unverified |
| Fixed local bool/i16 array | Array[0..N-1] of scalar type | Literal checked bounds; no target layout guarantee |
| All other types | — | Rejected |

Siemens documents INT as a signed 16-bit value from -32768 to 32767 for S7-1200
and S7-1500 in its [comparison list, data types, page 10](https://cache.industry.siemens.com/dl/files/648/109797648/att_1067421/v1/s71500_compare_table_en.pdf).
The [SCL logical expressions reference](https://docs.tia.siemens.cloud/r/en-us/v21/creating-scl-programs/basics-of-scl/logical-expressions)
describes BOOL operations. Documentation supports these candidate mappings;
actual generated programs still need vendor-tool validation on selected CPUs.

There are no casts, implicit widening, ABI or layout guarantees. The remaining
candidate mappings in the master roadmap are not implemented or advertised.

## Checked 0.2 state representation

[Native annotations](annotations.md) keeps state
fields limited to bool/i16 with the same scalar value semantics. A block type
describes ordered fields and literal initial values; a declared instance owns a
distinct state vector. This is a semantic mapping, not a byte layout/ABI promise.
The emitter maps fields to static FB storage with literal initial values; locals
remain temporary and the scalar result uses VAR_OUTPUT. Mapping each root recipe
to separate linked DB storage is implemented by the compiler. Every user state
field has an explicit initial value in each DB assignment section. Initialization syntax,
physical packing and target lifecycle behavior require vendor validation. No
vendor PLC state execution, general aggregate layout or retention support is
implemented. The compiler supports native/IR test execution and FB output, without
validating physical memory layout or target initialization lifecycle.

## Bounded local UDT values

[Language subset](language-subset.md): Type::Record
identifies a nominal declaration with ordered typed fields, depth, scalar-leaf
count and logical bit width. Bool has one logical value bit, i16 sixteen; a record
has at most 32 leaves/512 logical bits and depth 4. These describe compiler value
complexity, not physical sizes, offsets, packing or ABI. The emitter maps a record
to a quoted ox_ TYPE/STRUCT UDT and fN fields, dependency-first; local/temporary
variables reference that nominal UDT. FB interfaces/state remain scalar. Native/IR
copies and snapshots pass; vendor syntax/copy/layout validation remains UNTESTED.

## Fixed scalar arrays

[Language subset](language-subset.md): an array type stores
scalar element kind and literal length 1..32. It maps to Array[0..N-1] of Bool/Int
and checked numeric index projections. Structural identity includes element and
length. Arrays contribute N leaves, N or 16*N logical bits and one nesting level;
record/array combinations retain depth 4/32 leaves. These are compiler logical
complexity bounds, not actual allocation, padding or ABI. Persistent FB fields
and all interfaces stay scalar. Vendor array copy/layout behavior is unverified.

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

The compiler process images accept copied bool/i16 values only, with exact port types
from the linked cycle signature. Channel names are symbolic and distinct across
inputs/output; no address, ABI or layout conversion. [Cyclic execution](cyclic-execution.md)
rejects physical task generation rather than guessing vendor mappings.

The [timer model](timers.md): fixed positive u32 presets bounded to signed
TIME's positive millisecond range, explicit u64 logical timestamps, Q bool and
ET u32. These model values do not extend accepted source function/FB scalar
interfaces or establish Rust/PLC timer storage ABI. No implicit ET-to-i16 cast.

The [counter model](counters.md): fixed i16 PV, i16 CV and Boolean QU/QD
predicates. Saturation at -32768/32767 is explicit counter semantics, not an
accepted general source arithmetic method. No new scalar width or IEC_COUNTER
storage ABI is inferred. Host adapters can commit CV as existing Scalar::I16.

The compiler repeats introduce no iterator type or physical loop counter. Typed
Repeat carries a literal count/body; SCL expands existing statements. Logical
aggregate-cell limits count checked leaves/lengths and copy/projection work, not
bytes or ABI. See [execution constraints](loops.md).
