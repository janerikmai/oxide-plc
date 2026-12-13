# Target compatibility

| Selection | Generated output | Available validation | Unverified |
| --- | --- | --- | --- |
| `s7-1200` | Experimental SCL functions, supported FB/DB and bounded values | Compiler/native/IR tests and deterministic snapshots | TIA import/type compilation, PLCSIM, exact CPU/firmware and hardware |
| `s7-1500` | Same supported SCL source forms | Compiler/native/IR tests and deterministic snapshots | TIA import/type compilation, PLCSIM, exact CPU/firmware and hardware |
| `iec-st` | Scalar ST core v1 | Compiler/native/IR fixtures; optional external checker/VM gate | Full IEC conformance, aggregate/state mapping and vendor/runtime profiles |

These are output selections, not certified compatibility claims. No family-wide
Siemens support, physical ABI/layout, EN/ENO behavior, safety programming or F-CPU
support is inferred. See [backend capabilities](backend-capabilities.md) and the
[language subset](language-subset.md) for accepted forms.

## Physical mapping exclusions

Logical lifecycle/retention, cyclic task/I/O, timers and counters have native/IR
models. Target check/build reject physical mapping intent with E0016–E0019 as
applicable. Generic ST additionally rejects unmapped aggregate/state forms with
E0021. Unsupported constructs are rejected rather than omitted or approximated.

## Rust-to-Siemens workflow

The compiler emits `.scl` files, not a complete STEP 7 project or PLC download.
The next engineering steps would be external-source import, block generation and
compilation, connection to the cyclic program and I/O, then controlled simulation
and hardware validation. These steps are not yet validated for generated output.
The [README](../README.md) shows the supported source-generation commands.

Before claiming a validated profile, record exact CPU/order number, firmware,
engineering tool versions, source hashes and import/compile results. Compare
boundary/control-flow/state results in licensed PLCSIM and on an authorized isolated
bench. Check UDT/array copies and layout, enum validity inhibition, start values,
restart/retention, calling conventions and integration with the calling program.
Holding previous outputs on invalid input is not a safe-state policy.

CODESYS and TwinCAT require their own authorized tool/runtime environments and
profile evidence. A generic ST checker is not a Siemens SCL validator. See
[safety](safety.md) for the unchanged physical-validation requirements.
