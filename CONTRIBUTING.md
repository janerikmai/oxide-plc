# Contributing

OxidePLC is experimental alpha software. Start with the
[documentation index](docs/README.md), [semantics](docs/semantics.md),
[language subset](docs/language-subset.md) and [security policy](SECURITY.md).
See [licensing](LICENSING.md) for GPL Community tools, MIT application-facing
scopes, and proprietary-output permissions. The owner intends to preserve the
option of a separately licensed Professional edition.

External code contributions require a separate signed contributor agreement
granting the necessary commercial relicensing rights. That agreement is not yet
available: maintainers must not merge external code contributions until it has
been reviewed and signed. A pull request, issue or DCO sign-off alone is not that
agreement. Bug reports and discussion remain welcome.

Use English, stable Rust 1.95+, edition 2024 and standard Cargo layouts. Keep
changes focused. Preserve accepted Rust semantics or reject constructs with a
source-located diagnostic; never silently omit unsupported code. Keep typed IR
independent of vendor syntax. No unsafe code, unstable compiler internals, input
execution/macro expansion, hidden networking or telemetry.

Add focused acceptance and rejection tests and run the [quality gates](docs/testing.md).
Review intended snapshot changes, API/schema compatibility and documentation.
Dependency changes need necessity, maintenance, checksum, MSRV and license/notice
review. Keep generated targets, bytecode, credentials and local tool downloads out
of commits. Document actual validation and its limits; never invent vendor/hardware
results or claim production readiness.

## Layout

- `crates/`: compiler, direct CLI, Cargo adapter and trusted native support.
- `examples/`: accepted source and deliberate rejection/native-model fixtures.
- `docs/`: user/developer guides and generated examples.
- `editors/vscode/`: local extension and its consumer tests.
- `xtask/`: Rust development verification and benchmark tooling.

The local extension remains with the compiler so exact-version/schema changes and
integration tests can be reviewed together. It is not published to the Marketplace.
An issue or contribution does not authorize hardware deployment or release actions.

Local development checks use Rust: `cargo xtask --help`. Benchmark methodology
tests run with workspace tests; installed editor checks are explicit commands.
See [performance](docs/performance.md), [native IDE](docs/ide-setup.md), and
[VS Code](docs/vscode.md) for arguments and evidence limits.
