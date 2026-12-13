# Generic IEC Structured Text: ST core v1

Select `--target iec-st` to emit `.st` through the same bounded Rust parser,
semantic/type/range validator and target-independent IR. The project dialect is
**OxidePLC ST core v1**, as selected in [Backend capabilities](backend-capabilities.md).
The reference edition is IEC 61131-3:2025. Actual independent validation uses
IronPLC 0.241.0's strict `iec61131-3-ed3` (IEC 2013) profile with no permissive
extensions or compatibility libraries. This proves the recorded common-subset
fixtures on that validator, not full reference-edition or vendor conformance.

```sh
cargo run -p oxideplc-cli -- check examples/iec/arithmetic.rs --target iec-st
cargo run -p oxideplc-cli -- build examples/iec/arithmetic.rs --target iec-st --output build/arithmetic.st
cargo oxideplc build --target iec-st
```

Create the direct CLI output parent directory first. Both adapters require explicit
target selection (or Cargo metadata); unknown names fail, with no SCL fallback.
Cargo writes `<package-name>.st`, or `.scl` for an S7 selection. The direct CLI
requires the matching extension. Output creation remains exclusive, refuses
existing files/links and attempts partial-write cleanup. Original filesystem
race/durability limitations in [SECURITY.md](../SECURITY.md) still apply.

## Exact implemented profile

- bool/i16 scalar functions, explicit scalar parameters/results and initialized
  scalar locals, mutability, assignment, literals and safe checked-source arithmetic.
- `+`, `-`, `*`, `/` only after existing interval proofs; division truncates toward
  zero. Explicit BOOL/INT types, BOOL#TRUE/FALSE and signed INT# literals including
  -32768 and 32767. No widening, overflow fallback, implicit conversion or TIME.
- All six scalar comparisons, Boolean negation, `&&`/`||`, conditional expressions
  and statements, lexical initialization, explicit and tail returns.
- Nonrecursive scalar helper calls, including forward references and no-argument
  functions. Argument and eager operand values are captured in Rust order.
- Existing literal wildcard repeats, including zero/32 trips and nesting two,
  checked once and fully expanded into assignments/branches. Existing transitive
  iteration/call/aggregate/step/depth/emission limits are unchanged.

Each function uses `FUNCTION ox_<name> : BOOL/INT`, nonempty VAR_INPUT when
needed, VAR locals, statements, result assignment and RETURN, then END_FUNCTION.
Input/local names use numeric vN identity; prefixed ASCII function names cannot
become target keywords. Function bodies have no Siemens BEGIN, VERSION,
VAR_TEMP, # variable references, quoted names, UDT, FB or DB extension. Boolean
short-circuiting is explicit IF flow, independent of any target AND/OR evaluation.
Locals are assigned on every required path; target default initialization is not
used to implement Rust initialization or persistence. Calls remain in source
order with full-module forward resolution; tested with the independent compiler.

All records, arrays, finite record specializations, enums, FBs and root instance
storage are rejected with located **OXIDE-E0021**, including unused declarations
and aggregate locals. No partial module or silently omitted type is emitted.
Semantic/resource failures occur first. Retention, task/process-image, timer and
counter requests retain E0016–E0019 precedence before core-profile exclusions.
No physical storage, startup, task, timer, counter, I/O or safe-state mapping is
introduced. Both S7 selections and their generated SCL are unchanged.

## Independent development-only validation

[validation scope](testing.md) records official archive/digest
and release-checksum verification, pinned source commit, executable hashes,
maintenance, license/SBOM review and advisory dispositions. IronPLC is maintained,
MIT licensed at project level, and ships compiler plus VM binaries for the tested
macOS ARM64 host. It is not a Rust workspace dependency, runtime integration or
bundled binary. Building its source/MSRV and other hosts were not verified.
Third-party licenses in its SBOM remain applicable to any redistribution; this
project redistributes neither its binaries nor library resources. First-party licensing and output permissions are described in
[Licensing](../LICENSING.md).

The validator release workspace lockfile has **six vulnerability matches and four
informational warnings** against the recorded RustSec database. This is **not a
clean audit**. MCP/Tokio/chrono matches are absent from selected CLI/VM SBOM graphs;
serde_json and rustix matches and unmaintained build-time paste remain relevant
review limits. The bounded commands use only reviewed local `.st` fixtures and
self-generated binary containers in temporary directories, not arbitrary source,
JSON/project input, LSP, MCP, services or network endpoints. The reviewed CLI/VM
command implementations do not request the affected JSON-deserialization/xattr
APIs for these fixtures; this is not a proof of binary-wide unreachability.
Maintainer disposition: accept this development-only scope; refresh/rebuild a
patched validator before broader input/service/production use. No advisory was
suppressed or described as fixed. Full raw review is [validation scope](testing.md).

After obtaining and verifying the reviewed tool binaries independently, run:

```sh
OXIDE_IRONPLCC=/reviewed/path/ironplcc OXIDE_IRONPLCVM=/reviewed/path/ironplcvm \
  cargo test -p oxide-compiler --test iec_st --locked --offline independent_ironplc -- --ignored --nocapture
```

The test requires version 0.241.0, checks/compiles three generated fixtures with a
separate controlled ST test program/configuration, executes one VM scheduling
round, and compares **140 results against actual native Rust calls**. It checks
two deliberately invalid controls too. Two separate out-of-range literal probes
characterize a validator gap: its compiler accepts INT#32768/INT#-32769, and its
VM wraps them to -32768/32767. This confirms signed-16 storage but is not a
successful rejection or a valid backend fixture. OxidePLC independently rejects
those Rust literals and arithmetic overflow before emission; no valid fixture
depends on external overflow behavior. It creates no compiler plugin, downloads,
network services or physical tasks. Tools are never invoked by analyze/check/
compile or ordinary CLI/Cargo compilation. Default workspace tests explicitly
ignore this tool-dependent test; its separate successful execution is recorded
in [validation scope](testing.md), not counted as a default pass.

The [arithmetic](../examples/iec/arithmetic.rs), [control](../examples/iec/control.rs)
and [order](../examples/iec/order.rs) fixtures cover every advertised construct.
The native wrapper locally allows Clippy's empty-range lint solely for the
intentional zero-trip regression; compiler source validation remains unchanged.
See [validation scope](testing.md) and
[validation scope](testing.md). These are finite workstation
results, not exhaustive equivalence, IEC certification, Siemens/CODESYS/TwinCAT
execution, hardware behavior, physical timing/WCET or a safe-output guarantee.

## conformance evidence

The [cross-profile matrix](backend-conformance.md) joins the same 140 native
cases with 420 checked-IR comparisons across all three selections and a fresh
run of the unchanged approved ST fixtures. It adds shared failure classification
and deterministic/CRLF checks. Existing validator advisory/range-gap constraints
remain in force; no new external input or service scope was approved. SCL source
and its checked IR do not establish SCL syntax/runtime behavior. The [validation scope](testing.md) preserves every vendor/hardware gate.
