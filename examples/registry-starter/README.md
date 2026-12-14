# Registry-only Rust → SCL starter

This standalone Rust workspace uses the exact published `oxideplc` support/macros
version. It has no first-party path or Git dependencies. Apache-2.0 example source;
you may choose proprietary licensing for your own application additions.

Install stable Rust 1.95+ with your platform's native build tools, then:

```sh
cargo install cargo-oxideplc --version 1.0.0-alpha.3 --locked
cd examples/registry-starter
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
cargo oxideplc check
cargo oxideplc build --source-map
```

The first native build explicitly downloads registry dependencies and creates
Cargo.lock. Keep that lockfile in your application and use `--locked` on subsequent
native builds. Native Cargo builds and procedural macros execute trusted code;
review dependencies before running them. PLC check/build only use offline no-deps
metadata and static analysis of `src/logic.rs`, not the test wrapper.

The two Gate instances have independent state. Output is generated as
`build/plc/oxide-registry-starter.scl`; inspect the SCL, including FB/DB declarations,
before importing it into your engineering environment. Generated output is created
exclusively; deliberately remove an earlier output before rebuilding it.

Use `--target s7-1200` for that experimental source profile. This stateful example
is rejected by scalar `iec-st`; use a scalar project for ST output. Source/native
tests do not validate TIA, PLCSIM, vendor runtime, hardware or safety behavior.
See the [Rust-to-STEP 7 guide](../../README.md#from-rust-to-step-7--tia-portal).
