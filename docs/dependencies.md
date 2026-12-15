# Dependencies and licensing

The workspace uses stable Rust 1.95 or newer, edition 2024 and Cargo resolver 3.
All five product crates are enabled for the owner-requested alpha.2 publication;
`xtask` remains nonpublishable. No registry dependencies are added by this rollout.
Each product package includes the Apache license, NOTICE and third-party notices. First-party
code is [Apache-2.0 licensed, with proprietary-output permissions](../LICENSING.md).
[Third-party notices](../THIRD_PARTY_NOTICES.md) record separate dependency grants.

## Dependency roles

| Dependency family | Purpose |
| --- | --- |
| syn / proc-macro2 | Standard Rust syntax and source spans; semantic validation remains first-party |
| clap / derive support | CLI argument parsing |
| serde / serde_json / derive support | Explicit structured reports and Cargo metadata handling |
| cargo_metadata / camino and supporting types | Trusted offline no-deps Cargo project discovery |
| Standard library | File/process boundaries, synchronization, deterministic output and test assertions |

Cargo.lock records the exact registry graph and checksums, including target-specific
transitive dependencies. Use `cargo tree --workspace --locked` to inspect the
current graph. Derive macros and dependency build scripts execute only during
trusted native builds, never from PLC compiler input. Cargo/toolchain/configuration
and wrappers are trusted tooling, not a sandbox.

## Maintenance policy

For dependency changes, review necessity, maintenance, compatible stable/MSRV,
checksums, licenses/notices and build-script/proc-macro behavior. Prefer existing
standard-library or workspace capabilities where sufficient. Use the committed
lockfile for tests and builds; do not silently loosen versions to bypass a failure.
Run `cargo audit --deny warnings` with a current RustSec database when the tool is
installed, and record its actual result. An advisory scan is dated evidence, not
proof against unknown vulnerabilities.

Selected notices use MIT where the published alternatives permit it; unicode-ident
also has a Unicode-3.0 obligation. Recheck the exact selected package license files
when changing dependencies and retain applicable notices in any approved artifact.
Future commercial terms, names and distribution remain owner decisions.

Development tools use the nonpublishable `xtask` Rust package and Node for extension
checks; Python and pip/npm dependencies are not needed. An external
ST development validator is optional, not a product dependency or bundled binary.
Its unresolved advisory limits remain documented in [the ST guide](iec-st.md).


## Rust development harness dependencies

`xtask` reuses clap and serde_json. Its additional dependencies are confined to
trusted local development tooling; compiler/product packages do not depend on them:

| Package (locked) | Decision |
| --- | --- |
| semver 1.0.28 | Already locked through cargo_metadata; reused directly by the offline Homebrew release preparer to validate tags and prevent downgrades. MIT selected; MSRV 1.68. No new registry package or product dependency. |
| sha2 0.11.3 | RustCrypto SHA-256 for provenance and output identity; default features disabled to omit unused OID support. MIT selected; MSRV 1.88. |
| tempfile 3.27.0 | RAII temporary capture files and disposable projects/profiles; avoids output-pipe deadlocks and hand-written temporary name handling. MIT selected; MSRV 1.63. |
| wait4 0.2.0 | Safe API over per-child Unix wait4 and Windows retained-handle PeakWorkingSetSize. MIT; MSRV 1.95. Exact pin because process lifecycle/accounting is methodology-critical. Source reviewed for specific-child reaping, EINTR handling, Darwin/Linux unit conversion and Windows handle lifetime. Zero/unavailable counters remain unavailable; unsupported platforms do not use cumulative fallback accounting. |

These actively published registry versions and their manifests/source were reviewed
on 2026-12-13. `wait4` is a small, less widely used dependency: retain its focused
allocation-isolation and timeout tests when updating. No first-party unsafe code
is introduced; dependencies encapsulate platform FFI as the standard library does.
The locked added transitive graph selects MIT grants, including platform-specific
packages; its full texts are in the third-party notices. Registry checksums are
locked. cpufeatures, getrandom, libc and rustix run trusted dependency build scripts
for platform/configuration detection, not PLC input. No new input macros, network
calls or tool downloads occur in harness commands. Cargo can fetch dependencies
when building the trusted harness; use `cargo --offline xtask ...` with cached
packages when an entirely offline invocation is required.

Unit/methodology tests run in ordinary workspace CI on Linux, macOS and Windows.
Actual rust-analyzer and VS Code host checks remain explicit commands requiring
installed executables; automated framing tests are not evidence of an editor run.

On 2026-12-13, `cargo audit --deny warnings` passed for this migration's lockfile:
zero advisories and warnings, RustSec database commit
`9af89d8dc6de67777f9d58b78106c8add835ea2b` (updated 2026-12-11).
This is dated dependency evidence, not release authorization.


The first-party direct CLI package is `oxideplc-cli`, its library is
`oxideplc_cli`, and its executable is `oxideplc`. This naming change introduces
no registry dependencies and leaves the selected dependency graph unchanged.

