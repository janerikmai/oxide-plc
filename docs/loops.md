# Static repeats and execution constraints

[Bounded repeats](loops.md) adds one
bounded repetition form and conservative logical-work validation.

```rust
pub fn attenuate(input: i16) -> i16 {
    let mut value = input;
    for _ in 0..4 {
        value = value / 2;
    }
    value
}
```

Use a literal upper bound 0..32, zero start, half-open range, wildcard pattern
and at most two lexical levels. No iterator value, variable/computed/nonzero or
inclusive bounds, labels, break/continue, returns inside repeats, while or loop.
Existing integer-overflow proof and literal-only array index rules do not change.
Compound assignment is still unsupported; the explicit assignment above is
intentional. The native test wrapper documents that Clippy style exception.

Zero trips still require valid, well-typed and intrinsically bounded body code.
Locals are scoped to the body and initialize on every iteration; copies remain
independent and state writes are immediately visible to the next iteration.
See the [real native fixture](../examples/loops/repeats.rs) for nested filtering,
per-iteration arrays and ordered mutation in initializer expressions.

The compiler lowers one typed Repeat body and fully expands it before target
execution. No vendor FOR/WHILE construct, loop-counter width or runtime range
assumption is needed. The [exact SCL](snapshots/loops.scl) uses only previously
emitted statement forms plus a bounded-repeat comment. Native/IR equivalence is
not TIA/PLCSIM/hardware validation.

Every function/FB cycle has conservative limits:

| Quantity | Maximum |
| --- | --- |
| Expanded loop-body visits | 256 |
| Transitive source helper calls | 128 |
| Aggregate cell work | 8192 |
| Statement/expression steps | 4096 |
| Entry/helper call depth | 16 |
| Module local emission work | 8192 |

Bounds include all possible branches by summation and call multiplicity, not
just unique call-graph edges. Even finite acyclic call graphs can exceed a limit.
The complete cost rules and checked arithmetic are in the ADR. All definitions,
including unused functions and zero-trip bodies, must pass. Safe but conservatively
expensive programs may be rejected. A bound violation is located E0010; unsupported
loop forms include E0020. No partial source is emitted on either failure.

`oxide_compiler::analyze`/`check` expose Module.execution, one named ExecutionBound
per function or FB cycle. For the simple Boolean toggle cases, independently
calculated [zero/one/32-trip costs](snapshots/execution-bounds.txt) verify the model.
No new CLI report, configuration bypass or dynamic termination evaluator is added.

Logical costs do not predict actual CPU time, memory bytes, instruction count or
physical stack. They exclude trusted native host adapters and physical I/O. Task
periods remain requests, and earlier physical lifecycle/task/timer/counter gates
remain intact. See [validation scope](testing.md) and the
[validation scope](testing.md).
