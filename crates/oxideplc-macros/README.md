# OxidePLC native annotations

Trusted native procedural annotations used by the `oxideplc` support crate.
Apache-2.0, Rust 1.95+, edition 2024. Normally depend on `oxideplc` rather than
this implementation crate directly:

```toml
[dependencies]
oxideplc = "=1.0.0-alpha.3"
```

`function_block`, `cycle` and `data_block` annotate the documented restricted native
state forms. `task`, `timer` and `counter` mark explicit logical model recipes.
Native Rust builds execute these trusted macros; PLC compiler analysis never loads
or expands input macros and never executes input build scripts.

These annotations provide no physical scheduler, PLC runtime, retention mapping,
deployment or safety certification. See the
[annotation contract](https://github.com/oxide-plc/oxide-plc/blob/main/docs/annotations.md)
and [safety boundaries](https://github.com/oxide-plc/oxide-plc/blob/main/docs/safety.md).
