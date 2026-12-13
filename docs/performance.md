# Performance and reproducibility

The optional Rust [benchmark harness](../xtask/src/benchmark.rs) measures
release `oxideplc` subprocesses. The [machine-readable protocol](benchmark-protocol.json)
defines the corpus, warmups, samples, timeout, capture limits and regression budgets.
It is not a library microbenchmark, PLC cycle-time/WCET or memory/isolation promise.

## Reproduction

Use a trusted checkout, an installed Rust 1.95.0 toolchain and cached
locked dependencies. Choose new build/report paths with existing parent directories:

```sh
cargo xtask benchmark build --toolchain 1.95.0 --directory /private/path/new-builds --report /private/path/builds.json
cargo xtask benchmark measure --compiler /private/path/new-builds/first/release/oxideplc --provenance /private/path/builds.json --report /private/path/measurements.json
cargo test -p xtask --locked
cargo build --workspace --release --locked
cargo test -p xtask corpus_outcomes_through_real_cli --locked -- --ignored
```

On Windows use native paths and `oxideplc.exe`. The harness never downloads
software, starts containers, uploads source or executes the submitted PLC Rust.
Builds use explicit `rustup run`, locked/offline Cargo and incremental disabled.
Trusted Cargo/dependency/native build execution is a separate boundary.

## Interpretation

The controlled corpus has 23 cases, three targets and check/build: 138 series,
three excluded warmups and 20 measured samples each. Every invocation verifies
its expected success/located rejection and report/generated-source hashes.
Median, nearest-rank p95 and maximum retain all raw samples. Budgets are engineering
investigation thresholds on the recorded host, not service-level guarantees.

The safe `wait4` crate exposes specific-child wait4 on Unix and retains the
Windows child handle through exit. Unix uses specific-child wait4 high-water resident memory (Darwin bytes/Linux KiB).
Linux accounting may include inherited pre-exec launcher pages. Windows retains a
process query handle through exit and reads PeakWorkingSetSize in bytes through
documented kernel APIs. Allocation isolation and timeout cleanup are tested.
These counters include runtime/shared pages; they are not Rust heap or virtual
reservations and cannot be ranked across OS kernels as equivalent measurements.

Two fresh same-host/toolchain builds compare complete raw executable hashes without
stripping or byte normalization. Windows PE timestamps/debug identifiers may differ;
do not assume identical Windows binaries or reproducible distribution. Different
OS/architecture/toolchain binaries are not expected to match.

Compare actual generated-source/report measurements from matching source inputs
and protocols across required hosts with the harness's `compare` command. Missing
platform/memory evidence is BLOCKED and discrepancies/budget failures are FAIL.
Historical reports from another checkout/version cannot attest this candidate.
Run timed work without competing build/test jobs and record virtualization,
background-load and scheduling limits. No platform run is claimed merely because
this harness or a CI workflow exists.

Harness reports use schema version 2. Source fingerprints hash sorted-key compact
JSON of LF-normalized input hashes, including the Rust harness sources. Python
harness reports are intentionally rejected; rebuild and remeasure the candidate.

```sh
cargo xtask benchmark compare /private/path/linux.json /private/path/macos.json /private/path/windows.json --report /private/path/comparison.json
```
