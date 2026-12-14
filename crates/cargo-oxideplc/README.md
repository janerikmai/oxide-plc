# Cargo integration for OxidePLC

Create local PLC projects and check/build a bounded Rust subset using trusted,
offline Cargo metadata. Apache-2.0, Rust/Cargo 1.95+, edition 2024.

```sh
cargo install cargo-oxideplc --version 1.0.0-alpha.2 --locked
cargo oxideplc new motor --target s7-1500
cd motor
cargo test --offline
cargo oxideplc check
cargo oxideplc build
```

The adapter installs `cargo-oxideplc` for `cargo oxideplc`; the direct `oxideplc`
command is installed separately with `cargo install oxideplc-cli --version
1.0.0-alpha.2 --locked`.

Project creation only writes files: it does not invoke Cargo/Git, resolve/download
dependencies, run build scripts or execute PLC input. Scalar templates have no
support dependency. The function-block template keeps its explicit local
`--support-path` requirement; for applications without a source checkout, use the
[registry-only starter](https://github.com/oxide-plc/oxide-plc/tree/main/examples/registry-starter)
with `oxideplc = "=1.0.0-alpha.2"`.

Check/build use `cargo metadata --offline --no-deps` to select the source, then the
shared compiler pipeline; analysis never expands input macros or runs input builds.
Native application builds/tests are separate trusted execution. Review generated
source and choose new output paths; existing output is refused.

Targets: experimental `s7-1200`/`s7-1500` SCL and scalar `iec-st`. This generates
source, not a complete STEP 7 project or PLC deployment. TIA/PLCSIM/hardware,
production readiness and industrial safety remain unvalidated. Proprietary PLC
applications and generated SCL/ST are permitted. See
[installation](https://github.com/oxide-plc/oxide-plc/blob/main/docs/installation.md)
and [template behavior](https://github.com/oxide-plc/oxide-plc/blob/main/docs/project-templates.md).
