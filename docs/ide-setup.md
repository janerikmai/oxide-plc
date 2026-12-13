# Native Rust IDE setup and verified interoperability

The compiler verifies ordinary `.rs`/Cargo tooling using the standalone trusted
[example project](../examples/ide/Cargo.toml). Open `examples/ide` as the Cargo
workspace. Its `src/logic.rs` is the PLC subset entry; `src/lib.rs` is a normal
native host/test wrapper, not PLC input. No custom extension, Rust fork, language
parser, compiler plugin or vendor software is needed.

## Trust and installation

Only enable native checking/procedural macros for a trusted project. rust-analyzer
can invoke Cargo, dependency build scripts, wrappers and real procedural macros.
This differs from oxideplc analysis, which parses source as data without executing
it. Workspace/toolchain/user configuration remains trusted. Do not treat the IDE
or the test harness as a sandbox for submitted/untrusted PLC projects.

The official [installation guide](https://rust-analyzer.github.io/book/installation.html)
provides the normal rustup component setup. rust-src is also required for sysroot
navigation. The tested host had rust-src and the matching proc-macro server, but
its rust-analyzer command was an uninstalled rustup proxy. For this task only,
the matching official Rust 1.98.1 component was downloaded/checksum-verified and
extracted into private temporary storage; no global installation was performed.
[validation scope](testing.md) records archive/manifest/binary and
license hashes. The extracted macOS component needs the installed matching
librustc_driver via command-scoped DYLD_LIBRARY_PATH. An ordinary rustup component
installation handles that runtime layout; do not globally override library paths.
No external tool binary or third-party source is included in this repository.

## Configuration and reproduction

Keep native checks separate from PLC checks. The verified rust-analyzer settings
below are initialization options (editors normally prefix keys with rust-analyzer):

```json
{
  "cargo": {
    "extraArgs": ["--locked", "--offline"],
    "buildScripts": {"enable": true}
  },
  "procMacro": {"enable": true},
  "checkOnSave": true,
  "check": {"command": "check", "extraArgs": []}
}
```

The harness also sets CARGO_NET_OFFLINE=true and a private build target directory.
rust-analyzer combines cargo.extraArgs and check.extraArgs; do not repeat --locked
at both levels. Run strict Clippy separately; Clippy-only trailing flags must not
be passed to cargo check. A completed progress notification alone is insufficient:
the harness rejects failed check launches, asserts expected errors and verifies
restoration to a clean project.

```sh
CARGO_TARGET_DIR=target/ide-smoke cargo test --manifest-path examples/ide/Cargo.toml --locked --offline
CARGO_TARGET_DIR=target/ide-smoke cargo clippy --manifest-path examples/ide/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo fmt --manifest-path examples/ide/Cargo.toml -- --check
oxideplc check examples/ide/src/logic.rs --target s7-1500
cargo xtask check-native-ide --rust-analyzer /reviewed/path/rust-analyzer --oxideplc /path/to/oxideplc --report /private/path/lsp-results.json
```

For the temporary macOS component only, prepend
`DYLD_LIBRARY_PATH="$(rustc --print sysroot)/lib"` to the final command.
The Rust development tool uses local stdio LSP. It copies the
trusted fixture to a temporary workspace, exercises navigation/hover and saved
negative edits, then shuts down the server and removes the workspace. It does
not alter the checked-in source, install tools, download dependencies, open a
network service or upload source. The explicit report contains only tool versions,
case outcomes and original fixture hashes; no raw LSP messages or temporary paths.
Ordinary workspace tests do not implicitly launch rust-analyzer.

The standalone fixture is outside the root Cargo workspace and has its own private
package/lockfile. Its four registry dependencies are an unchanged subset of the
root lockfile. Source paths are local support-crate references. Formatting, strict
Clippy, native tests and minimum-Rust tests/release build are separately recorded;
root-workspace gates do not silently substitute for these checks.

## Observed compatibility and diagnostic layers

Tested macOS ARM64, rustc/Cargo 1.98.1, rust-analyzer 1.98.1 (48a229ce 2026-09-01),
real function_block/cycle/data_block expansion and generated Lifecycle support.
Native example tests/builds also pass on minimum Rust 1.95.0. The language server
itself was not tested on a 1.95 toolchain or on other hosts.

| Scenario | Actual evidence |
| --- | --- |
| Valid annotated project | Native Cargo check completes without error; LSP definition on update navigates to its exact declaration in src/logic.rs; hover resolves generated lifecycle support |
| Native assignment type mismatch | LSP reports Rust E0308 on the original assignment line; normal Rust failure, not a PLC alpha code |
| Invalid cycle annotation arguments | LSP reports the macro's “OxidePLC annotations take no arguments” at the original annotation; it is not mislabeled OXIDE-E0002 |
| Native u32 local/conversion | Native checking and strict Clippy succeed; separate PLC analysis rejects OXIDE-E0003 |
| Consumed retain field marker | Native IDE checking succeeds without an unresolved standalone retain attribute; separate physical-target checking rejects E0016 |
| Restore valid text | Workspace error diagnostics clear after saved edits; source fixture remains unchanged |

Cargo all-target checks can report the same source error for library and test
compilations; duplicate diagnostics are not a second PLC error. Native hover/
navigation/diagnostics and PLC restrictions are separate evidence and namespaces.
LSP positions are zero-based UTF-16; OxidePLC's version-1 JSON positions are
one-based Unicode scalars. A client must convert explicitly rather than compare
columns as if they were identical. The tested ASCII error ranges preserve their
original source lines; [reporting tests](reporting.md) separately cover Unicode.

The native constructor deliberately has no generated Default. The host wrapper
scopes only Clippy's new_without_default allowance, matching earlier native
fixtures. It does not weaken source validation or other warning-denying gates.

## Limits

This is headless standard-LSP evidence for one project/toolchain/host, not a GUI
editor/version certification, extension integration or arbitrary Rust/PLC support
claim. The later [The compiler extension](vscode.md) adds explicit PLC commands; its editor
host evidence is separate from this native LSP verification. Native success cannot authorize
unsupported PLC constructs or physical retention/task/timer/counter mappings.
Vendor/hardware/release gates and package version are unchanged. See
[first-party licensing](../LICENSING.md) for Apache-2.0 terms and proprietary-output permissions.
Tool provenance is same-origin official checksum verification, not a full external
binary/dependency/advisory audit or reproducible tool build. Prior dated security
and secret scans are not relabeled fresh. See [validation scope](testing.md)
and [validation scope](testing.md).
