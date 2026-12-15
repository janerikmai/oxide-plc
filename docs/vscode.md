# VS Code integration

The extension is maintained at [oxide-plc/vscode-oxideplc](https://github.com/oxide-plc/vscode-oxideplc).
Its Marketplace identity remains [oxide-plc.oxideplc](https://marketplace.visualstudio.com/items?itemName=oxide-plc.oxideplc).
Existing users receive ordinary updates. Install the prerelease channel and configure
a reviewed absolute compiler path in the user setting `oxideplc.compilerPath`.

```sh
code --install-extension oxide-plc.oxideplc --pre-release
```

Install the compiler separately using [these methods](installation.md). The editor
never downloads a compiler or runs tools in Restricted Mode. It provides explicit
check/build/source-origin commands; Rust editing and native diagnostics belong to
rust-analyzer. See the [extension guide](https://github.com/oxide-plc/vscode-oxideplc#readme)
for commands, trust limits, supported compiler identities and source development.

Editor CI pins published native compiler archives by checksum and source identity;
compiler CI pins an immutable editor commit and exercises its dependency-free
consumer tests against the compiler candidate. Deliberate compatibility changes
must update those pins with reviewed evidence, never use latest main implicitly.

The `cargo xtask check-vscode` harness moved to the private standalone Rust tool in
[tools/host-check](https://github.com/oxide-plc/vscode-oxideplc/tree/main/tools/host-check).
Full editor host tests and Marketplace publishing are owned by that repository.
Source/editor tests do not establish TIA/PLCSIM, hardware or safety certification.
