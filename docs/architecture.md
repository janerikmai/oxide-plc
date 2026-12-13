# Architecture

OxidePLC is a stable Rust workspace with six first-party packages:

| Package | Responsibility |
| --- | --- |
| `oxide-compiler` | Bounded syntax/semantic analysis, typed IR, target validation, SCL/ST source generation and source origins |
| `oxideplc-cli` (`oxideplc` executable) | Direct CLI, bounded/exclusive file IO, exit/report behavior and shared file helpers |
| `cargo-oxideplc` | Explicit trusted offline metadata discovery, check/build delegation and no-tool local project templates |
| `oxideplc` | Trusted native annotations/reexports and explicit owned logical state/execution models |
| `oxideplc-macros` | Native annotation shape checks and documented lifecycle implementation generation |

| `xtask` | Local benchmark, native LSP and installed editor checks; development only |

## Compiler pipeline

Standard `.rs` text → bounded token/syntax parsing with syn/proc-macro2 → complete
namespace/type/flow/range checks → target-independent typed IR → target capability
validation → deterministic SCL or scalar ST source. `syn` supplies syntax, not a
Rust type checker. Unsupported code is rejected with a source-located diagnostic,
including unused and zero-trip bodies. No user source, attributes, build scripts
or macros execute in this pipeline.

Source is the validation boundary; emitters do not provide a public arbitrary-IR
compilation API. Public model structures can be inspected/constructed by callers,
but forged IR does not become checked source. Evaluation order and conditional
RHS execution are represented explicitly rather than delegated to target operator
behavior. Bounds are logical expansion/resource limits, not physical allocation,
scheduler or WCET promises.

SCL supports the documented bounded values and state declarations; generic ST
core v1 is scalar-only. Target-independent analysis can model logical retention,
tasks, timers and counters, while physical target exports reject those intents.
See [subset](language-subset.md), [models](cyclic-execution.md),
[capabilities](backend-capabilities.md) and [semantics](semantics.md).

## Trusted tooling and IO

CLI inputs are bounded plain regular files and outputs are exclusively created
after validation. The Cargo adapter selects one package-relative source through
trusted offline --no-deps metadata; it never invokes a native build/check/test
for compiler analysis. Template creation writes new files without running tooling.
Trusted Cargo/native support and test harnesses remain a separate execution boundary.

Structured reports/maps preserve explicit package/source identity and documented
coordinate units. The local editor is an explicit client with trust, version,
identity, cancellation and stale-output guards; rust-analyzer owns Rust language
support. See [reporting](reporting.md), [editor](vscode.md),
[compatibility](api-stability.md) and [security](../SECURITY.md).

Tests compare controlled native Rust with checked-IR interpreters and source
snapshots. These test-only interpreters never execute compiler input in product
commands, and they are not vendor PLC runtimes or machinery simulators.
