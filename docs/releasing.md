# Releasing Saien

Status: the initial four-platform candidate and uploaded-artifact readback passed for commit `9256e93`. Final publication documents require a fresh candidate from their exact commit. The selected first version is `v0.1.0-beta.1`; publication remains a separate step. This document does not mean a release or downloadable package already exists.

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

Use cargo-dist archive names: `saien-<target>.tar.gz` on Unix and `saien-<target>.zip` on Windows. The GitHub release tag identifies the version; verify the embedded version when testing. Unix archives have a single `saien-<target>/` top-level directory; Windows ZIP entries are at the archive root. Keep these standard layouts rather than repacking. The payload is:

- The native executable at the directory root
- `LICENSE`, `README.md`, and `CHANGELOG.md`
- `docs/` so the README's relative documentation links remain usable
- `examples/templates/ta-module/` and `examples/templates/ta-feature/`, including their descriptors and complete file trees
- `THIRD-PARTY-LICENSES.html`, generated from the locked dependency graph

Preserve executable permissions in Unix archives and original template bytes on all platforms. Exclude `.git/`, build output, local scratch tickets, credentials, and unrelated working files. Use cargo-dist automatic README, license, and changelog inclusion, plus an explicit `include` list for `docs`, `examples`, and the generated dependency report. Include `examples`, not `examples/templates`, so the archive retains `examples/templates/...`. This list accepts files and directories, not glob patterns.

Generate the dependency report with build-time tool `cargo-about` pinned to `0.9.3`, with its `cli` feature. It is not a runtime dependency of Saien. Track `about.toml` and `about.hbs`, review the report's crate coverage, and fail on unresolved license information instead of suppressing it. Its documented initialization and generation commands are in the [cargo-about documentation](https://github.com/EmbarkStudios/cargo-about#generate-license-information-for-your-own-project). The prepare job generates this report once for all four configured targets, then passes the same report to each packaging job. Development-only dependencies are excluded; build and transitive dependencies remain included.

Do not describe this generated report as a substitute for reviewing the applicable notices. Include any additional attribution files identified by that review before publication.

Set `source-tarball = false` for this scope; GitHub still provides its normal tag source downloads. Use cargo-dist SHA-256 outputs, including per-archive checksum files and its unified `sha256.sum`. Require entries for all four final archives; reject missing or unexpected archive entries before accepting a candidate. Do not rename or regenerate the reviewed packages. Verify each downloaded archive against its own entry; users should not need all four archives to verify one download.

## Candidate workflow

Use cargo-dist, pinned to the validated version, for planning and archive creation, with GitHub Actions as the runner. Keep the existing CI and audit gates. cargo-dist is a build-time tool, not a Saien runtime dependency. A root `dist-workspace.toml` may describe the existing single Cargo crate without changing it into a Cargo workspace.

The candidate workflow is manually triggered and runs only planning, local/global artifact builds, validation, and Actions artifact upload. It must have no release/tag-writing steps and read-only repository permissions. The tracked `.github/workflows/release-candidate.yml` is a thin wrapper for the first beta. `dist-workspace.toml` uses `ci = []`, so cargo-dist does not own or generate a publisher workflow.

The generated cargo-dist release workflow was inspected as part of the experiment. In `0.34.0`, it defaults to workflow-wide `contents: write`, including in dry-run mode. `dispatch-releases = true` replaces tag-push releases with manual dispatch. Its default `dry-run` input skips hosting, publishing, and announcing; entering a real release tag enables a different path that can publish. These are observed generated-YAML conditions, not a remotely executed workflow test. `create-release = false` does not disable publication. Do not install that full publisher as the first-beta candidate workflow without a deliberate publication gate.

Use the existing stable Rust toolchain, explicit target triples, locked dependency resolution, and warnings-denied Clippy. Keep a small archive-validation script for native execution, bundled templates, and byte preservation. Use generator-supported configuration for cargo-dist behavior rather than silently hand-editing generated CI.

The candidate flow is:

```text
Exact source commit
  -> four native build/test/package jobs
  -> unpack and smoke-test each archive
  -> collect four archives, checksums, and each local *-dist-manifest.json
  -> run the global build and verify sha256.sum covers all four archives
  -> maintainer reviews the artifacts
  -> separate GitHub prerelease publication
```

Upload and collect each local `*-dist-manifest.json` together with its archive and checksum. The global build consumes these manifests to generate the unified checksum file; merely placing archives in the directory is insufficient. Validate manifest target, source identity, and checksum coverage explicitly. A successful global build with an empty or incomplete checksum file is not a complete candidate.

All jobs default to read-only repository permissions. Artifact upload uses the Actions artifact mechanism. Publication uses the maintainer's authenticated `gh` session with repository write access; no new long-lived token or third-party account is required.

If a build, test, notice report, or package validation fails, do not assemble a complete candidate or publish the passing subset. Keep logs for diagnosis. Do not retry a failed workflow until the failure has been classified.

## Acceptance checks

For every target:

1. Run format, warnings-denied Clippy, behavior tests, and a locked release build. Require the existing audit gate to pass on the same source commit.
2. List the archive entries and verify the payload allowlist, platform-specific layout, native executable, example templates, documentation, and license report.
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
5. Create a GitHub draft with all four archives and `sha256.sum`, using `gh release create` with `--draft`, `--prerelease`, `--verify-tag`, `--latest=false`, and a reviewed notes file. Read back the tag target, draft status, asset contents, and checksums.
6. Publish the reviewed draft as a prerelease, then read back the public release and download links. Do not mark it as the latest stable release.

