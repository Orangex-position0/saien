# 04: Safely clean this invocation after a generation failure

**What to build:** Developers can explicitly request cleanup after a generation failure and receive a faithful report of what was removed or retained. Cleanup protects pre-existing content and modifications made by other programs.

**Blocked by:** 03: Generate files and retain partial results on failure

**Status:** ready-for-agent

**Execution:** completed

## Acceptance criteria

- [x] An explicitly selected clean-on-error policy calls cleanup without asking. A successful invocation does not clean up; preview and pre-write validation errors never trigger cleanup.
- [x] Cleanup candidates come only from actual creation records, including incomplete writes; do not use the full generation plan as a deletion list.
- [x] Check current identity and content against recorded evidence close to deletion. Preserve replaced, modified, symlinked or unverifiable entries with a reason; a matching identity alone is insufficient.
- [x] Remove safe file candidates first, then this invocation's directories deepest first only when empty and still attributable to this run. Never recursively delete a tree or remove a reused directory.
- [x] Continue cleanup of independent safe entries after one deletion fails. Preserve directories made nonempty by retained, failed or externally added content.
- [x] The cleanup report accounts for each candidate exactly once as removed, retained or deletion-failed, with reasons and remaining locations. Unfinished files remain distinguishable.
- [x] Preserve the original generation error alongside cleanup errors. Even a fully successful cleanup leaves generation failed with exit code 1; clearly state when this invocation's created content has all been cleaned.
- [x] Add real-filesystem tests for preserved originals, modified and replaced generated files, externally populated directories, partial writes, and mixed cleanup outcomes using deterministic test-only failure points. No persistent journal or crash recovery is added.

## Specification coverage

MVP acceptance cases: A22, A23, A24, A28, A49, A81, A82, A83. These IDs identify behavior covered by this slice; overlapping IDs must remain passing in later slices. Read the canonical requirements and architecture through the configured domain-doc rules.

## Implementation guardrails

Use the approved single-crate lightweight architecture, concrete module interfaces, dependency choices and test strategy. Exercise the highest practical existing interface; add only the planned narrow test hooks for deterministic failures. Scope-limited intermediate slices must reject capabilities they have not connected rather than silently downgrading them.

Ticket publication is planning only. Implementation requires a separate user instruction.

## Comments

### 2026-12-06 — Implementation completed

- Explicit `--on-error clean` now cleans actual creation records only after execution fails. Success, preview and pre-write errors do not clean; ask remains unsupported until task 05.
- Added an internal execution cleanup module. It verifies path/type/identity and actual written bytes, removes safe files before empty directories deepest first, and retains modified, replaced, symlinked or unverifiable entries with reasons. Independent candidates continue after a deletion failure.
- Reports preserve the original generation error, file/directory type and unfinished state, and distinguish removed, retained and deletion-failed entries. Already absent candidates are explicitly identified, separately counted and not misreported as remaining content or deletion performed by Saien.
- Real-filesystem tests cover original content, partial writes, same-length modifications, same-content replacements, unknown identity, replaced directories, external additions, symbolic links, injected deletion failures and partially/wholly absent output trees.
- Validation: rustfmt, locked offline Cargo check, Clippy with warnings denied, cargo todo, 54 Nextest tests and release build passed locally on macOS. Windows/Linux runtime validation remains pending.
- A release-binary smoke test used child-process RLIMIT_FSIZE to produce a real partial write: keep retained exactly 3 bytes, clean removed the partial file and new output directory, both wrote diagnostics only to stderr and exited 1.
- Standards and Spec reviews against baseline `e7136fe` initially found missing entry types and absent entries miscounted as remaining. Both were fixed, covered by regressions and passed independent re-review. No interaction, persistent journal or crash recovery was added.
