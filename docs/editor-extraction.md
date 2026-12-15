# Selected task: independent VS Code extension maintenance

Owner-selected scope: move the extension to oxide-plc/vscode-oxideplc, preserving
its Marketplace identity and relevant history. Compiler version remains alpha.3;
extension candidate is 0.1.1. This is the editor-maintenance portion of the alpha.4
roadmap, not an automatic new compiler release or broader roadmap execution.

Dependency: alpha.3 artifacts and Marketplace 0.1.0 are published; public installation
and runtime byte equality are verified. The final alpha.3 documentation is PR #11.
This cutover PR is stacked on that record until it merges.

## Prepared implementation

- History-preserving subtree export with an audited object-format mapping in the new
  repository. Authors, timestamps, messages and tracked file bytes were verified.
- Same oxide-plc.oxideplc identity, Apache LICENSE/NOTICE, monogram and runtime modules.
- Standalone official packaging/editor SDK tools and private Rust host checker.
- Compiler archives pinned by release, source commit and SHA-256; no sibling compiler
  checkout, runtime downloads, PATH search, telemetry or input execution is added.
- Compiler CI pins an exact editor commit and tests its dependency-free consumer
  contract against the candidate compiler. This protects future report/version changes.
- Protected main, five required editor checks, immutable release tags, dependency
  maintenance and a main-only vscode-marketplace environment in the new repository.

## Local evidence

Compiler-side fmt, Clippy, 166 Rust tests (three intentional ignores), release build
and fourteen external consumer tests passed. Seven actual VSIX tests also pass. The extracted VSIX passed
trusted and Restricted Mode tests in native macOS ARM64 VS Code 1.150.0 using the
checksum-verified public alpha.3 compiler. The Rust host checker passes MSRV 1.95
build/tests, fmt and Clippy; its registry dependencies match the reviewed compiler
lockfile. Linux current/minimum-editor standalone hosted checks pass. Windows found
a PowerShell runtime mismatch in the downloader; the focused fix is under CI in
oxide-plc/vscode-oxideplc#3. Native macOS hosted CI remains required.

## Remaining cutover gates

1. Standalone Windows/Linux/macOS and minimum-editor CI pass on the final source.
2. The compiler's pinned reverse consumer contract and required CI pass.
3. Owner-approved Marketplace policy is Active for: repository oxide-plc/vscode-oxideplc,
   workflow publish.yml, environment vscode-marketplace; retain the old policy until
   the new workflow succeeds. Its numeric repository ID is 1497486058.
4. Publish/reinstall the exact CI-tested 0.1.1 VSIX through OIDC and verify identity,
   update behavior and runtime bytes. No duplicate Marketplace extension is created.
5. Merge the reviewed compiler cutover, update ownership/issue links and retire the
   old publishing policy. Record immutable new source/artifact/CI evidence here.

Broad alpha feedback and TIA/PLCSIM/vendor/runtime/hardware/safety evidence remain
separate. No such validation or production readiness is claimed by this extraction.
