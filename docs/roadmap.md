# Roadmap

Current project version: **1.0.0-alpha**. OxidePLC is an experimental compiler for
bounded Rust source and reviewable PLC source generation. This roadmap starts
with the alpha and describes future package releases, not past development tasks.

## 1.0.0-alpha — current

- Bounded Rust analysis, source-located diagnostics and deterministic output.
- Experimental S7-1200/S7-1500 SCL and scalar IEC Structured Text generation.
- CLI, Cargo integration, local templates and local VS Code integration.
- Explicit native/IR models for state, lifecycle, tasks, timers and counters.
- Compiler/native tests and local host-build evidence with documented limits.

TIA import/compilation, PLCSIM behavior and physical PLC compatibility are not yet
validated. Physical lifecycle/task/I/O/timer/counter mappings remain unsupported.
The VS Code extension is local; Marketplace installation is not available.

## Toward stable 1.0.0 — planned

- Validate Rust-to-SCL import and compilation in an authorized STEP 7/TIA Portal
  environment, recording exact software, CPU and firmware profiles.
- Compare behavior in PLCSIM and on authorized isolated hardware, including the
  required lifecycle, I/O, timing and endurance studies.
- Validate any advertised additional vendor profiles in their actual environments.
- Improve onboarding, supported workflows, compatibility and installation based on
  real alpha use; record breaking prerelease changes explicitly.
- Finalize names, licensing, support scope, exact candidate artifacts and release
  approval before making a stable-release claim.

Intermediate alpha/beta/RC identifiers will be assigned to concrete candidates as
needed. No dates or automatic release sequence are promised. A version number
cannot establish safety certification, production readiness or vendor compatibility.
See [supported targets](target-platforms.md), [language subset](language-subset.md)
and [safety boundaries](safety.md) for the current limits.
