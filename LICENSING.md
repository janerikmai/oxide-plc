# OxidePLC licensing

## Apache-2.0

The first-party code and documentation in this repository are licensed under the
[Apache License, Version 2.0](LICENSE) (`Apache-2.0`). This includes the compiler,
CLI, Cargo adapter, native support crates, annotation macros, development tooling,
VS Code extension, examples, snapshots and starter templates.

You may use, modify and distribute the software, including in commercial and
proprietary products, subject to the Apache license's conditions. Those conditions
include applicable license, attribution, NOTICE and modified-file obligations.
The license includes a patent grant subject to its terms; it does not grant rights
to use the project's trademarks. See [NOTICE](NOTICE) for first-party attribution
and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for separate dependency grants.

## Proprietary PLC applications and generated output

Using OxidePLC does not, by itself, impose a license on your own Rust applications
or generated SCL/ST. You may develop proprietary PLC applications and distribute
their generated output under terms of your choice, subject to independently
applicable third-party licenses and any incorporated licensed material.

Any first-party OxidePLC material incorporated into generated SCL/ST, source maps,
macro expansions or starter projects is available under Apache-2.0. Retain the
applicable notices and comply with the license when distributing that material;
this does not require publishing your application's source code. New projects
include `LICENSE-OXIDEPLC-TEMPLATE.txt` and `NOTICE-OXIDEPLC-TEMPLATE.txt` for the
starter material. These files do not select a license for your own additions.
Generated output is not validated for production merely because it is licensed.

## Contributions

Contributors retain ownership of their work. Unless explicitly stated otherwise,
contributions intentionally submitted for inclusion are offered under Apache-2.0,
without additional terms or conditions, as described in section 5 of the license.
Submit only work you are authorized to contribute, and identify any third-party
material and its license. A separate contributor license agreement or copyright
assignment is not required. See [Contributing](CONTRIBUTING.md).

## Community and future Professional editions

The Community edition remains Apache-2.0. A future Professional edition may add
separately licensed proprietary features while using Community code under its
Apache terms. Apache-2.0 also permits others to create forks and competing products;
this project does not reserve those rights exclusively to its original developer.
No Professional edition or paid entitlement is supplied by this repository.

The Apache license applies to this revision and future contributions accepted
under it. Permissions already granted for earlier GPL/MIT revisions remain in
place for those revisions. Third-party dependencies retain their own licenses.
