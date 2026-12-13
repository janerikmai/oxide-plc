# Native Rust compatibility

The `oxideplc` and `oxideplc-macros` packages support trusted native Rust builds of
the documented annotations and logical execution models. They do not turn an
arbitrary Rust program into supported PLC source or supply a vendor runtime.

## Two separate checks

1. Native Cargo/rustc compiles ordinary Rust and expands trusted support macros.
2. PLC analysis parses the source as data, recognizes only the exact documented
   annotations and independently validates the supported bounded subset.

Passing one check does not imply passing the other. `syn` is a syntax parser;
the compiler's semantic/type/flow/range checks remain necessary. Native builds,
build scripts, macros, configuration and adapters are trusted code execution.

## State and values

Function-block state is owned per instance, explicitly constructed and serialized
between calls. Test fixtures cover independent instances, mutation/evaluation order,
initialization, copies and branch/helper behavior. Bounded records, arrays, enums
and finite const-length forms retain their documented restrictions; physical
layout, PLC ABI and retentive storage are not inferred from native representation.

Lifecycle events, cyclic sample/compute/commit, logical timestamps and sampled
counter edges are explicit host calls. Native/IR comparisons are finite semantic
regressions, not physical scheduling, real-time guarantees or safety policies.
Physical export intents remain rejected by target check/build.

## Verification

```sh
cargo test --workspace --locked
cargo test -p oxideplc --release --locked
```

The native suite exercises positive annotation/model fixtures and real Cargo
compile-fail controls. Compiler/CLI tests check complete-module rejection and
source snapshots independently. Check actual run results for your candidate and
host rather than inferring a pass from the existence of tests.

For editor integration see [IDE setup](ide-setup.md), [VS Code](vscode.md) and
[testing](testing.md). For exact accepted contracts see [annotations](annotations.md),
[semantics](semantics.md) and [language subset](language-subset.md). Source/native
compatibility does not establish TIA/PLCSIM/hardware behavior.
