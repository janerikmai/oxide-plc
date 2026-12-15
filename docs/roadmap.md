# OxidePLC organization roadmap

Current compiler/workspace release: **1.0.0-alpha.3**. Organization:
[oxide-plc](https://github.com/oxide-plc). Main repository:
[oxide-plc/oxide-plc](https://github.com/oxide-plc/oxide-plc).

This is the public plan for Community development, distribution and repository
ownership. Each milestone targets a real release version. Versions are targets,
not dates or proof of readiness; a milestone closes only when its exit criteria
are met. Roadmap changes alone do not publish artifacts. Initial direct-CLI crates.io and Homebrew distribution shipped early in
1.0.0-alpha; that scope covers the compiler and CLI, not the broader support/Cargo
package rollout completed in alpha.2.

## Release milestones

| Target version | Outcome | Exit criteria | State |
| --- | --- | --- | --- |
| **1.0.0-alpha** | Public source alpha | Organization-owned Apache-2.0 source, onboarding, explicit target limits, compiler/native/CLI tests and host CI | Completed; compiler/CLI published on crates.io and source-built Homebrew tap verified |
| **1.0.0-alpha.1** | Downloadable compiler tools | Native Linux x64, Windows x64 and macOS ARM64 archives; checksums/notices; clean-machine smoke tests; owner-approved GitHub prerelease | Completed; [published archives and native verification](releases/1.0.0-alpha.1.md) |
| **1.0.0-alpha.2** | Complete crates.io package family | Publish native support/macros and the Cargo adapter after packaging checks; test a registry-only starter project and family upgrades | Completed; [five published crates, registry starter/upgrade checks and native downloads](releases/1.0.0-alpha.2.md) |
| **1.0.0-alpha.3** | Installable VS Code integration | Marketplace publisher/extension identity, reviewed VSIX, trusted/restricted host tests and documented compiler compatibility; first extension prerelease **0.1.0** | Completed; compiler packages/downloads/Homebrew and Marketplace 0.1.0 with verified gallery installation; [alpha.3 release record](releases/1.0.0-alpha.3.md); extension stays in the main repository |
| **1.0.0-alpha.4** | Independent editor maintenance | Extraction criteria below met; extension moves to `oxide-plc/vscode-oxideplc`; standalone CI, issue routing and compatibility checks; extension prerelease **0.1.1** | Planned; extract only if ready |
| **1.0.0-beta.1** | Evidence-backed vendor profiles | Documented alpha feedback disposition; exact STEP 7/TIA import/compile profiles and PLCSIM behavior for the advertised subset; remaining gaps explicitly excluded | Gated on access to licensed engineering tools and validation evidence |
| **1.0.0-rc.1** | Stable release candidate | Required vendor, isolated hardware and release evidence complete for the proposed stable scope; API/install/upgrade checks, exact artifacts and remaining exclusions reviewed | Gated; current software CI is insufficient |
| **1.0.0** | Scoped stable Community release | RC evidence accepted, public compatibility/support statement, reviewed artifacts and owner release approval | Gated; not a safety certification or general production-readiness claim |

The extension versions above are separate from compiler versions. VS Code uses
numeric `major.minor.patch` versions with a prerelease channel; extension 0.1.0
uses that channel independently of compiler prerelease numbering. The exact CLI guard must be
updated and tested for each supported compiler candidate. See the
[distribution plan](distribution-plan.md) for packaging and compatibility details.

If editor extraction is not ready at alpha.4, keep the extension in the main
repository and retarget that work explicitly. Moving files is not a prerequisite
for Marketplace installation or vendor validation. Additional patch/prerelease
candidates may be scheduled to fix concrete problems; they require their own
changelog and compatibility review.

## Planned compiler maintenance

### syn 3 parser migration

**Target:** `1.0.0-alpha.2`. **Status:** Implementation and validation complete.
**Resolved blocker:** [syn 3 migration PR #2](https://github.com/oxide-plc/oxide-plc/pull/2).

PR #2 combines the syn 3 dependency upgrade with the required compiler and native
annotation macro migration. The roadmap change is merged; implementation and
validation evidence are maintained together on that PR. See the
[dependency review](dependencies.md#syn-3-parser-migration-2026-12-14).

Acceptance criteria:

- Adapt the compiler and trusted native annotation macros to the reviewed syn 3
  APIs, including match guards, function safety, item modifiers and receivers.
- Preserve the documented accepted Rust subset, rejection boundaries, located
  diagnostics, typed IR and deterministic SCL/ST output. Review newly parsed
  syntax explicitly and reject unsupported forms.
- Add focused regression tests for affected accepted constructs and rejection
  paths, especially match guards, unsafe declarations, impl modifiers and
  receiver forms. Compare generated output with the syn 2 baseline.
- Retain stable Rust 1.95 and edition 2024 compatibility. Pass formatting,
  Clippy, workspace tests, release builds, documentation, release CLI corpus,
  consumer-contract tests and native archive smoke checks on the supported hosts.
- Review dependency maintenance, MSRV, advisories, licenses and checksums; update
  lockfiles, applicable notices and [dependency decisions](dependencies.md).

Validation on 2026-12-14: stable and Rust 1.95 workspace suites each passed
162 tests (three intentional ignores); Clippy, release builds, documentation,
the CLI corpus, 14 editor consumer tests and the local macOS archive smoke passed.
A preserved syn 2 compiler matched 81 target checks across 27 tracked sources and
all 45 accepted builds, including structured reports, generated source and maps.
The implementation candidate passed [cross-platform compiler CI](https://github.com/oxide-plc/oxide-plc/actions/runs/49235112518),
[native archive builds and smoke checks](https://github.com/oxide-plc/oxide-plc/actions/runs/49235112357)
and [CodeQL](https://github.com/oxide-plc/oxide-plc/actions/runs/49235108730).
The final PR head must satisfy the same required checks before merging.
This closes the parser maintenance task; it does not publish alpha.2 or close
any vendor/hardware validation gate.

## Repository structure

| Repository | Purpose | When |
| --- | --- | --- |
| [`oxide-plc/oxide-plc`](https://github.com/oxide-plc/oxide-plc) | Compiler, CLI, Cargo integration, support crates, user/developer docs and current editor integration | Now; keep the Rust workspace together through this plan |
| `oxide-plc/.github` | Small organization profile pointing to the project, roadmap, contribution and security guides | Alongside alpha.1; create only with real profile content |
| `oxide-plc/vscode-oxideplc` | Independently released VS Code extension | Target alpha.4, after the extraction gate |
| Separate documentation, examples or Professional repositories | Only when there is maintained content, a distinct audience or a demonstrated release/access need | No committed version; no empty placeholder repositories |

Crates can be published from the shared Rust workspace. Neither crates.io nor
Marketplace publishing requires a separate GitHub repository per package.
A GitHub organization name does not reserve a crates.io name or Marketplace
publisher identity.

## When to extract the VS Code extension

Keep it in `editors/vscode` while compiler/report changes require frequent atomic
updates across the compiler and editor tests. Extract after all of these are true:

- A working extension prerelease has been packaged and exercised by alpha users.
- The CLI/report contract and compatibility policy are documented. Exact-version
  checking is acceptable initially; a broader supported range needs explicit tests.
- Editor CI can obtain reviewed compiler artifacts by immutable version/checksum
  and run consumer plus real host tests without a sibling source checkout.
- Compiler CI retains consumer-contract checks that catch changes affecting the
  released editor; neither repository silently relies on the other's latest main.
- A maintainer can own editor issues, releases, security updates and the publisher
  account independently of compiler releases.
- The move preserves relevant source history, Apache notices and stable publisher/
  extension IDs, with old-path links and issue-routing guidance updated.

Release the extension from the original repository first. At extraction, retain
its Marketplace identity so users receive an ordinary update rather than being
asked to install a duplicate extension. Keep compiler and extension version
numbers independent, with a tested compatibility table.

Initial distribution evidence is recorded in [the alpha distribution record](releases/1.0.0-alpha.md).

## Installation and publishing priorities

1. Make the current compiler easy to try using reviewed binary prereleases.
2. Make Rust consumers and CLI users install from crates.io without local paths.
3. Offer the editor through Marketplace, still using an explicitly selected local
   compiler; automatic compiler downloads are a separate future design decision.
4. Split editor ownership when its release process can stand alone.
5. Close the advertised vendor/runtime evidence gates before stable claims.

See the [distribution plan](distribution-plan.md) for concrete package order,
archive contents, release checks and the resolved `oxidec` naming collision.
GitHub CI artifacts are development outputs; they are not automatically endorsed
release downloads. Source availability and package publication do not establish
TIA/PLCSIM, hardware, timing or industrial safety validation.

## Current boundaries and future Professional edition

The alpha provides bounded Rust analysis, source-located diagnostics, deterministic
S7-1200/S7-1500 SCL and scalar IEC ST generation, Cargo/CLI tooling, local editor
integration and explicit native/IR models. TIA import/compilation, PLCSIM behavior
and physical PLC compatibility remain unvalidated. Physical lifecycle/task/I/O/
timer/counter mappings remain unsupported and must not be inferred from this plan.

Community remains Apache-2.0. A future Professional edition can add separately
licensed capabilities and support, but its scope and schedule are uncommitted.
Do not add speculative commercial code or weaken Community licensing to prepare
for it. See [licensing](../LICENSING.md), [target compatibility](target-platforms.md),
[language subset](language-subset.md) and [safety boundaries](safety.md).
