# Testing and validation

From the repository root, with stable Rust 1.95 or newer and cached dependencies:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

For documentation, set `RUSTDOCFLAGS=-D warnings` in your shell and run
`cargo doc --workspace --no-deps --locked`. Verify the minimum toolchain with
`cargo +1.95.0 test --workspace --locked` and
`cargo +1.95.0 build --workspace --release --locked` after installing it.
`--offline` may be added when dependencies are already cached.

## What the tests establish

Compiler tests cover arithmetic/range boundaries, evaluation order, short-circuit
behavior, lexical scope, complete-module rejection, bounded work and deterministic
source/report output. Native/IR tests exercise owned state, bounded values,
lifecycle, sampled timers/counters and explicit cyclic adapters. CLI/Cargo tests
cover file limits, exclusive output, metadata isolation and Windows path handling.

Snapshot bodies are compared exactly except for checkout CRLF normalization.
Review intentional snapshot changes and rerun the relevant tests; accepting a
snapshot does not establish vendor syntax or runtime correctness. The state-design
fixture under `crates/oxide-compiler/tests/fixtures` is ordinary Rust syntax and
is statically checked as part of the suite.

Editor consumer tests live in [the extension repository](https://github.com/oxide-plc/vscode-oxideplc).
The compiler's `Released editor consumer contract` workflow checks out an immutable
editor commit and runs `node --test .editor-contract/test/*.test.js` with
`OXIDEPLC_TEST_COMPILER` pointing to the candidate compiler's absolute path.
Standalone editor CI uses pinned published compiler artifacts for its native hosts.

`cargo test -p oxideplc --release --locked` runs optimized native-model tests.
Native builds, macros, test harnesses and adapters execute trusted code; source
submitted to compiler check/build is never executed.

## Evidence boundaries

GitHub CI configures Linux, Windows and macOS quality jobs and a minimum-Rust job.
A configured workflow is not a successful run: check the exact commit's results.
Unix-only file/pipe controls cause expected differences in host test counts.
An optional external ST checker/VM test is ignored by default; its tool paths,
reviewed versions and use restrictions are described in [ST validation](iec-st.md).
No success of that optional gate is inferred from the default suite.

SCL snapshots and native/IR tests are not TIA compilation or SCL simulation.
TIA/PLCSIM/vendor-runtime and physical hardware checks remain unavailable unless
explicitly recorded for an exact profile. See [target evidence](target-platforms.md),
[backend conformance](backend-conformance.md) and [safety](safety.md).
