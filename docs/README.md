# Documentation

OxidePLC is experimental; the current source candidate is **1.0.0-alpha.3**. Start with the [root README](../README.md)
for setup and Rust-to-SCL commands, then the [organization roadmap](roadmap.md) for version milestones and repository plans.

- [Alpha.3 candidate and editor distribution](releases/1.0.0-alpha.3.md): current preparation gates.

## Using the alpha

| Topic | Guide |
| --- | --- |
| Install/upgrade the CLI and update old commands | [Installation and migration](installation.md) |
| Licensing and proprietary PLC applications | [License scopes and output permissions](../LICENSING.md) |
| Accepted syntax and behavior | [Language subset](language-subset.md), [semantics](semantics.md) |
| Targets and limits | [Backend capabilities](backend-capabilities.md), [target evidence](target-platforms.md), [scalar ST](iec-st.md) |
| Cargo projects | [Integration](cargo-integration.md), [templates](project-templates.md) |
| Native support and state | [Annotations](annotations.md), [function blocks](function-blocks.md), [instance DBs](data-blocks.md) |
| Bounded values | [Type mapping](type-mapping.md), [language subset](language-subset.md), [static repeats](loops.md) |
| Logical execution models | [Lifecycle](lifecycle.md), [cyclic scans](cyclic-execution.md), [timers](timers.md), [counters](counters.md) |
| Editor integration | [IDE setup](ide-setup.md), [VS Code commands](vscode.md), [native compatibility](native-compatibility.md) |
| Reports and maps | [Reporting contract](reporting.md) |

## Developing and validating

- [Architecture](architecture.md), [testing](testing.md) and [API compatibility](api-stability.md).
- [Trusted Publishing](trusted-publishing.md): token-free Cargo release credentials and verification.
- [Organization roadmap](roadmap.md) and [distribution plan](distribution-plan.md): builds, crates.io, Marketplace and editor extraction.
- [1.0.0-alpha.2 downloads](releases/1.0.0-alpha.2.md) and [initial crates/Homebrew publication](releases/1.0.0-alpha.md): artifacts and verification scope.
- [Performance reproduction](performance.md), [dependencies](dependencies.md) and [backend conformance](backend-conformance.md).
- [Security](../SECURITY.md), [safety](safety.md), [target compatibility](target-platforms.md) and [third-party notices](../THIRD_PARTY_NOTICES.md).

Generated examples/model snapshots live under `snapshots/` and are tested. Native/IR
models, generated source, independent syntax/software checks and physical hardware
validation are distinct evidence levels. No vendor/hardware pass or release
approval is inferred from a snapshot, workflow or test configuration.
