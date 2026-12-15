# Changelog

## 1.0.0-alpha.3 (2026-12-15)

- Prepare the OxidePLC VS Code extension 0.1.0 prerelease for Marketplace, with the organization monogram, runtime-only VSIX and explicit compiler compatibility.
- Add packaged-extension inspection/tampering checks and disposable trusted/restricted host tests.
- Add main-only Marketplace OIDC publishing of the exact source-matching CI artifact.
- Align the five Rust packages at alpha.3; compiler semantics and JSON schema remain unchanged.

## 1.0.0-alpha.2

- Align all five product crates with exact first-party dependency versions and complete package notices.
- Publish native support, annotation macros and the Cargo adapter on crates.io.
- Add a registry-only Rust/SCL starter with native state-isolation tests.
- Extend the local editor handshake to alpha.2 while retaining alpha and alpha.1 support.

- Migrate compiler and native annotation parsing to syn 3 while retaining the
  documented language subset, receiver/safety restrictions and match-guard rejection.
- Reject parser extension data such as field defaults instead of silently omitting it;
  add compiler and native annotation regression coverage.

## 1.0.0-alpha.1

- Native downloadable compiler and Cargo adapter for Linux x64, Windows x64 and macOS ARM64.
- License notices, source/toolchain provenance, SHA-256 checksums and independent extraction smoke checks.
- Local VS Code integration accepts the reviewed alpha and alpha.1 CLI identities.
- Cargo/Homebrew remain on 1.0.0-alpha; native support and macros remain source-only.

## 1.0.0-alpha

Initial alpha source baseline for a bounded Rust-to-PLC compiler.

- Static Rust subset analysis, located diagnostics and deterministic typed IR.
- Experimental Siemens SCL and generic scalar IEC Structured Text output.
- Selected bounded records, arrays, enums, specialization and static repeats.
- Documented function-block/instance-DB source forms and explicit native/IR models.
- CLI, Cargo integration/templates, structured reports/maps and local editor support.
- Direct CLI package named `oxideplc-cli` to avoid a registry collision; the command is `oxideplc`.
- Focused compiler/native/CLI/consumer tests and development verification tooling.
- Apache-2.0 licensing, ordinary open-source contributions and proprietary-output permissions.

This is prerelease software, not final 1.0. TIA/PLCSIM/vendor/runtime and physical
hardware compatibility remain unvalidated. Physical mappings, production readiness
and safety certification are not claimed. Windows raw executable reproducibility
is unestablished. See the [roadmap](docs/roadmap.md) and [limits](docs/target-platforms.md).
