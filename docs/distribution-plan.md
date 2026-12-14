# Distribution plan

**Distribution status and plan.** All five product crates and native downloads
are published at **1.0.0-alpha.2**. The project-owned
[Homebrew tap](https://github.com/oxide-plc/homebrew-tap) installs the direct compiler
from a reviewed source commit and checksum; release updates arrive through tested
PRs. See [alpha.2 publication evidence](releases/1.0.0-alpha.2.md),
[the initial package record](releases/1.0.0-alpha.md) and
[the first native release](releases/1.0.0-alpha.1.md).
The editor still uses local publisher metadata. Later distribution work follows
the [organization roadmap](roadmap.md).

## Alpha.1: binary prereleases

The published native build-and-run profiles are:

| Host | Rust target | Archive |
| --- | --- | --- |
| Linux x64 | `x86_64-unknown-linux-gnu` | `.tar.gz`; Ubuntu 22.04, glibc 2.35+ |
| Windows x64 | `x86_64-pc-windows-msvc` | `.zip`; Windows Server 2025 tested; static MSVC CRT |
| macOS ARM64 | `aarch64-apple-darwin` | `.tar.gz`; macOS 15+; no Developer ID signing/notarization |

Ship the `oxideplc` and `cargo-oxideplc` executables together with LICENSE, NOTICE,
applicable third-party notices, version/target details and concise installation
instructions. Record the source commit, lockfile, toolchain and SHA-256 checksums.
Test the extracted archive in a clean environment: version/help, accepted and
rejected PLC inputs, exclusive output behavior, and an external Cargo project.
Declare architecture/OS coverage explicitly; a Windows x64 run is not Windows
ARM64 evidence. Add macOS x64/Linux ARM64/Windows ARM64 only with their own build
and native smoke-test evidence. Signing/notarization status must be stated honestly.

A release workflow should build/test on pull requests without publication rights.
Only an approved release candidate may upload its reviewed artifacts as a GitHub
prerelease. Keep immutable versioned downloads and hashes; do not make a mutable
`latest` artifact the editor's test dependency.

The unprivileged download workflow builds and independently smoke-tests each
archive; publication was a separate owner-authorized GitHub API operation. The
prerelease tag points to the tested source commit. Developer ID signing/notarization
and browser-quarantine approval remain outside the verified scope.

## Alpha.2: crates.io packages

Registry names checked through the crates.io API on **2026-12-13**:

| Package role | Candidate registry name | Observation / required action |
| --- | --- | --- |
| Compiler library | `oxide-compiler` | Published 1.0.0-alpha; owner/checksum verified |
| Annotation macros | `oxideplc-macros` | No package found at the check; recheck before release |
| Native support | `oxideplc` | No package found at the check; recheck before release |
| Direct CLI and shared IO library | `oxideplc-cli` | Published 1.0.0-alpha; executable `oxideplc`; owner/checksum verified |
| Cargo adapter | `cargo-oxideplc` | No package found at the check; recheck before release |
| Development harness | `xtask` | Keep unpublished |

`oxidec` is already registered by an unrelated project:
[existing crate](https://crates.io/crates/oxidec),
[upstream repository](https://github.com/mrtnvgr/oxidec).
The local naming blocker is resolved: the direct CLI package/directory is now
`oxideplc-cli` / `crates/oxideplc-cli`, the executable is `oxideplc`, and the Rust
library is `oxideplc_cli`. Cargo adapter dependencies, editor version checks,
benchmark tooling, examples and tests use the new names. The Cargo adapter remains
`cargo oxideplc`. No legacy `oxidec` alias is installed. Existing users must update
shell commands and the user-only editor compiler path; see
[the migration note](api-stability.md#alpha-package-and-command-naming-migration).

The first-party name is not reserved by a missing API record. Recheck registry
ownership and any future Homebrew formula name before publication. The project-owned Homebrew tap supplies the reviewed direct-compiler release;
it does not reserve a homebrew-core short name. Registry
availability is not trademark clearance, and GitHub organization names are separate
from package/publisher names.

Publish in dependency order: compiler library and macro crate first, native
support and direct CLI next, then the Cargo adapter. Review dev-dependencies too:
native support's tests also depend on the compiler library. Complete the following
before enabling publication for the selected five product packages:

- Add reviewed registry version requirements alongside workspace paths, including
  prerelease compatibility and the renamed CLI dependency. Update workspace/
  template/editor versions and lockfiles consistently.
- Add descriptions, repository/readme metadata and appropriate discovery fields.
  Include license/NOTICE/third-party material in every distributable package.
- Inspect package file lists for required embedded templates, notices and test
  resources, and for accidental private/history/build files.
- Verify package builds outside this checkout. Arrange a controlled staging/local
  registry when first-party dependencies are not published yet; a path-based build
  or a dry run that cannot resolve those dependencies is not registry evidence.
- Run packaging/publish dry runs, checks and owner review for the exact versions.
  Publish dependency packages first, then verify registry resolution before each
  dependent publication. Use narrowly scoped release credentials or supported
  trusted publishing, with explicit release approval.
- Verify installation in a fresh environment and build a registry-only native
  example. Keep the existing explicit local-support template behavior until a
  separately implemented registry template option is tested and documented.
- Establish individual/team ownership and recovery access for the actual packages;
  publishing under an organization-owned repository does not configure this itself.

Crate versions cannot be overwritten after publication. Recheck names, contents
and permissions immediately before the first publish. See the official
[Cargo publishing guide](https://doc.rust-lang.org/cargo/reference/publishing.html)
and [path plus registry dependencies](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#multiple-locations).

## Alpha.3 and alpha.4: extension releases

Choose an available permanent Marketplace publisher and extension ID before the
first upload; a GitHub transfer alone does not establish that publisher. Replace
the local/private manifest identity, add production README/icon/repository/support
metadata and inspect the packaged VSIX. Package only required runtime assets.

Target extension **0.1.0** on the prerelease channel with compiler
**1.0.0-alpha.3**, then **0.1.1** with **1.0.0-alpha.4** for the extraction candidate.
These are proposed compatible pairs; neither is supported or published yet. Do
not reuse the current compiler-style `1.0.0-alpha` as a Marketplace version.
Marketplace uses numeric versions plus a separate prerelease channel. Any future
stable editor channel needs a deliberate version/update strategy.

Before each release, record the exact supported compiler versions and JSON schema,
and test compatible plus deliberately incompatible/missing/malformed tools,
trusted and restricted profiles, Unicode navigation, cancellation, bounded capture
and local-path guards. Exercise the packaged VSIX against reviewed real compiler
binaries on advertised hosts. Installing the extension does not install Rust or
the compiler; keep the explicit user-selected executable unless a separately
reviewed installation mechanism is added.

At extraction, preserve the publisher/extension ID and relevant source history;
move editor CI and releases to `oxide-plc/vscode-oxideplc`, update repository/support
links and retain compiler-side consumer checks. Extract only after the
[roadmap's readiness criteria](roadmap.md#when-to-extract-the-vs-code-extension)
are met. Use the supported publishing authentication for the chosen workflow;
no publisher, credentials, CI permissions or external listing is created here.
See the official [extension publishing guide](https://code.visualstudio.com/api/working-with-extensions/publishing-extension).

## Evidence and approval

Each published candidate needs exact source/version/host identity, current checks,
package/artifact review, licenses/notices and advisory/secret scan results, install/
upgrade instructions, known exclusions and owner authorization. Publishing an
experimental alpha can precede vendor/hardware validation when those limits are
explicit. The separate [stable release gates](roadmap.md#release-milestones) still
require their advertised vendor, simulation and hardware evidence.

## Initial direct-CLI publication

Owner-selected early distribution published the **1.0.0-alpha** compiler and
`oxideplc-cli` packages, before the broader alpha.2 registry milestone.
Only these two packages enable crates.io publication; the Cargo adapter, support
crates and development harness remain unpublished. The CLI has an exact registry
version requirement for the compiler. Package allowlists include source and
licenses/notices, while upstream integration fixtures stay in the repository.
The full upstream regression suite is run separately from package verification.

The organization-owned Homebrew tap is published under
`oxide-plc/homebrew-tap`, using reviewed source commit `332a84d` and its SHA-256 checksum.
It does not reserve a homebrew-core short name. The explicit install is
`brew install oxide-plc/tap/oxideplc`; initial macOS installation/smoke checks passed.
The two crates are now published and owned by `janerikmai`; this does not
reserve names for the remaining packages.

## Homebrew release updates

`.github/workflows/homebrew.yml` runs for published stable releases and prereleases.
It can also be dispatched manually with an existing published `v<version>` tag to
retry or backfill an older release. It uses trusted tooling from the default branch,
resolves the tag to its immutable commit, downloads that exact source archive,
and reads its Cargo metadata offline without building the released project.

The offline Rust `xtask homebrew prepare` helper validates the published upstream
release, tag, CLI package version/binary and current formula layout. It computes
SHA-256 over the downloaded archive, generates the version/commit/checksum update,
rejects changed source for an existing version and skips downgrades or already
current versions. Unexpected manual formula changes require template review.
The formula template is included in development-tool source fingerprints.

The workflow creates or reuses one draft PR per version in
`oxide-plc/homebrew-tap`. It never pushes to tap main or merges a PR. The tap's
`Homebrew formula` workflow checks style, installs from source and verifies the
exact executable version, successful SCL generation and recursion rejection on
macOS. These checks are a merge gate; a maintainer marks the draft ready and merges
only after review and passing CI. No Linux Homebrew coverage or prebuilt bottle
is implied.

### Credential setup and retry

The main repository's read-only `GITHUB_TOKEN` cannot write to the separate tap.
Configure an Actions secret named **HOMEBREW_TAP_TOKEN** in `oxide-plc/oxide-plc`:
a fine-grained GitHub token with resource owner `oxide-plc`, repository access only
to `homebrew-tap`, and **Contents: read/write** plus **Pull requests: read/write**.
Use an expiration and rotate it before expiry. A dedicated GitHub App installation
token with equivalent scope is another option when its generation is configured.
Do not store a broad owner token or paste credentials into issues or logs.

The scoped token permits normal PR-triggered tap tests. The main repository token
and PR workflows retain their read-only defaults; the updater runs only on release
publication or an explicit workflow dispatch. Credentials are not persisted by
checkout. Missing or expired tap credentials fail the update visibly; repair the
secret and dispatch the same published tag again. A repeated run reuses a matching
open PR, can recover an empty newly created branch, and refuses to overwrite a
changed update branch or automatically reopen a closed PR.

For old tags created before this workflow existed, use workflow dispatch from
main. Creating a release through another workflow's `GITHUB_TOKEN` may suppress
its release event; the publishing workflow must explicitly dispatch this updater
in that case. Existing owner/API-created release publications trigger the normal
published event. Formula updates retain Apache notices and install the direct
compiler only; Cargo adapter/editor distribution remains separate.

## crates.io publishing credentials

[Trusted Publishing](trusted-publishing.md) binds the five product crates to the
main-only `publish.yml` workflow and `crates-io` environment. Run its default
`verify` mode to test OIDC and existing package hashes without uploading. Future
publication requires an explicit `publish` dispatch for an immutable, tested tag;
no long-lived Cargo publishing token is stored in repository secrets.
