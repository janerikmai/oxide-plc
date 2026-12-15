# Contributing

OxidePLC is experimental alpha software. Start with the
[documentation index](docs/README.md), [semantics](docs/semantics.md),
[language subset](docs/language-subset.md) and [security policy](SECURITY.md).
OxidePLC is licensed under [Apache-2.0](LICENSE). Contributions intentionally
submitted for inclusion are offered under Apache-2.0 without additional terms or
conditions, unless explicitly stated otherwise. You retain ownership; no separate
CLA or copyright assignment is required. See [licensing](LICENSING.md).

Submit only work you have the right to contribute. Check employer/client rights
when relevant. Identify third-party material, its source, license and any required
notices; an incompatible or separately restricted contribution cannot be merged
as first-party Apache-2.0 code without resolving its permissions. Do not submit
proprietary PLC projects or confidential data in issues, tests or pull requests.

Community code may be used in a future proprietary Professional edition under the
same Apache terms available to everyone. Existing Community releases remain open
source; contributing does not transfer ownership or promise a paid entitlement.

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
- Editor changes belong in https://github.com/oxide-plc/vscode-oxideplc.
  This repository retains a pinned editor consumer contract in CI.
- `xtask/`: Rust development verification and benchmark tooling.

The local extension remains with the compiler so exact-version/schema changes and
integration tests can be reviewed together. It is not published to the Marketplace.
An issue or contribution does not authorize hardware deployment or release actions.

Local development checks use Rust: `cargo xtask --help`. Benchmark methodology
tests run with workspace tests; installed editor checks are explicit commands.
See [performance](docs/performance.md), [native IDE](docs/ide-setup.md), and
[VS Code](docs/vscode.md) for arguments and evidence limits.
