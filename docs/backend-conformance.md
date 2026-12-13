# Backend conformance and test scope

The compiler supports three output selections: `s7-1200`, `s7-1500` and `iec-st`.
Their common scalar semantics are checked through native Rust and test-only IR
fixtures. The production compiler never executes submitted source or loads the
test interpreter.

| Evidence level | Current scope |
| --- | --- |
| Rust syntax/semantic rejection | Bounded supported subset, complete-module checks and located diagnostics |
| Native Rust versus checked IR | Finite arithmetic/control/order and state-model regressions |
| Both S7 source generators | Exact deterministic snapshots; shared scalar fixtures produce identical family output |
| Generic ST | Scalar-only source and rejection fixtures; optional external strict-2013 checker/VM integration |
| SCL syntax/type compilation | Not validated in TIA |
| Siemens runtime | Not validated in PLCSIM or hardware |
| CODESYS/TwinCAT runtime | No validated profile |
| Industrial safety/timing | No certification, WCET, safe-output or production-readiness claim |

The common scalar test corpus includes arithmetic boundaries, signed division,
Boolean/comparison operations, initialized locals, branches/returns, helpers,
static repeats and left-to-right/short-circuit ordering. Record actual test results
for the exact candidate; finite cases are not a proof over all accepted inputs.

Retention, tasks, timers and counters are accepted only in the documented logical
models and rejected for physical exports. Generic ST rejects the unsupported
record/array/enum/specialization/FB/instance forms after shared semantic and earlier
mapping checks. Rejections must not create output.

## Optional external ST gate

```sh
cargo test -p oxide-compiler --test iec_st --locked
```

The default suite leaves the external-tool test ignored. An explicit run needs
reviewed `OXIDE_IRONPLCC` and `OXIDE_IRONPLCVM` paths and `--include-ignored`.
See [ST tool restrictions](iec-st.md): prior tool review found unresolved advisory
and integer-literal behavior limitations. Do not treat it as a sandbox, arbitrary
untrusted-input service or full IEC-2025 validator. No external binary is bundled.

External syntax/VM fixtures cannot substitute for real TIA/PLCSIM, exact vendor
profiles or physical validation. See [targets](target-platforms.md) and
[testing](testing.md) for reproduction and limits.