Native download packaging reuses the existing Rust dependencies and the host's
`tar` (`System32/tar.exe` on Windows). No archive library or Python runtime is
added. The unprivileged download workflow builds with Rust 1.95.0 and pins official
checkout/upload/download actions by full commit. Build and extraction/smoke jobs
run separately; publishing remains a separate owner-authorized operation.

## syn 3 parser migration (2026-12-14)

[PR #2](https://github.com/oxide-plc/oxide-plc/pull/2) adopts syn **3.0.10** for
compiler parsing and trusted native annotation macros. The
[upstream migration notes](https://github.com/dtolnay/syn/releases/tag/3.0.0)
were reviewed alongside the downloaded source and crates.io metadata. The
release is maintained, not yanked, declares Rust **1.71**, and retains
`MIT OR Apache-2.0`; MIT remains the selected dependency grant. Its MIT text
matches the previous version byte for byte. Registry checksum:
`4ae9ccbea3a7b0b09443036490c8f34a8b1b760fd345e5c0dae0aac718faea79`.

This consolidates the existing syn 2/syn 3 graph onto one syn 3 version: **55**
registry packages, with no added registry dependencies. Root and IDE-example
lockfiles are updated; root/compiler/CLI notices remove the unused syn 2 grant.
Syn has no build script. Its existing proc-macro2/quote/unicode-ident dependencies
and the trusted native-build boundary are unchanged. Compiler analysis still
parses input as data and never expands input macros or runs input build scripts.

Safety qualifiers require `Safety::Default`; cycles require only the ordinary
lifetime-free `&mut self` receiver. Match guards remain rejected after their move
to `Pat::Guard`. Modifier `require_empty` checks and a syntax-extension validation
pass prevent newly represented data, including field defaults and type attributes,
from being silently discarded. Unsupported syntax newly recognized by syn may now
produce a located unsupported-construct diagnostic instead of a parse error;
it does not become an accepted compiler feature. Existing tracked example reports,
generated source and maps were compared against a preserved syn 2 compiler:
27 tracked source files, 81 target-profile checks and 45 accepted builds matched
exactly, including structured diagnostic reports and source maps. Local stable
and Rust 1.95 workspace suites each passed 162 tests (three intentional ignores);
formatting, Clippy, release builds, documentation, the separately invoked CLI
corpus and 14 editor consumer tests also passed. Linux, Windows and macOS
[compiler CI](https://github.com/oxide-plc/oxide-plc/actions/runs/49235112518),
[native archive build/smoke checks](https://github.com/oxide-plc/oxide-plc/actions/runs/49235112357)
and [CodeQL](https://github.com/oxide-plc/oxide-plc/actions/runs/49235108730) passed
for implementation candidate
`d372297e9c43b5d9b968d14b291583d7c3152421287dbee33b4fa8b52d3745ab`.
The final PR head remains subject to the required checks before merge.

On 2026-12-14, `cargo audit --deny warnings` passed with no advisories or warnings
for this lockfile, using RustSec database commit
`9af89d8dc6de67777f9d58b78106c8add835ea2b`. This is dated advisory evidence,
not a vendor, hardware or safety validation claim.

## Trusted Publishing action (2026-12-14)

Release automation adds the official `rust-lang/crates-io-auth-action` **v1.0.6**,
pinned to `3268eb413133e2960fa4ae0e963ca76380c54cd9`. Its Apache-2.0/MIT licensing,
Node 24 entry point, OIDC audience/registry exchange, secret masking and post-job
token revocation were reviewed in the upstream source. It runs only in the
main-only `crates-io` environment with job-scoped `id-token: write`; normal CI keeps
read-only permissions. No Cargo dependency or compiler/runtime behavior changes.
See [Trusted Publishing](trusted-publishing.md) for dispatch and recovery rules.

## VS Code packaging/test tools (alpha.3)

The extension runtime remains dependency-free CommonJS. Its separate private
`editors/vscode/tools` package pins official MIT-licensed `@vscode/vsce` **4.1.1**
and `@vscode/test-electron` **3.1.0**, with an npm lockfile and Node **22+** baseline
(CI uses Node 24). They package the extension and download exact official editor
builds for disposable host tests. No npm lifecycle scripts are run during install.
`yauzl` **3.4.0** and `yazl` **2.5.1** (MIT, already in the packaging tool's graph)
are explicit development dependencies for bounded payload inspection and real ZIP
tampering tests. None of these tools is included in the VSIX or compiler crates.

The current vsce dependency range selects a minimatch release with moderate
advisories GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4. A scoped override selects
minimatch **11.0.13** (BlueOak-1.0.0, Node 20 or 22+, actively published), outside
both advisory ranges. Its use is limited to development-time package globbing;
actual package allowlists, packaging and negative artifact tests verify this
major-version override. The complete development lockfile passed `npm audit` with
zero findings on 2026-12-14. Keep this override until upstream permits a patched
release; review it when updating vsce. No Rust registry dependency is added.

## Editor extraction

The editor development npm dependencies and Rust host checker move to
[oxide-plc/vscode-oxideplc](https://github.com/oxide-plc/vscode-oxideplc).
Compiler CI checks out only a pinned editor consumer suite, which has no npm
runtime dependencies. No compiler dependency or language semantic change is made.
