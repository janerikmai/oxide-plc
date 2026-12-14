# crates.io Trusted Publishing

The five product crates trust GitHub Actions OIDC from:

- Repository: `oxide-plc/oxide-plc`
- Workflow filename: `publish.yml`
- GitHub environment: `crates-io`, restricted to the protected `main` branch

The workflow is manually dispatched from `main`. It does not publish on a PR,
branch push or GitHub release event. Its default `verify` mode exchanges the OIDC
identity for a temporary token, verifies normalized packaging, and checks all five existing
registry archive hashes without uploading a new version. `publish` mode explicitly
uploads missing versions in dependency order. The pinned official authentication
action masks its temporary token and revokes it in the post-job step.

## Verify the configuration

In Actions → **Publish Rust crates** → **Run workflow**, choose branch `main`,
tag `v1.0.0-alpha.2`, and mode `verify`. Successful authentication plus five matching
package hashes verifies the setup without creating a release. The workflow uploads
a `publication.json` report containing source identity and registry checksums;
tokens are never included in the report or stored in GitHub secrets.

## Publish a future version

1. Select the next release task and update the complete five-crate family with
   exact first-party versions. Follow the [distribution gates](distribution-plan.md)
   and test the normalized package family before requesting publication.
2. Merge the reviewed source through the protected branch and pass the required
   native quality/MSRV, build and extraction checks for the selected source commit.
3. Create its immutable canonical `v<version>` tag, pointing to that tested commit
   included in `main`. Creating a tag alone does not publish packages.
4. Dispatch **Publish Rust crates** from `main` with that tag and mode `publish`.
   This selection authorizes irreversible crates.io uploads for the five crates.
5. Review the report and run [public registry installation checks](../.github/workflows/registry.yml)
   against the same source. Publish verified native GitHub release artifacts and
   finish the release record. GitHub release publication triggers the Homebrew PR.

The workflow rejects mutable refs, versions that do not match every product crate,
new/unexpected publishable workspace members, missing exact first-party versions,
tags outside `main`, and unsuccessful required candidate checks. It builds each
normalized crate with `cargo package` before uploading it. Versions already on the
registry are accepted only when their checksums match the selected source and they
are not yanked. A failed partial family upload can be retried with the same tag;
published versions cannot be overwritten. Diagnose any mismatch before retrying.

Cargo 1.95 is pinned for packaging. Batch packaging in that version can fail to
verify unpublished first-party dependencies with a missing-checksum error; this
workflow therefore packages and publishes each package in dependency order, after
its prerequisites are public. This does not replace the full-family prepublication
staging checks described in the distribution protocol.

## Credentials and administration

There is no long-lived crates.io token in GitHub Actions. Configure the exact
repository/workflow/environment tuple in each crate's Settings → Trusted Publishing.
Changing the workflow filename, environment or repository requires updating all
five trust configurations. The main-only environment restriction is part of the
boundary: do not grant publication to arbitrary branches or PR workflows.

Existing local Cargo API credentials remain a separate manual publishing method;
they are not copied into CI or revoked by this setup. crates.io's optional
Trusted-Publishing-only policy can disable that method after owner review.
The GitHub `HOMEBREW_TAP_TOKEN` serves another purpose and retains its own renewal
schedule; crates.io OIDC does not replace it.

References: [crates.io configuration guide](https://crates.io/docs/trusted-publishing),
[official authentication action](https://github.com/rust-lang/crates-io-auth-action).
