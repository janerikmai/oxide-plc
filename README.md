# OxidePLC

**Compile bounded Rust into reviewable PLC source.**

Try the [browser playground](https://oxide-plc.github.io/) to generate PLC source
and simulate the tank controller, or find installation steps on the project site.

OxidePLC is an experimental compiler for a restricted subset of ordinary
Rust. It checks source, lowers it into typed IR and emits readable Siemens SCL
or scalar IEC Structured Text. Current version: **1.0.0-alpha.3**.

OxidePLC is licensed under **Apache-2.0**. Commercial use and proprietary PLC
applications are allowed; using the compiler does not require publishing your
Rust application or generated SCL/ST. See [licensing and output permissions](LICENSING.md).

This is experimental alpha software. Generated source requires engineering review: TIA Portal, PLCSIM and physical hardware compatibility
remain unverified. There is no production-readiness or safety-certification claim.

## Quick start

Download **1.0.0-alpha.3** tools for Linux x64, Windows x64 or macOS ARM64 from
[GitHub Releases](https://github.com/oxide-plc/oxide-plc/releases/tag/v1.0.0-alpha.3).
Verify `SHA256SUMS`, extract the archive and add its directory to PATH. Each archive
includes `oxideplc` and `cargo-oxideplc`; the direct compiler needs no Rust installation.
See [platform requirements and extraction instructions](docs/installation.md#downloadable-tools).

All five Rust packages are published at alpha.3. Homebrew
release updates arrive through tested PRs in the project-owned tap.

On macOS, install the experimental alpha from the project-owned Homebrew tap:

```sh
brew install oxide-plc/tap/oxideplc
oxideplc --version
```

This builds from a checksum-pinned source commit and installs the Rust build
dependency through Homebrew; no prebuilt bottle is provided. See the
[tap and its installation checks](https://github.com/oxide-plc/homebrew-tap).
Alternatively, with Rust **1.95+** and Cargo installed, use the published
[`oxideplc-cli`](https://crates.io/crates/oxideplc-cli) prerelease:

```sh
cargo install oxideplc-cli --version 1.0.0-alpha.3 --locked
oxideplc --version
```

For a native Rust application that also emits SCL, start with the
[registry-only example](examples/registry-starter). Install the adapter with
`cargo install cargo-oxideplc --version 1.0.0-alpha.3 --locked`, then follow its
native test and PLC source-generation commands.

The executable is `oxideplc`. The unrelated crates.io package named `oxidec` is
not this project. See [installation and migration](docs/installation.md) for all
methods, Cargo adapter setup and editor paths, or the
[alpha.3 distribution record](docs/releases/1.0.0-alpha.3.md) for checksums/evidence.

The [VS Code extension](https://marketplace.visualstudio.com/items?itemName=oxide-plc.oxideplc) is available on the
prerelease channel. Install with `code --install-extension oxide-plc.oxideplc --pre-release`,
then set the reviewed absolute compiler path in user settings; see [editor setup](docs/vscode.md).

For source builds, install stable Rust **1.95 or newer**, Cargo, rustfmt and Clippy.
Windows MSVC builds also need the matching C++ build tools and Windows SDK; Windows ARM64
needs the ARM64 toolset. From the repository root:

```sh
cargo build --workspace --locked
cargo run -p oxideplc-cli -- check examples/valid/motor_control.rs --target s7-1500
cargo run -p oxideplc-cli -- build examples/valid/motor_control.rs --target s7-1500 --output motor_control.scl
```

The input must be a plain regular UTF-8 `.rs` file. Output is created exclusively:
choose a new path for each build or deliberately remove an earlier generated file.
Success exits 0, compiler/file errors exit 1, and CLI usage errors exit 2.

| Target | Output | Current scope |
| --- | --- | --- |
| `s7-1200` | `.scl` | Experimental SCL, including supported FB/DB and bounded value forms |
| `s7-1500` | `.scl` | Same supported source forms; no family-wide compatibility claim |
| `iec-st` | `.st` | Scalar ST core v1; aggregate/state forms are rejected |

For Cargo projects, see [project integration](docs/cargo-integration.md) and
[project templates](docs/project-templates.md). To install the CLI locally:

```sh
cargo install --path crates/oxideplc-cli --locked
oxideplc --help
```

The Cargo package is `oxideplc-cli`; the installed command is `oxideplc`.
The old `oxidec` name belongs to an unrelated crates.io project; this compiler
now uses `oxideplc` consistently. Update older executable paths in editor settings.

## From Rust to STEP 7 / TIA Portal

The intended workflow is **Rust source → generated SCL → manual engineering-tool
review and validation**. OxidePLC currently implements source generation; it does
not create a complete STEP 7 project, assign physical I/O, configure cyclic OBs
or download programs to a PLC.

After installing the CLI above:

1. Save the following supported Rust function as `motor.rs`:

```rust
pub fn motor_control(start: bool, stop: bool, fault: bool) -> bool {
    start && !stop && !fault
}
```

2. Check the source, then generate a new SCL file:

   ```sh
   oxideplc check motor.rs --target s7-1500
   oxideplc build motor.rs --target s7-1500 --output motor.scl
   ```

   Select `s7-1200` instead for that output profile. `motor.scl` must not already
   exist. Use the [documented Rust subset](docs/language-subset.md); ordinary Rust
   dependencies, arbitrary macros and hardware APIs cannot be compiled this way.

3. Review the generated SCL. The subsequent manual Siemens engineering work would
   be to import the external source into a suitable STEP 7 / TIA Portal project,
   generate and compile its blocks, and connect the function to the cyclic program
   and I/O. OxidePLC does not perform those steps.

4. Validate the compiled program and its behavior with the exact engineering
   software/CPU configuration, PLCSIM and an authorized hardware bench before any
   machinery use. See [target evidence](docs/target-platforms.md) and
   [safety boundaries](docs/safety.md).

**The generated-source import, TIA compilation and PLC runtime workflow is not yet
validated for OxidePLC.** The commands above demonstrate Rust-to-SCL generation,
not a verified end-to-end deployment procedure. No compatibility with every
STEP 7 version, CPU or firmware is implied.

### Generated SCL example

The compiler preserves Rust short-circuit evaluation using explicit temporaries
and branches. Actual SCL output for the example:

```pascal
// Generated by OxidePLC. Experimental; validate in TIA Portal before use.

FUNCTION "ox_motor_control" : Bool
VERSION : 0.1
VAR_INPUT
    v0 : Bool;
    v1 : Bool;
    v2 : Bool;
END_VAR
VAR_TEMP
    v3 : Bool;
    v4 : Bool;
END_VAR
BEGIN
    #v3 := #v0;
    IF #v3 THEN
        #v3 := (NOT #v1);
    END_IF;
    #v4 := #v3;
    IF #v4 THEN
        #v4 := (NOT #v2);
    END_IF;
    #ox_motor_control := #v4;
    RETURN;
END_FUNCTION
```

The generated SCL block’s `VERSION : 0.1` is block metadata, separate from the
compiler package version `1.0.0-alpha.3`.

## Supported behavior and boundaries

The compiler supports bool/i16 functions, initialized locals, mutation, branches,
nonrecursive calls and provably safe arithmetic. Selected bounded forms add Copy
records, fixed arrays, unit enums, finite const-length specialization and literal
static repeats. SCL additionally supports the documented function-block and
instance-DB source forms. See the [language subset](docs/language-subset.md) and
[semantic contract](docs/semantics.md) for exact acceptance and rejection rules.

Native/IR lifecycle, cyclic task, timer and counter models use explicit host calls.
Their physical export mappings remain unsupported. Source analysis never executes
submitted code, expands its macros or runs its build scripts. Native Cargo builds
and support macros are a separate trusted-code boundary.

## Development and verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

[Testing](docs/testing.md) covers documentation, minimum-Rust, native and editor
checks. CI configures Linux, Windows and macOS; inspect the exact commit's run
before treating a platform as passing. [Performance tooling](docs/performance.md)
can measure matching candidates locally; no measurement from a different source
version attests this tree. Windows raw executable reproducibility is unestablished.

## Documentation

Start with the [documentation index](docs/README.md) and [organization roadmap](docs/roadmap.md).

- [Architecture](docs/architecture.md), [API compatibility](docs/api-stability.md)
  and [diagnostics/source maps](docs/reporting.md).
- [Safety](docs/safety.md), [security](SECURITY.md) and [target evidence](docs/target-platforms.md).
- [Contributing](CONTRIBUTING.md), [testing](docs/testing.md) and [roadmap](docs/roadmap.md).

The [organization roadmap](docs/roadmap.md) schedules downloadable builds, crates.io
packages, Marketplace installation and later editor extraction.

Version milestones target actual package releases. This is an alpha toward 1.0;
final stable 1.0.0 remains gated and unreleased. The local extension is not published
to the VS Code Marketplace. No machinery deployment or broad vendor compatibility
is implied by a source release.
