# Local Cargo project templates

The compiler supports explicit project creation to the installed `cargo-oxideplc` CLI:

```sh
cargo oxideplc new plant --target iec-st
cargo oxideplc new motor --target s7-1500 --template function-block --support-path /physical/path/to/oxide-plc/crates/oxideplc
```

Run from an existing real directory. `--target` is required: `s7-1200`, `s7-1500`
or `iec-st`. The default template is `scalar`, supported by all three selections.
`function-block` supports only the two S7 selections and requires an explicit
local `--support-path`; scalar creation refuses that option. No target is inferred
from hardware, environment variables or an existing workspace. The generated
metadata fixes that selection, `source = "src/logic.rs"`, `output-dir = "build/plc"`
and `strict = true`. Later check/build overrides retain their documented behavior.

Seven deterministic files are created: Cargo.toml, src/logic.rs, src/lib.rs,
.gitignore, README.md, LICENSE-OXIDEPLC-TEMPLATE.txt and
NOTICE-OXIDEPLC-TEMPLATE.txt. The project is a standalone Cargo workspace, edition
2024, minimum Rust 1.95, version 0.0.0, `publish = false`, with unsafe code forbidden.
Starter files are Apache-2.0 licensed and include their license and attribution. No license is selected
for your own additions; proprietary applications and generated SCL/ST are allowed.
See [output permissions](../LICENSING.md). The scalar example has no dependency.
The function-block example uses the explicitly selected local oxideplc path and
requires version `=1.0.0-alpha.2`; two instance recipes and a native isolation test
use the existing annotation/lifecycle API. Local dependency paths are escaped in
the manifest. Creation checks a real directory and regular Cargo.toml, not package
identity, dependency safety or trust. Review the selected support checkout.

`src/logic.rs` alone is PLC input. `src/lib.rs` is a standard native wrapper/test;
it is not recursively loaded by the PLC compiler. Existing source-language and
[backend capability](backend-capabilities.md) restrictions apply. In particular,
the generic ST backend does not support function/data blocks. Generated SCL is
experimental source requiring independent vendor validation.

After reviewing the files and trusting the project/support code:

```sh
cd plant
cargo test --offline
cargo fmt -- --check
cargo clippy --all-targets --offline -- -D warnings
cargo oxideplc check --target iec-st
cargo oxideplc build --target iec-st
```

For motor, substitute its selected S7 target. Direct `oxideplc check/build
src/logic.rs --target ...` accepts the same input; specify a new output file for
build. Both adapters produce identical source. Existing generated outputs are
refused. Native tests verify host semantics, not PLC runtime behavior.

## Filesystem and execution boundary

Creation invokes no Cargo metadata, native compiler, macros, build scripts, Git,
shell, dependency resolver, networking, upload or deployment. It does not initialize
Git, download support crates, create Cargo.lock/target/build, install tools, modify
editor settings or configure accounts. Native Cargo commands above are separate,
explicit trusted execution; offline builds need cached dependencies. The first
such command may resolve locally and create a lockfile/target. IDE native tooling
has the [same trusted-code boundary](ide-setup.md).

The destination must not exist, even as an empty directory, regular file or dangling
symlink. Its parent and every ancestor must already be real directories without
symlinks. Support paths have the same ancestor requirement; symlink manifests are
refused. Use a physical path when an OS alias such as /tmp points elsewhere. Paths
must be nonempty and contain no `..`; drive-relative/root-relative Windows paths
are unsupported. The directory leaf becomes the package name: at most 48 lowercase
ASCII letters/digits/hyphens/underscores, starting with a letter, excluding Rust,
Cargo and Windows device reserved names. These conservative rules avoid generated
identifier and cross-host filename ambiguity; there is no separate name option.

Options and template contents are validated before exclusive destination creation.
Each file is exclusively created. Ordinary write failures attempt to remove only
files created by this command and empty new directories, preserving existing
projects. Use an operator-controlled filesystem namespace: concurrent hostile
replacement is not prevented, and crash-level atomic project publication is not
provided. A crash or cleanup failure can leave a partial new project for inspection.
A report/stdout failure returns nonzero but cannot roll back a completed project.

`--message-format json` uses schema version 1 success action `new`, with the package
name and created source path `src/logic.rs`. Operational errors use the existing
redacted report. Argument/help behavior and exit codes follow [reporting](reporting.md).
Neither report establishes successful native/vendor compilation or hardware access.

## Verification and limits

[validation scope](testing.md) and [validation scope](testing.md)
cover all five supported template/target combinations through native tests, fmt,
strict Clippy, Cargo PLC check/build and byte comparison with direct oxideplc output.
Regression tests cover deterministic/no-tool creation, existing/path/option failures,
Unix symlinks, quoted local support paths and forced partial-write cleanup.

No new runtime crate, registry dependency or package version is introduced. Vendor engineering tools, simulation, hardware timing, physical I/O,
retention, safe state, certification and production readiness remain independent
unverified gates. No project-generation command authorizes publication or deployment.