GitHub supports drafts, downloadable assets, and the prerelease flag; see [managing releases](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository). The installed GitHub CLI's `release create --help` was checked for the flags above.

A failed candidate build has no public-release effect. Before publication, fix or discard the draft/candidate. After publication, correct issues in `beta.2` with a new tag and fresh artifacts; do not replace a published beta's binary contents or retarget its tag. Record any withdrawal or replacement transparently.

## Implementation handoff

The implementation adds `dist-workspace.toml`, `.github/workflows/release-candidate.yml`, `scripts/release-candidate.py`, regression checks, and cargo-about configuration/template files. `Cargo.toml` provides repository metadata and a dist profile; package and lockfile versions are `0.1.0-beta.1`. Pin cargo-dist to `0.34.0` and cargo-about to `0.9.3`; revalidate behavior before upgrading them. The existing CI also runs the Python regression checks. No template or CLI runtime behavior changes.

The candidate workflow has no release-tag input, host/announce command, or repository write permission. Its prepare job audits the locked dependencies and generates notices and verifies their coverage against the build/runtime Cargo trees, four native jobs test and validate extracted archives, and the collect job checks source records, builds unified checksums, and re-downloads the final Actions artifact to verify uploaded bytes. The artifact is named `release-candidate-<full-source-sha>` and retained for 14 days. Review/download it before it expires; no automatic publication or retention extension occurs.

To run equivalent local checks, use Python 3.9+ (CI uses 3.12), cargo-dist `0.34.0`, cargo-about `0.9.3` with its `cli` feature, and the existing Rust workflow tools. A generated report is ignored by Git and must exist before packaging:

```sh
python3 -m unittest discover -s scripts -p 'test_*.py'
cargo about generate --locked --fail about.hbs --output-file THIRD-PARTY-LICENSES.html
python3 scripts/release-candidate.py notices
dist plan --output-format=json
cargo build --locked --profile dist --target aarch64-apple-darwin
dist build --artifacts=local --target=aarch64-apple-darwin --output-format=json > dist-manifest.json
cp dist-manifest.json target/distrib/aarch64-apple-darwin-dist-manifest.json
python3 scripts/release-candidate.py local --target aarch64-apple-darwin --sha "$(git rev-parse HEAD)"
```

Replace the example target with the native target of the current host. Local checks of uncommitted changes are development checks, not a publishable candidate. The workflow always checks out the exact event commit. After separately validated archives, manifests, and source records from all four native jobs have been collected under `target/distrib`, `python3 scripts/release-candidate.py collect --sha <full-source-sha>` verifies completeness before running the global build. `verify --directory <downloaded-directory> --sha <full-source-sha>` checks a downloaded candidate without rebuilding it.

A dry-run candidate and a later normal cargo-dist release are separate builds; identical source commits do not prove identical archive bytes. Publish the reviewed candidate artifacts through the manual procedure above.

Validate candidate builds on all four platforms. Only after the four packages are reviewable should the maintainer authorize the tag and publication steps. Do not add a tag-triggered automatic publisher in the first beta.

## Minimal validation evidence

A temporary copy of commit `bd67740` was used to evaluate cargo-dist `0.34.0`. The official macOS ARM64 tool archive was verified against its published SHA-256. Only the temporary copy gained repository metadata, a dist profile/configuration, generated CI, and the beta package/lockfile version. Saien dependency versions were unchanged. The experiment did not add release automation or change the version in the real repository.

The following checks passed:

- `dist generate` and `dist generate --check`; `dist plan --output-format=json` selected exactly the four native target/runner pairs above.
- `dist build --artifacts=local --target=aarch64-apple-darwin --output-format=json` produced the native archive and checksum.
- README, LICENSE, CHANGELOG, docs, and example files in the extracted archive matched their temporary-source bytes. `include = ["docs", "examples"]` preserved the intended template paths.
- The extracted executable reported `saien 0.1.0-beta.1`; help, copied templates under Chinese/spaced paths, module generation, feature addition without changing prior files, zero-write preview, conflict exit 2, binary copying, and mixed line-ending preservation passed.
- A global build with the local `*-dist-manifest.json` generated a matching one-archive `sha256.sum`. Without that manifest, the same command succeeded with an empty checksum file. Candidate acceptance must require all four expected entries rather than trusting the command exit status.

Windows, Linux, and Intel macOS were planned only, not built or executed in this experiment. The Windows flat layout was inspected in the plan, not tested by extracting a real Windows ZIP. No GitHub workflow was dispatched and no tag, draft, or prerelease was created. Third-party notice generation and four-platform Actions validation remain implementation work.

Configuration and behavior references: [cargo-dist configuration](https://axodotdev.github.io/cargo-dist/book/reference/config.html), [archive layouts](https://axodotdev.github.io/cargo-dist/book/artifacts/archives.html), and [CI customization](https://axodotdev.github.io/cargo-dist/book/ci/customizing.html).

## Local implementation validation

The candidate implementation passed formatting, warnings-denied Clippy, TODO review, and all 70 Rust tests on macOS ARM64. The Python candidate regressions and Actionlint `1.7.12` also passed. cargo-about `0.9.3` generated a real report with `--locked --fail`; a separate comparison against the normal/build Cargo trees verified coverage of all 35 required crate versions across the four targets.

A native dist archive containing that report was unpacked and validated by the tracked script, including documented examples and resource-byte preservation. Temporary paths are resolved before smoke testing to avoid macOS `/var` symlink aliases. This remains local development validation: remote four-platform builds, final artifact upload/readback, and the complete four-archive collection must pass in Actions before a release candidate is accepted. Unit-test fixtures used for aggregate failure checks are not distributable binaries.
