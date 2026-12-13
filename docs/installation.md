# Installation and command names

Current distributed prerelease: **1.0.0-alpha**. The executable is **oxideplc**;
the crates.io package is **oxideplc-cli**. The old `oxidec` name refers to an
unrelated registry project. See the [distribution record](releases/1.0.0-alpha.md)
for published package checksums, source identity and validation limits.

## Choose an installation method

| Method | Command | What it provides |
| --- | --- | --- |
| Homebrew on macOS | `brew install oxide-plc/tap/oxideplc` | Source-built direct compiler from the project-owned tap; Rust build dependency managed by Homebrew |
| Cargo with Rust 1.95+ | `cargo install oxideplc-cli --version 1.0.0-alpha --locked` | Registry-built direct compiler, including Windows/Linux/macOS hosts with the required native build tools |
| Trusted source checkout | `cargo install --path crates/oxideplc-cli --locked` | Direct compiler built from that checkout |

Windows MSVC needs the matching C++ build tools and Windows SDK; Windows ARM64
needs the ARM64 toolset. Cargo installation uses the installed host toolchain.
The Homebrew formula does not provide prebuilt bottles; no standalone binary
archive downloads are supplied by this initial rollout.

Check the selected installation:

```sh
oxideplc --version
oxideplc --help
```

Expected version identity: `oxideplc 1.0.0-alpha`.

## Check Rust and generate PLC source

Save this as `motor.rs`:

```rust
pub fn motor_control(start: bool, stop: bool, fault: bool) -> bool {
    start && !stop && !fault
}
```

```sh
oxideplc check motor.rs --target s7-1500
oxideplc build motor.rs --target s7-1500 --output motor.scl
```

Use `s7-1200` for that SCL output profile. For scalar IEC Structured Text:

```sh
oxideplc check motor.rs --target iec-st
oxideplc build motor.rs --target iec-st --output motor.st
```

Outputs must not already exist. These commands generate source; they do not
create a complete STEP 7 project or deploy to a PLC. TIA/PLCSIM/hardware behavior
remains unvalidated. Follow the [Rust-to-STEP 7 workflow](../README.md#from-rust-to-step-7--tia-portal)
and [target limits](target-platforms.md) before considering engineering integration.

## Source checkout and Cargo integration

The direct compiler does **not** install the `cargo oxideplc` adapter. That adapter
is currently source-only, as are the native support/macro packages. From a trusted
checkout:

```sh
git clone https://github.com/oxide-plc/oxide-plc.git
cd oxide-plc
cargo install --path crates/cargo-oxideplc --locked
cargo oxideplc --help
```

Use [Cargo integration](cargo-integration.md) and [project templates](project-templates.md)
for package-relative source selection and `cargo oxideplc new` examples. Do not
assume that installing the direct CLI publishes or installs the other packages.

For development without installing executables:

```sh
cargo run -p oxideplc-cli -- check examples/valid/motor_control.rs --target s7-1500
cargo run -p cargo-oxideplc -- --help
cargo xtask --help
```

The Rust library names are `oxide_compiler` (published compiler package) and
`oxideplc_cli` (shared CLI IO package). The native annotation support package
`oxideplc` is a different component; continue using the documented explicit local
support path until its own registry release is available.

## VS Code and existing installations

The extension is local/source-only; Marketplace installation is not available yet.
Follow [the extension setup guide](vscode.md). Find the compiler's full path:

```sh
command -v oxideplc
```

On Windows PowerShell:

```powershell
(Get-Command oxideplc).Source
```

Put that reviewed **absolute path** in the user setting `oxideplc.compilerPath`.
The extension ignores workspace overrides and does not search PATH or expand `~`.
It expects the exact version identity above; using the old `oxidec` executable or
an older extension checkout will fail the handshake. See [the naming migration](api-stability.md#alpha-package-and-command-naming-migration).

Check your configured path after changing install method. An old binary can
remain elsewhere on PATH; do not overwrite or uninstall an unrelated tool merely
because it uses the previous name. Upgrade alpha versions deliberately using the
published version and compatibility notes; do not infer stable compatibility from
an unqualified package-install command.
