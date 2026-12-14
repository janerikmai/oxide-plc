# Cargo check and build integration

The published `oxideplc-cli` package and Homebrew formula install the direct
`oxideplc` compiler only. Install the `cargo oxideplc` adapter separately using the command below.
These commands use the [published alpha.2 release](releases/1.0.0-alpha.2.md).
See [installation and command names](installation.md).


The compiler supports `cargo-oxideplc`, delegating to the existing compiler
library and oxideplc's shared bounded file handling. It generates source through the selected SCL/ST emitter;
it does not build the native project or deploy PLC code.

## Install and invoke locally

```sh
cargo install cargo-oxideplc --version 1.0.0-alpha.2 --locked
cargo oxideplc check --manifest-path path/to/Cargo.toml --target s7-1500
cargo oxideplc build --manifest-path path/to/Cargo.toml --target s7-1500
```

Without installation, use `cargo run -p cargo-oxideplc -- check ...`. Both direct
`cargo-oxideplc check` and Cargo's extra `oxideplc` dispatch argument are supported.
Installation builds trusted tool code; it is separate from project analysis.
The `new` command creates [project templates](project-templates.md); it does not publish packages.

## Package metadata

```toml
[package.metadata.oxideplc]
target = "s7-1500"
source = "src/plc.rs"
output-dir = "build/plc"
strict = true
```

| Setting | CLI override | Default / rule |
| --- | --- | --- |
| target | `--target s7-1200`, `--target s7-1500` or `--target iec-st` | Required from metadata or CLI; this is a PLC source profile, not a Rust target triple |
| source | `--source relative/file.rs` | Unique ordinary Cargo lib/bin source; otherwise explicit selection required |
| output-dir | `--output-dir relative/directory` | `build/plc`, under selected package |
| strict | None | Always strict; only true is accepted if specified |

CLI values override well-formed package metadata. Invalid metadata types, unknown
keys/targets, traversal paths or strict=false remain errors even if an override
would mask them. No workspace.metadata inheritance, environment-based project
settings, Cargo metadata feature flags or implicit target fallback is defined.
Metadata outside package.metadata.oxideplc is ignored by OxidePLC.

`--package NAME` selects an exact workspace member. Otherwise the nearest or
explicitly selected package manifest wins; a virtual workspace with one member
selects it. A virtual workspace with multiple members is ambiguous and requires
--package. Cargo default-members do not silently select a PLC source. --manifest-path
is interpreted relative to the invocation directory; source and output-dir are
relative to the selected package, including CLI overrides. Auto source selection
requires exactly one ordinary lib/bin target, ignoring tests/examples/build-script
and proc-macro targets. Explicit source still must be in a valid Cargo project.
The selected .rs file must contain the documented self-contained compiler subset;
Cargo discovery does not add general module/dependency resolution to the language.

Build writes `<package-name>.scl` for S7 targets or `<package-name>.st` for the
scalar `iec-st` profile in the output directory. It creates missing
output directories only after successful compilation. Existing output is refused;
use a new directory or deliberately remove an old generated file. Check writes
no output and creates no output directory. Invalid source cannot create output.
Exit 0 means success, 1 means discovery/configuration/compiler/I/O failure, and
2 means command-line usage failure.

## Discovery and security boundary

The adapter runs reviewed cargo_metadata 0.23.1 with exactly offline, no-deps
metadata discovery (`cargo metadata --format-version 1 --no-deps --offline`).
It never runs cargo check/build/test, expands input macros, invokes build scripts,
resolves registry dependencies or requires a project lockfile. Tests verify a
missing registry dependency, failing build script and unbuildable procedural-macro
dependency do not prevent analysis of a valid selected source or get executed.
No Cargo.lock/target directory is created in that fixture.

Cargo itself and the invoking CARGO/PATH/toolchain/configuration are trusted
external tooling, not sandboxed input execution. Rustup toolchain setup or hostile
replacement of Cargo is outside this guarantee; use an installed trusted Cargo.
The core compiler remains independent of Cargo and receives only bounded text.
Metadata process output/manifest traversal do not gain the compiler's input-size
or wall-clock guarantees; large/blocked projects may need process isolation.

Source and output-dir must be package-relative without parent traversal or
absolute roots. Existing symlink components, including dangling links, are
rejected; source must be a plain regular .rs file and retains the 256 KiB read
limit before UTF-8 conversion. Output uses the same exclusive creation and
ordinary partial-write cleanup as oxideplc. These are checks in an owned filesystem
namespace, not an atomic defense against concurrent path swaps, crash durability
or a blocked/network filesystem. No filename or output path comes from PLC source
annotations. Metadata paths are explicit project configuration, distinct from
uninterpreted annotation options.

## Evidence and limits

The compiler rechecked discovery using a configured rustc-wrapper marker: offline
`--no-deps` metadata did not invoke it. This controlled probe does not make Cargo,
its configuration, toolchain or environment untrusted-safe. Final diagnostic/path
output neutralizes terminal and bidi controls. See the [validation scope](testing.md).

## Generic ST target

`target = "iec-st"` in package metadata or `--target iec-st` selects ST core v1.
CLI overrides still take precedence over valid metadata. Unknown target values
fail instead of falling back. All type/state exclusions are checked before any
output directory is created; output remains exclusive and package-contained.
See the [profile and independent validation](iec-st.md). Cargo metadata discovery
remains offline/no-deps; no validator or native build is invoked by this adapter.

## Structured reports and explicit source maps

Both subcommands accept `--message-format text|json`; only build accepts
`--source-map`, which replaces the stdout success report with a versioned JSON map
after exclusive source creation. [Reporting](reporting.md) documents schema and
privacy. Source identity is selected package name plus relative source path, not
the canonical absolute IO path. Different package/--source invocations identify
multiple files separately; no module resolution or multi-file linking is added.
Operational JSON is deliberately generic; select text for detailed Cargo/OS errors.
No sidecar file, native build, external validator or automatic upload is invoked.

## Explicit local project creation

`cargo oxideplc new plant --target iec-st` creates a standalone private scalar
project without running Cargo or Git. Function-block templates require an explicit
local support path and S7 target. Existing destinations are refused. See
[templates and trust boundaries](project-templates.md) for complete commands,
restrictions, native verification and failure behavior.
