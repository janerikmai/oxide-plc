# OxidePLC native support

Apache-2.0 native Rust annotations and explicit in-memory PLC models. Rust 1.95+,
edition 2024. Add the prerelease dependency explicitly:

```toml
[dependencies]
oxideplc = "=1.0.0-alpha.3"
```

```rust
#[oxideplc::function_block]
pub struct Motor { running: bool }
impl Motor {
    pub const fn new() -> Self { Self { running: false } }
    #[oxideplc::cycle]
    pub fn update(&mut self, start: bool, stop: bool) -> bool {
        if stop { self.running = false; }
        if start && !stop { self.running = true; }
        self.running
    }
}
```

The annotations support trusted native builds and tests. The compiler recognizes
the documented syntax statically without loading or expanding input macros.
Explicit lifecycle, task, timer and counter models provide in-memory software
behavior; physical mappings remain gated. There is no scheduler, durable storage,
validated CPU restart behavior or hardware runtime in this crate.

Use the separate `cargo-oxideplc` adapter or `oxideplc-cli` compiler to generate
experimental Siemens SCL. See the [registry-only starter](https://github.com/oxide-plc/oxide-plc/tree/main/examples/registry-starter)
and [language subset](https://github.com/oxide-plc/oxide-plc/blob/main/docs/language-subset.md).

Commercial use, proprietary PLC applications and proprietary generated SCL/ST are
permitted. This is experimental alpha software: TIA/PLCSIM/hardware compatibility,
production readiness and safety certification are not established. The crate
ships build sources and notices; repository-only regression/native fixtures are
validated separately in upstream CI.
