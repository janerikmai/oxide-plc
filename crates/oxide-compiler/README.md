# OxidePLC compiler library

Bounded analysis of ordinary Rust source with experimental Siemens SCL and scalar
IEC Structured Text output. Apache-2.0, Rust 1.95+, edition 2024.

```rust
use oxide_compiler::{compile, Target};
let scl = compile("pub fn gate(a: bool, b: bool) -> bool { a && b }", Target::S7_1500).unwrap();
assert!(scl.contains("FUNCTION"));
```

This library never executes PLC input, expands its macros or runs input build
scripts. Unsupported constructs are rejected with source-located diagnostics.
Native Rust/dependency compilation remains a separate trusted build boundary.

Experimental alpha: no validated TIA/PLCSIM/hardware compatibility or production/
safety claim. Physical lifecycle/task/I/O/timer/counter mappings are unsupported.
See the [source repository](https://github.com/oxide-plc/oxide-plc),
[language subset](https://github.com/oxide-plc/oxide-plc/blob/main/docs/language-subset.md)
and [safety boundaries](https://github.com/oxide-plc/oxide-plc/blob/main/docs/safety.md).
The repository contains the full upstream regression/native/CLI suite; this crate
ships its build sources, metadata and notices without repository-only fixtures.
