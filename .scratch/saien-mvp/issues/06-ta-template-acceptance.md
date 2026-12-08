# 06: Use shared Ta templates to accept the cross-platform MVP

**What to build:** A developer can share local Ta module and feature templates with a colleague, preview and generate both, and understand the remaining manual integration steps. The end-to-end example accepts the complete MVP on the three supported operating-system families.

**Blocked by:** 05: Choose whether to retain or clean after a write failure

**Status:** ready-for-agent

**Execution:** completed

## Acceptance criteria

- [x] Provide complete locally usable module and feature templates based on the agreed public format, using authored example content rather than private project credentials or proprietary implementation code.
- [x] The module example produces matching HTML and JavaScript entries, module routing and an initial feature; the feature example adds Vue and route files inside an existing module without replacing prior content.
- [x] Generated entry references and route imports agree with the produced names and structure. Document manual route aggregation, build-entry registration and menu setup; do not claim automatic integration.
- [x] Explain template sharing, required values, defaults, preview, generation, conflict behavior, failure choices and limitations. Reuse the existing template reference documentation as the example destination.
- [x] Run complete CLI and filesystem acceptance checks on Windows, macOS and Linux, including Chinese names, ASCII aliases, deterministic preview, byte and newline preservation, no-overwrite behavior and applicable failure policies.
- [x] Extend the existing CI check job to execute behavioral tests on all three OS families without adding release, deployment or scheduled workflows. Keep the existing audit gate and locked build policy.
- [x] Preserve local-only operation: no template service account, download or script hook is required; included script files are ordinary output resources and never automatically executed.
- [x] Recheck the full MVP acceptance catalog and all previous slice regressions, including zero-write errors and mixed cleanup results. Record environment-dependent exclusions honestly; tests must not silently pass unexercised platform behavior.
- [x] Complete the agreed formatting, warnings-denied lint, TODO review and test checks. Do not introduce a workspace, plugin protocol, broad abstractions or production features beyond the approved scope.

## Specification coverage

MVP acceptance cases: A12, A66, A67. These IDs identify behavior covered by this slice; overlapping IDs must remain passing in later slices. Read the canonical requirements and architecture through the configured domain-doc rules.

## Implementation guardrails

Use the approved single-crate lightweight architecture, concrete module interfaces, dependency choices and test strategy. Exercise the highest practical existing interface; add only the planned narrow test hooks for deterministic failures. Scope-limited intermediate slices must reject capabilities they have not connected rather than silently downgrading them.

Ticket publication is planning only. Implementation requires a separate user instruction.

## Comments

### 2026-12-08 — Local implementation and acceptance

- Added authored `examples/templates/ta-module` (six files) and `ta-feature` (two files), matching entries, router imports and Vue interpolation escaping. Added complete local usage/sharing/manual-integration documentation in `docs/template-reference.md`. No private credentials, services or framework implementation were copied.
- Added real CLI tests for copied templates, two modules, Chinese/custom names, defaults, repeat conflicts, original-file preservation, mixed LF/CRLF and binary bytes, scripts remaining ordinary resources, creation-order-independent preview, ASCII conflicts and filesystem Unicode aliases. Added explicit Windows name/surrogate tests and Linux invalid raw source-name tests.
- Extended only the existing check job to the three OS matrix; preserved its original steps, audit job and locked build policy. Parsed the YAML and compared the unchanged jobs/steps to baseline.
- macOS validation: rustfmt, locked offline Cargo check, warnings-denied Clippy, cargo todo, 70 Nextest tests and release build passed. Release CLI module/feature preview and generation passed; Node parsed the seven generated JS/Vue script sections as ECMAScript modules. This is syntax/file generation validation, not a host Ta application build or browser integration test.
- Windows and Linux execution remains pending. The repository has no Git remote, and the configured local Docker socket is unavailable, so neither a remote CI run nor a Linux container was exercised. The cross-platform criterion above remains unchecked; task 06 and A66 are not fully accepted yet.
- Platform exclusions are explicit cfg gates, not success-returning skips: Windows reserved-name/unpaired-surrogate tests require Windows; Unix mode bits, raw invalid output arguments and file-size limits require Unix; invalid raw source-byte creation is Linux-only because this macOS filesystem rejected the fixture with EILSEQ. Windows symlink creation failures fail the test rather than hiding missing privileges. Filesystem Unicode distinction is measured independently, then the relevant preservation/no-overwrite branch is asserted.

- Independent Standards and Spec reviews against baseline `dc976d0` found no required code or documentation changes. Both confirmed that A66 remains open until Windows/Linux runtime evidence is available.

### Full MVP catalog review

The table maps all A1–A84 cases to behavioral evidence. A platform-specific path is only accepted when run on that platform; the macOS run does not close Windows/Linux entries. Previous slice regressions remain part of the same suite.

