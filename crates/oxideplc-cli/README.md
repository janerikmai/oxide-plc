# OxidePLC CLI

Cargo package: `oxideplc-cli`. Executable: `oxideplc`. Shared Rust library:
`oxideplc_cli`. Apache-2.0, Rust 1.95+, edition 2024.

After this prerelease is published, install the exact alpha explicitly:

```sh
cargo install oxideplc-cli --version 1.0.0-alpha --locked
oxideplc --version
oxideplc check motor.rs --target s7-1500
oxideplc build motor.rs --target s7-1500 --output motor.scl
```

Targets: `s7-1200`, `s7-1500`, and scalar `iec-st`. Inputs must be regular UTF-8
Rust files; output creation refuses existing paths. Analysis does not execute
submitted PLC Rust. This is source generation, not a PLC download or complete
STEP 7 project. The Cargo adapter is a separate package/tool.

Experimental alpha: TIA import/compilation, PLCSIM and hardware are unvalidated;
no industrial safety or production-readiness claim. Read the
[project documentation](https://github.com/oxide-plc/oxide-plc#readme).
The old `oxidec` package/command is an unrelated registry project, not this CLI.
Update older scripts and user-only editor compiler paths to `oxideplc`.
The package includes build sources and notices; repository-only CLI fixtures/tests
remain available in the linked source repository.
