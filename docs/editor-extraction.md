# VS Code repository migration

The editor is maintained in [oxide-plc/vscode-oxideplc](https://github.com/oxide-plc/vscode-oxideplc).
Extension **0.1.1** keeps Marketplace identity **oxide-plc.oxideplc** and the existing
prerelease update channel. Compiler release **1.0.0-alpha.3** remains current; this
editor-maintenance work does not publish compiler alpha.4.

## Ownership and compatibility

Editor issues, packaging, native editor host checks, dependency/security updates
and Marketplace publishing belong to the extension repository. Compiler language,
CLI/report semantics, native support and compiler distribution remain here.
The old editor directory, full editor workflow and `check-vscode` xtask command
move out through [cutover PR #12](https://github.com/oxide-plc/oxide-plc/pull/12).

The runtime modules, Apache LICENSE/NOTICE, organization monogram, user-level
`oxideplc.compilerPath` and supported alpha–alpha.3 compiler identities are preserved.
Users upgrade the installed extension normally; no duplicate Marketplace extension
or compiler download on activation is introduced. See [editor setup](vscode.md).

Relevant source history was split and imported with verified authors, timestamps,
messages and file bytes. [The history map](https://github.com/oxide-plc/vscode-oxideplc/blob/v0.1.1/HISTORY-MAP.json)
records the original SHA-256 to GitHub SHA-1 commit conversion; the extension's
[migration record](https://github.com/oxide-plc/vscode-oxideplc/blob/v0.1.1/MIGRATION.md)
retains the extraction provenance.

## Independent checks in both directions

Editor CI downloads reviewed compiler archives pinned by version, source commit
and SHA-256, then tests one identical VSIX on native Windows x64, Linux x64 and
macOS ARM64. Linux also exercises the minimum VS Code 1.100 API baseline.
No sibling compiler checkout is needed. The standalone private Rust host checker
uses the same reviewed registry dependencies as the compiler's previous harness;
none of those development tools ship in the VSIX.

Compiler CI checks out editor commit
`15866c8faaefa1843c4d61f8c6991ea90e5ebab8` and runs its dependency-free consumer
suite against the candidate compiler. That reverse contract has passed hosted CI.
Compatibility changes must update these explicit pins with reviewed evidence;
neither repository silently consumes the other's latest main.

## Release and handover evidence

- Immutable editor tag: [v0.1.1](https://github.com/oxide-plc/vscode-oxideplc/tree/v0.1.1), source `15866c8faaefa1843c4d61f8c6991ea90e5ebab8`.
- [Standalone CI](https://github.com/oxide-plc/vscode-oxideplc/actions/runs/49500605794): packaging plus Windows/Linux/macOS current-editor hosts and Linux minimum-editor host passed.
- All four downloaded native reports reference VSIX SHA-256 `d76118257b320d2fea8186781ad3be9ef53edc4783d2ebf8214a2700f464de78` and pass trusted/Restricted Mode cases. Independent archive digests, exact ten-entry payload and runtime/manifest/icon/license checks passed.
- [New-repository OIDC publication](https://github.com/oxide-plc/vscode-oxideplc/actions/runs/49502453790) succeeded using the exact tested VSIX. Its environment allows only main; no Marketplace PAT is configured.
- The old compiler-repository Marketplace publishing policy was deleted after owner approval and verified gallery upgrade. Readback confirms only the new standalone policy remains Active.
- Public gallery upgrade from 0.1.0 to 0.1.1 succeeded in a disposable macOS ARM64 VS Code 1.150.0 profile. Exactly one extension identity remained active; the full manifest (excluding installer metadata), runtime modules and icon match the reviewed source.
- Standalone local checks passed 14 consumers, seven real VSIX contract/tampering tests, Rust 1.95 host-checker tests/build/Clippy/fmt and trusted/restricted native editor hosts. Compiler-side fmt/Clippy, 166 Rust tests (three intentional ignores), release build and the 14 external consumers passed.
- New repository protection requires five editor checks, protects main from force-push/deletion and makes version tags immutable. CodeQL setup passed JavaScript, Rust and workflow analysis; dependency alerts/updates are configured.

Broader alpha-user feedback remains to be collected. These source/software/editor
checks do not establish TIA/PLCSIM, vendor runtime, hardware or safety certification.
