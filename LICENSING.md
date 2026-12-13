# OxidePLC licensing

Copyright (c) 2026 Jan-Erik Mai.

## Community edition

Except for the explicitly listed MIT scopes below and separately licensed
third-party material, this repository is licensed under the GNU General Public
License, version 3 only (`GPL-3.0-only`). See [LICENSE](LICENSE) for its full terms.
This covers the compiler, CLI, Cargo adapter implementation, development tooling,
VS Code extension and documentation.

You may use the Community compiler for commercial development. Distribution of
the compiler or covered derivatives must comply with GPLv3, including applicable
source-code and notice obligations. GPLv3 permits compliant forks, renaming and
commercial redistribution; it does not reserve the Community edition exclusively
to its original developer. No trademark license is granted by this notice.

## Proprietary PLC applications and generated output

Using OxidePLC does not, by itself, impose its compiler license on your input
programs or generated SCL/ST. You may develop proprietary applications and
distribute their generated output under terms of your choice, subject to any
independently applicable third-party licenses.

To the extent first-party copyrightable material from OxidePLC is incorporated
into generated SCL/ST, source maps, macro expansions, or files emitted by
`cargo oxideplc new`, that incorporated material is additionally licensed under
the [MIT License](LICENSE-MIT). This permission covers generated declarations,
helpers and starter-project boilerplate. It does not relicense the compiler,
emitter, scaffolder or other tool implementation itself under MIT.

The following first-party scopes are MIT licensed:

- `crates/oxideplc/`: native support and logical models, including its tests.
- `crates/oxideplc-macros/`: annotation macros and generated native support.
- `crates/cargo-oxideplc/templates/`: starter source files and their license.
- `examples/`: sample applications and native host fixtures.
- `docs/snapshots/`: generated source, source maps and model examples.

The MIT notice must be retained as required when distributing copies or
substantial portions of MIT-covered material. New scaffolded projects include
`LICENSE-OXIDEPLC-TEMPLATE.txt` for that purpose. This notice does not select a
license for your own additions or require you to publish your application's source.
Generated output is not validated for production merely because it is licensed.

## Professional edition and commercial terms

The owner may offer a future Professional edition with additional features and
separate proprietary commercial terms, or separately license code for which the
owner has the necessary rights. No Professional edition or commercial entitlement
is supplied by this Community repository. Third-party licenses remain applicable.
Previously granted GPL/MIT rights are not withdrawn by a later paid edition.

External code contributions require a separate contributor agreement granting the
rights needed to include them in commercially licensed editions. That agreement
is not yet available; maintainers must not merge external code contributions until
the required agreement has been reviewed and signed. Opening a pull request does
not itself grant commercial relicensing rights. See [Contributing](CONTRIBUTING.md).

## Third-party code

[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) records dependency license texts.
Dependencies retain their own licenses; this project's output permission cannot
waive third-party obligations. Review separately supplied libraries, copied code
and other inputs when distributing applications or compiler artifacts.