| Cases | Behavioral evidence |
| --- | --- |
| A1, A2, A3, A4, A6, A12, A13, A18, A19, A41, A62, A67 | `tests/ta_templates.rs`: copied templates, two modules, explicit/default values, consistent imports, Chinese feature and prior-file snapshots; template-reference manual steps |
| A5, A20, A32, A35, A42, A53, A55, A56, A57, A58, A59, A60, A61 | `tests/validation.rs`, `tests/variables.rs`: invalid schema/types/input, required values, UTF-8, read versus validation errors, CLI syntax/help |
| A8, A9, A10, A36, A47, A52, A74, A75, A78, A80 | `tests/preview.rs`, `tests/boundaries.rs`, `tests/acceptance.rs`: zero writes, structural conflicts, empty directories, fixed ordering and directory accounting |
| A7, A14, A29, A31, A34, A38, A40, A44, A63, A64, A65, A76, A77, A84 | `tests/acceptance.rs`: explicit spellings, empty defaults, mixed bytes/newlines, all policies before writes, ASCII/Unicode conflicts, default directory modes and OS-specific name tests; platform gates apply |
| A11, A19, A33, A51, A65, A73, A79 | `tests/generation.rs`, `tests/boundaries.rs`: real generation, repeat conflicts, relative paths, exact bytes, actual counts, source modes and output channels |
| A15, A16, A17, A31, A34, A38, A40, A68, A69, A70, A71 | `src/template.rs` tests, `tests/variables.rs`: one-pass substitution, escapes, diagnostic positions, invalid expressions and path input restrictions |
| A30, A37, A39, A43, A72 | `tests/variables.rs`: duplicate/unknown inputs, invalid variable/path names and final-name collisions |
| A45, A46, A47, A48, A63, A64, A73, A75, A76, A77, A84 | `tests/boundaries.rs`, `tests/acceptance.rs`, plan/execution tests: overlap, symlinks, OS names, aliases and exclusive-create/conflict protection; Windows/Linux-specific execution passed in CI (see completion evidence below) |
| A21, A22, A23, A24, A25, A26, A27, A28, A29, A49, A50, A54, A81, A82, A83 | `src/execution.rs`, `src/execution/cleanup.rs`, `src/app.rs`, `src/terminal.rs` tests: real partial writes, actual records, all supplied choices, unknown/modified/replaced entries, mixed cleanup, EOF/errors, exit codes and diagnostic deduplication; Unix CLI resource-limit regression in `tests/generation.rs` |
| A66 | Passed: Windows 63, macOS 70, Linux 71 tests; all check jobs and audit successful in [CI run 47983128429](https://github.com/Orangex-position0/saien/actions/runs/47983128429) |


### 2026-12-08 — Cross-platform acceptance completed

- Repository `Orangex-position0/saien` is connected and master was pushed. Added the previously untracked toolchain/format and project guidance files in `f33d906`, verified in an independent checkout.
- The first CI run exposed Windows checkout CRLF versus rustfmt's Unix newline policy. Reproduced the failure with `core.autocrlf=true`; `6ecdd47` adds `*.rs text eol=lf` in `.gitattributes`. The same checkout then passed rustfmt, and the existing CI format gate remains the regression guard.
- [CI run 47983128429](https://github.com/Orangex-position0/saien/actions/runs/47983128429) passed on commit `6ecdd47d5ef6c8096f5a447f915cfa306f7d7f64`: Windows 63/63 tests, macOS 70/70, Linux 71/71, zero skipped tests on each compiled platform suite. Format, warnings-denied Clippy, locked Nextest and locked release builds passed on all three systems; cargo audit passed independently.
- Different totals reflect the documented platform-specific cfg tests. Windows reserved names/surrogates and Linux raw source-name behavior are now exercised. Previous pending statements above are historical; A66 and the final unchecked criterion are now satisfied. No release or deployment was created.


### 2026-12-08 — Noninteractive CLI test scheduling regression

- The follow-up [CI run 47989427196](https://github.com/Orangex-position0/saien/actions/runs/47989427196) exposed a Linux test race: the CLI could exit before its parent test wrote `clean` to stdin, causing the test's write unwrap to fail with BrokenPipe.
- Added deterministic default/explicit-ask cases that keep stdin open, wait for the child to exit, then write. The previous unwrap failed locally with BrokenPipe (red). The write helper now accepts only BrokenPipe; other write errors fail. Timeout, exit 1, stderr-only diagnostics, no cleanup and exact partial-content assertions remain enforced (green).
- Independent Standards and Spec re-reviews found no issues. The added post-exit schedule directly guards the previously untested ordering, and the same complete three-OS matrix remains required after this fix.
