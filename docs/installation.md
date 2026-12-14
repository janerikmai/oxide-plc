# Installation and command names

Current release: **1.0.0-alpha.2**, available as native downloads and all five
Rust packages. See [publication evidence](releases/1.0.0-alpha.2.md).
Homebrew follows reviewed release updates in the [tap](https://github.com/oxide-plc/homebrew-tap). The executable is **oxideplc**;
the crates.io package is **oxideplc-cli**. The old `oxidec` name refers to an
unrelated registry project. See the [distribution record](releases/1.0.0-alpha.md)
for published package checksums, source identity and validation limits.

The source checkout currently prepares alpha.3 and reports `oxideplc 1.0.0-alpha.3`;
its [release checklist](releases/1.0.0-alpha.3.md) remains open. Published installation
commands below continue to use alpha.2 until that release completes.

## Choose an installation method

| Method | Command | What it provides |
| --- | --- | --- |
| GitHub Releases | Download and verify the matching native archive | Both executables, version 1.0.0-alpha.2; direct compiler needs no Rust |
| Homebrew on macOS | `brew install oxide-plc/tap/oxideplc` | Source-built direct compiler from the project-owned tap; Rust build dependency managed by Homebrew |
| Cargo with Rust 1.95+ | `cargo install oxideplc-cli --version 1.0.0-alpha.2 --locked` | Registry-built direct compiler, including Windows/Linux/macOS hosts with the required native build tools |
| Trusted source checkout | `cargo install --path crates/oxideplc-cli --locked` | Direct compiler built from that checkout |

Windows MSVC needs the matching C++ build tools and Windows SDK; Windows ARM64
needs the ARM64 toolset. Cargo installation uses the installed host toolchain.
The Homebrew formula does not provide prebuilt bottles. Standalone archives are
available separately through GitHub Releases.

Check the selected installation:

```sh
oxideplc --version
oxideplc --help
```

Expected identity: `oxideplc 1.0.0-alpha.2`. Homebrew reports the version
pinned in its reviewed formula; check it with `oxideplc --version`.

To update an existing Homebrew installation after a tap update merges:

```sh
brew update
brew upgrade oxide-plc/tap/oxideplc
oxideplc --version
```

Published stable releases and prereleases propose an immutable source/checksum
update in the tap. Its macOS style, source-install and smoke checks must pass before
merge; publication does not immediately change the installed formula. See
[Homebrew release automation](distribution-plan.md#homebrew-release-updates).

## Downloadable tools

Open [release v1.0.0-alpha.2](https://github.com/oxide-plc/oxide-plc/releases/tag/v1.0.0-alpha.2)
and download your archive and `SHA256SUMS` into a new directory:

| Archive suffix | Native test platform / requirements |
| --- | --- |
| `x86_64-unknown-linux-gnu.tar.gz` | Ubuntu 22.04 x64; glibc 2.35 or newer |
| `x86_64-pc-windows-msvc.zip` | Windows x64; tested on Windows Server 2025, built with static MSVC CRT |
| `aarch64-apple-darwin.tar.gz` | Apple Silicon, macOS 15+ |

Windows ARM64 and Intel macOS downloads are not supplied. Platform tests are native
runner tests, not coverage of every Windows/macOS/Linux release.

On Linux, verify the selected archive with `sha256sum --check --ignore-missing SHA256SUMS`.
On macOS, use `shasum -a 256 <filename.tar.gz>` and compare the entire hash to the matching
line in `SHA256SUMS`. Then extract with `tar -xzf <filename.tar.gz>`.
On PowerShell, use `Get-FileHash .\<filename.zip> -Algorithm SHA256`, compare the hash,
and extract with `Expand-Archive .\<filename.zip> -DestinationPath .\oxideplc-tools`.
Angle-bracket names are placeholders: substitute the complete downloaded filename.

Add the extracted directory containing both executables to your user PATH, or run
`./oxideplc` (PowerShell: `.\oxideplc.exe`) there. Check `--version` before use.
Archives include a sample, Apache license/notices and `BUILD.json` with source
commit, tree, toolchain and payload hashes. Checksums identify published bytes;
byte-reproducible executable/archive builds are not claimed.

macOS binaries are not Developer ID signed or notarized. A browser download may
trigger Gatekeeper; after reviewing the source and checksum, use macOS's explicit
approval in System Settings → Privacy & Security if required. CI extraction does
not reproduce browser quarantine or establish a successful Gatekeeper approval.

The direct compiler and `cargo-oxideplc new` work without Rust/Cargo on PATH.
Adapter `check` and `build` require installed Rust/Cargo 1.95+ for offline metadata;
they do not execute the PLC input. Native support/macros are separate Rust dependencies.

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

The direct compiler does **not** install the `cargo oxideplc` adapter. Install it
separately, or use both tools from a downloadable archive:

```sh
cargo install cargo-oxideplc --version 1.0.0-alpha.2 --locked
cargo oxideplc --help
```

The [registry-only starter](../examples/registry-starter) uses
`oxideplc = "=1.0.0-alpha.2"`; its matching annotation macros resolve transitively.
Run its native tests and generate SCL using the commands in its README. Keep your
application's generated Cargo.lock and use `--locked` for subsequent builds.

For tool development from a trusted checkout:

```sh
git clone https://github.com/oxide-plc/oxide-plc.git
cd oxide-plc
cargo install --path crates/cargo-oxideplc --locked
```

Use [Cargo integration](cargo-integration.md) and [project templates](project-templates.md)
for package-relative source selection. The function-block scaffolder still requires
an explicit `--support-path`; use the registry starter for a project without local
first-party path dependencies.

For development without installing executables:

```sh
cargo run -p oxideplc-cli -- check examples/valid/motor_control.rs --target s7-1500
cargo run -p cargo-oxideplc -- --help
cargo xtask --help
```

The Rust library names are `oxide_compiler` (published compiler package) and
`oxideplc_cli` (shared CLI IO package). The native annotation support package
`oxideplc` is a different component, used by native applications rather than installed as a tool.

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
