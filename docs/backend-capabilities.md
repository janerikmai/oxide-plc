# Backend capabilities

[Backend capabilities](backend-capabilities.md)
separates shared semantic analysis from target source mappings. The two current
CPU selections use the same experimental Siemens SCL dialect. They remain
unvalidated in TIA, PLCSIM and hardware; selection is not a compatibility claim.

| Feature | Shared analysis/native-IR evidence | Current S7-1200 / S7-1500 emission | Implemented ST core v1 |
| --- | --- | --- | --- |
| bool/i16 functions, proven arithmetic, local variables | Implemented | Experimental SCL | Implemented; independent fixture evidence |
| Branches, short-circuiting, evaluation/call order, returns | Implemented | Explicit statements/temporaries | Implemented; independent fixture evidence |
| Bounded repeats and logical work limits | Implemented | Fully expanded statements | Implemented; independent fixture evidence |
| Local Copy records, fixed arrays and finite specialization | Implemented | UDT/array syntax; physical layout unvalidated | Rejected E0021 |
| Unit enums and exhaustive transitions | Implemented | Int tags; enum_valid for FB state | Rejected E0021 |
| Owned FB state and explicit root instances | Implemented | FUNCTION_BLOCK/DATA_BLOCK; no physical startup/ABI proof | Rejected E0021 |
| Retention/startup mapping | Logical events only | Rejected E0016 | Rejected; no physical mapping |
| Cyclic task/process-image mapping | Host-driven model only | Rejected E0017 | Rejected; no scheduler/I/O mapping |
| Timer mapping | Sampled explicit logical time only | Rejected E0018 | Rejected; no physical timebase |
| Counter mapping | Sampled signed-16 edges only | Rejected E0019 | Rejected; no physical counter |
| ABI/layout, physical memory, timing/WCET or safe outputs | Not established by model tests | Not validated | Not promised |

`Target::capabilities()` exposes four Boolean source-mapping properties in
`oxide_compiler::backend::Capabilities`: retention, cyclic_tasks, timers, counters.
Both S7 targets and iec-st report false for each. `check` uses this same profile after
complete semantic analysis; `compile` must pass `check` before emission. Capability
metadata cannot enable anything through CLI/configuration or caller modification.
Other accepted types/statements share the existing frontend validator; iec-st
additionally rejects all aggregate/enum/FB/instance declarations and array locals. No redundant
per-syntax feature registry is added. IR stores logical identity, values and work,
never generated target text.

A semantic/resource failure wins before target rejection. Within the target
checks, precedence is E0016, E0017, E0018, E0019 with located diagnostics. Unsupported
source is never ignored to manufacture apparently valid output. Existing CLI
regressions verify rejected input does not create an output file.

The generic dialect is the project-defined **OxidePLC ST core v1**, with IEC
61131-3:2025 as reference edition. See the profile guide for its scalar subset, naming and
validation obligations. The compiler implements `.st` emission and explicit iec-st
selection with strict-2013 IronPLC checker/VM fixture evidence. See [the profile](iec-st.md)
for the exact subset, independent results and external tool advisory limits.
This is not full reference-2025 IEC conformance or proprietary vendor validation.
The IEC reference is not permission to redistribute the standard.

The dependency revision unblocks local design only. Licensed Siemens/vendor,
isolated hardware, conformance evidence and release gates retain their own
requirements. [Target evidence](target-platforms.md) remains unchanged in level.

[The compiler conformance](backend-conformance.md) covers only the supported scalar software
compiler/source software gate: finite native/IR and independent ST VM evidence,
explicit failures and separate BLOCKED SCL/vendor/hardware execution cells. No
source capability flag changes or additional physical mapping follow.
