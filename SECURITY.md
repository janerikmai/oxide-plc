# Security

Do not put credentials, proprietary PLC files, private source or vulnerability
exploit details in public issues. Report vulnerabilities through GitHub's
[private vulnerability reporting form](https://github.com/oxide-plc/oxide-plc/security/advisories/new).
Describe the affected version, impact and minimal reproduction without unrelated
private data or live credentials. Reports are reviewed privately by the maintainer;
no response-time guarantee is advertised.

## Compiler boundary

Submitted Rust is parsed as data. Compiler check/build never execute it, expand
its macros, load its procedural annotations, resolve its dependencies or run input
build scripts. Only the exact documented native annotations are recognized
statically; unsupported syntax/attributes are rejected. Product commands have no
telemetry, networking, credentials or physical deployment capability.

Source is bounded to 256 KiB; token, delimiter, nesting, literal and transitive-work
limits reject unsupported resource use. A scoped analysis worker has a configured
32 MiB stack. These are engineering limits, not whole-process memory caps, OS
isolation or wall-clock/WCET guarantees. No completed sanitizer or coverage-guided
fuzzing campaign is claimed. Use process-level resource isolation for hostile input.

## Files and output

The CLI accepts UTF-8 `.rs` plain regular files. Symlinks and special files are
rejected, opened handles checked, and reads capped before UTF-8 decoding. Metadata
inspection and opening are separate: concurrent hostile path replacement,
blocking network filesystems and crash-level isolation are not solved. Use paths
and parent directories controlled by the invoking operator.

Output exclusively creates a new `.scl`/`.st` matching the selected target after
validation. Existing files/links are refused. Failed writes attempt cleanup;
crash, storage or cleanup failure can leave partial output. No atomic successful
publication or directory durability is promised. Check exit status and inspect
output before use. Cancellation/report failure cannot undo an already completed
source file.

Diagnostic source/message/path values escape terminal and bidi controls. Structured
compiler errors omit source excerpts; operational JSON is redacted. Explicit maps
are stdout-only source origins, not runtime debug/physical behavior.

## Trusted development tools

Cargo/rustc, configuration/wrappers, dependency build scripts, derive macros,
native support and adapters execute trusted code during native builds. They are
not a sandbox. The Cargo adapter invokes trusted offline --no-deps metadata only;
it does not build the submitted PLC source. Package-relative paths reject existing
symlink components, subject to the same operator-controlled namespace requirement.

Dependencies and optional external tools need their own maintenance/advisory/license
review. See [dependencies](docs/dependencies.md) and
[notices](THIRD_PARTY_NOTICES.md). An advisory or secret scan is dated heuristic
evidence, not proof of absence. CI uses pinned actions, read-only repository
permissions and no persisted checkout credentials; compiler/runner versions still
need review. Never expose repository secrets to untrusted contribution workflows.

## Industrial and external-tool limits

Native/IR lifecycle/tasks/timers/counters provide no physical scheduler, I/O,
retention, safe-output or safety-certification guarantee. TIA/PLCSIM/vendor/runtime
and hardware validation remain separate. See [safety](docs/safety.md) and
[targets](docs/target-platforms.md).

The optional generic ST development checker/VM is never run by product commands.
Prior tool review has unresolved advisories and literal-range behavior limits:
restrict it to reviewed local fixtures/containers; no arbitrary untrusted inputs,
server/LSP/MCP/project processing, redistribution or production use. See
[ST validation](docs/iec-st.md). See [project licensing](LICENSING.md) for first-party scopes and output permissions.
