# Releasing Saien

Status: proposed release procedure. The selected first version is `v0.1.0-beta.1`; implementation and publication are separate steps. This document does not mean a release or downloadable package already exists.

## First release scope

Publish a GitHub prerelease named **Saien v0.1.0-beta.1**, with four native binary packages and a SHA-256 checksum file. Keep source installation available. Defer crates.io, Homebrew, Scoop, installers, automatic updates, and code signing/notarization.

The first beta validates downloading, unpacking, and using the CLI. It adds no template language or runtime features.

## Build and verification matrix

Use explicit runner labels rather than moving `latest` labels for release candidates:

| Package target | Native runner | Format | Executable |
| --- | --- | --- | --- |
| `x86_64-pc-windows-msvc` | `windows-2022` | `.zip` | `saien.exe` |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | `.tar.gz` | `saien` |
| `aarch64-apple-darwin` | `macos-15` | `.tar.gz` | `saien` |
| `x86_64-apple-darwin` | `macos-15-intel` | `.tar.gz` | `saien` |

These labels and architectures were checked against the [GitHub-hosted runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners). Check their availability again before implementation if GitHub changes its images.

Each target must run tests and execute its own unpacked binary. An Apple Silicon CI job does not validate the Intel package. Record the runner OS, Rust version, target, and source commit in the workflow summary.

Compatibility claims must reflect the tested hosts. The Linux package uses GNU/glibc; Alpine/musl is outside this release. Record its required GLIBC symbol versions rather than promising arbitrary older Linux compatibility. The beta is unsigned and unnotarized; native runner smoke tests do not demonstrate browser-download quarantine or reputation handling on users' machines.

The fragile assumption is that one GNU Linux package meets the initial users' needs. If Alpine/musl or older glibc is required, add and validate a separate target before claiming support; do not relabel this package.

## Versions and source identity

Before candidate builds:

- Set the Cargo package version to `0.1.0-beta.1` and regenerate the root package entry in `Cargo.lock` using Cargo. Leave dependency versions unchanged.
- Require `saien --version` to print `saien 0.1.0-beta.1` for every target.
- Use a single exact commit for all packages, checks, and notices. Record that full SHA with the candidate artifacts.
- Keep the Git tag spelling `v0.1.0-beta.1`; the leading `v` is not part of the Cargo version.
- Prepare a `0.1.0-beta.1` changelog section from the current Unreleased entries. Use the actual publication date when publishing, and retain an Unreleased section for later changes.

