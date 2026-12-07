# Releasing

## Preparation

Release workflows use the repository toolchain plus Bash, GitHub CLI, jq, tar and OpenSSL.
Run `shellcheck scripts/*.sh` and `bash scripts/test-release.sh` before publication.

1. Update the package version, SDK reporting version where applicable, and changelog in a reviewed PR.
2. Keep product/package names unchanged for prereleases; use versions such as `0.1.0-beta.1`.
3. Run the repository CI and package checks. Record actual native-install coverage without treating an untested platform as verified.
4. Merge the reviewed changes. Select that exact commit for an immutable `v<version>` tag.
5. Obtain explicit publication approval before pushing the tag. The tag starts the release workflow.

## Repository setup

Configure a `release` GitHub environment with the intended reviewers and permitted
version tags before the first release. A workflow environment name alone does not
require approval. Ensure the selected reviewer policy works for the maintainers.
Enable immutable GitHub Releases before publishing. Publishing actions have
separate permissions from ordinary PR checks.

## Recovery

Rerun failed jobs from the original run so the built artifacts remain unchanged.
Registry and GitHub checks compare existing payload integrity before treating a
retry as successful. Authentication/network failures stop the workflow; they do
not mean a version is available. Draft releases may receive missing assets, but
published payloads are never replaced. A wrong published payload needs a new
version. Never delete and recreate a version tag to reuse a version number.

Validate the actual public installation commands after publication. Registry
publication and GitHub Releases are separate operations; a successful destination
must not be overwritten because a later destination failed.

## crates.io

The crate is `tauri-plugin-barrel-kit`. Track the root `Cargo.lock` so local builds
and CI use the same dependency resolution; consumers still resolve dependencies
from `Cargo.toml`. Run `cargo package --locked` from a clean
release checkout; inspect `cargo package --list` for contributor-only files.
The workflow verifies the registry checksum against the approved crate.

The crate owner must bootstrap the first version interactively; crates.io trusted
publishing cannot yet create a new crate. Coordinate that first publication with
the reviewed tag/package, then configure trusted publishing for
`barrelsystems/sdk-tauri`, workflow `release.yml`, environment `release`.
Subsequent releases use the short-lived token action, which revokes its token on exit.
No permanent crates.io token belongs in the repository.

Before publication, verify the public key in `src/updates/keys.rs` against the
production signing identity. Consumers explicitly request beta versions.

Set repository variable `EXPECTED_ELIGIBILITY_KEY_SHA256` to the independently
verified production public key's DER SHA-256 fingerprint. This is public identity
metadata, not a private signing key. Releases fail if it is absent or mismatched;
do not populate it by blindly copying the source key being checked.
