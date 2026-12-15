# Local development tools

Run from the repository root with Rust 1.95 or newer:

```sh
cargo xtask --help
cargo test -p xtask --locked
```

- `benchmark build|measure|compare`: [protocol and reproduction](../docs/performance.md).
- `check-native-ide`: [installed rust-analyzer LSP check](../docs/ide-setup.md).
- VS Code host checks now live in the [standalone editor harness](https://github.com/oxide-plc/vscode-oxideplc/tree/main/tools/host-check); see [editor integration](../docs/vscode.md).

Commands use local trusted tools and disposable test trees. They do not install
editors/toolchains, download tools, start containers or run PLC input. Build/cache
preparation is separate; `cargo --offline xtask ...` avoids Cargo registry access
when dependencies are already cached. The Node extension tests stay in Node.

Ordinary workspace tests include benchmark methodology and LSP framing/UTF-16
checks. The ignored `corpus_outcomes_through_real_cli` test needs a release
`oxideplc` and is run explicitly after the release build in CI. The ignored
`child_fixture` test is a subprocess helper invoked by the methodology tests.
Installed editor checks are opt-in and are not implied by unit-test success.