Cargo supports prerelease version components; see the [Cargo manifest reference](https://doc.rust-lang.org/cargo/reference/manifest.html#the-version-field).

If source changes after packaging, build a new candidate from the new commit. Do not combine packages from different candidate runs.

## Package layout

Name each archive `saien-0.1.0-beta.1-<target>.<format>`, using the targets and formats in the matrix. Each archive contains one top-level directory with the same basename and this payload:

- The native executable at the directory root
- `LICENSE`, `README.md`, and `CHANGELOG.md`
- `docs/` so the README's relative documentation links remain usable
- `examples/templates/ta-module/` and `examples/templates/ta-feature/`, including their descriptors and complete file trees
- `THIRD-PARTY-LICENSES.html`, generated from the locked dependency graph

Preserve executable permissions in Unix archives and original template bytes on all platforms. Exclude `.git/`, build output, local scratch tickets, credentials, and unrelated working files. Build the payload from an explicit allowlist.

Generate the dependency report with build-time tool `cargo-about` pinned to `0.9.3`, with its `cli` feature. It is not a runtime dependency of Saien. Track `about.toml` and `about.hbs`, review the report's crate coverage, and fail on unresolved license information instead of suppressing it. Its documented initialization and generation commands are in the [cargo-about documentation](https://github.com/EmbarkStudios/cargo-about#generate-license-information-for-your-own-project). Tool installation and report generation still need to be exercised during implementation.

Do not describe this generated report as a substitute for reviewing the applicable notices. Include any additional attribution files identified by that review before publication.

Create `SHA256SUMS` beside the four archives, with one archive basename and SHA-256 digest per line. Generate it only after the archives are finalized. Verify each downloaded archive against its own entry; users should not need all four archives to verify one download.

## Candidate workflow

Add `.github/workflows/release-candidate.yml`, triggered manually with `workflow_dispatch`. It builds candidates and uploads Actions artifacts; it does not create tags or releases. Keep the existing CI and audit gates.

Use the existing stable Rust toolchain, explicit target triples, locked dependency resolution, and the current warnings-denied Clippy policy. Use native Unix shell and PowerShell steps already available on the runners; do not add an application runtime or a packaging framework.

The candidate flow is:

```text
Exact source commit
  -> four native build/test/package jobs
  -> unpack and smoke-test each archive
  -> collect exactly four archives and generate SHA256SUMS
  -> maintainer reviews the artifacts
  -> separate GitHub prerelease publication
```

All jobs default to read-only repository permissions. Artifact upload uses the Actions artifact mechanism. Publication uses the maintainer's authenticated `gh` session with repository write access; no new long-lived token or third-party account is required.

If a build, test, notice report, or package validation fails, do not assemble a complete candidate or publish the passing subset. Keep logs for diagnosis. Do not retry a failed workflow until the failure has been classified.

## Acceptance checks

For every target:

1. Run format, warnings-denied Clippy, behavior tests, and a locked release build. Require the existing audit gate to pass on the same source commit.
2. List the archive entries and verify the payload allowlist, top-level directory, native executable, example templates, documentation, and license report.
3. Unpack into a fresh directory and run that extracted executable, not the original build path. Verify its version and help output.
4. Copy a bundled template to a path containing spaces and Chinese characters. Preview and generate a module, then add a feature; verify matching references and unchanged prior files.
5. Repeat generation and require exit 2 with no overwrite. Verify a preview leaves no output directory. Preserve binary bytes and mixed text line endings in a temporary fixture.
6. Run the existing failure-policy and mixed-cleanup regressions. Test-only fault hooks remain test-only; do not add a production fault option for packaging tests.
7. Re-read the archives after upload and verify their checksums. Check the dependency report and readable local documentation links.

Record what was actually run. Platform-specific tests keep their explicit cfg gates. A successful binary build alone does not establish runtime support.

## Publication

Publish only the reviewed candidate from an exact successful commit:

1. Confirm repository identity, the current local/remote commit, all CI results, candidate run, four package names, checksums, version output, and release notes. Resolve any source drift by rebuilding.
2. Finalize the changelog date and README download/installation instructions before the final candidate run, so packaged documentation matches the release.
3. Obtain explicit approval to push the release tag and publish the prerelease. The selected beta version alone is not publication approval.
4. Create and push the annotated tag for that exact commit. Never move an existing release tag to a different commit.
5. Create a GitHub draft with all four archives and `SHA256SUMS`, using `gh release create` with `--draft`, `--prerelease`, `--verify-tag`, `--latest=false`, and a reviewed notes file. Read back the tag target, draft status, asset contents, and checksums.
6. Publish the reviewed draft as a prerelease, then read back the public release and download links. Do not mark it as the latest stable release.

GitHub supports drafts, downloadable assets, and the prerelease flag; see [managing releases](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository). The installed GitHub CLI's `release create --help` was checked for the flags above.

A failed candidate build has no public-release effect. Before publication, fix or discard the draft/candidate. After publication, correct issues in `beta.2` with a new tag and fresh artifacts; do not replace a published beta's binary contents or retarget its tag. Record any withdrawal or replacement transparently.

## Implementation handoff

The proposed implementation touches eight files: this guide, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `README.md`, `.github/workflows/release-candidate.yml`, `about.toml`, and `about.hbs`.

First implement and validate candidate builds. Only after the four packages are reviewable should the maintainer authorize the tag and publication steps. Do not add a tag-triggered automatic publisher in the first beta.
