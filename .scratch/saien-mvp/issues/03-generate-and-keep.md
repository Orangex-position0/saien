# 03: Generate files and retain partial results on failure

**What to build:** Developers can formally generate the previewed structure, add new content under existing directories, and explicitly choose to keep partial results after a write failure. Real creation records make the result inspectable and enable the subsequent cleanup slice.

**Blocked by:** 02: Preview templates with variables and text rendering

**Status:** ready-for-agent

**Execution:** completed

## Acceptance criteria

- [x] Formal generation works with the explicitly selected keep-on-error policy, using the same planner as preview. Other not-yet-supported write-failure policies are rejected before writes; do not silently treat ask or clean as keep.
- [x] Rebuild the plan on every invocation; an earlier preview is not a saved or locked plan. Execute its final bytes without re-reading or re-rendering the source template.
- [x] Create required parents before children and use exclusive file creation; recheck target types and protect against a new conflicting file after planning. Never overwrite prior content.
- [x] Existing directories are reused without becoming cleanup candidates. Record each actual new directory, including a newly created output root or parent, and each actual new file immediately after creation and before writing its contents.
- [x] Preserve creation identity, write state and the actual bytes successfully written, including interrupted files. Use the approved file identity dependency as an aid rather than an ownership proof on its own; uncertain state remains explicitly uncertain.
- [x] A failed operation returns its original I/O error and actual creation record, even when the record is empty. Keep mode does not ask or delete, stops further generation, reports actual remaining content with unfinished files marked, and exits 1.
- [x] Successful creation lists actual new files and directories on stdout and exits 0. Failed diagnostics and partial results use stderr. Reused directories do not inflate counts; source permissions are not copied.
- [x] Generating the same content twice fails the second time before writes and preserves the first result. Generate two differently named modules and add a feature under an existing module without changing its prior files.
- [x] Use real temporary files and a test-only deterministic fault point after creation and after a partial write. No production fault flag, filesystem trait layer or fake CLI success is introduced.

## Specification coverage

MVP acceptance cases: A1, A2, A11, A19, A21, A27, A51, A54, A65, A73, A74, A79, A80, A81. These IDs identify behavior covered by this slice; overlapping IDs must remain passing in later slices. Read the canonical requirements and architecture through the configured domain-doc rules.

## Implementation guardrails

Use the approved single-crate lightweight architecture, concrete module interfaces, dependency choices and test strategy. Exercise the highest practical existing interface; add only the planned narrow test hooks for deterministic failures. Scope-limited intermediate slices must reject capabilities they have not connected rather than silently downgrading them.

Ticket publication is planning only. Implementation requires a separate user instruction.

## Comments

### 2026-12-06 — Implementation completed

- Added formal generation with explicit `--on-error keep`, using the same freshly built plan as preview and its owned final bytes. Unsupported ask/clean policies fail before writes.
- Added exclusive file creation, target rechecks, reuse of existing directories, and immediate records of actual creations, file identity, written bytes and incomplete state. Keep-mode failures retain content and report the original error and actual results on stderr.
- Verified real CLI generation, repeated-generation rejection, two modules plus a new feature, source permission handling, cached plan bytes, target changes after planning, and deterministic test-only failures after creation and partial writes.
- Validation: rustfmt, Cargo check, Clippy with warnings denied, cargo todo, 44 Nextest tests, and release build passed with locked offline dependencies. Validation ran locally on macOS; Windows/Linux runtime validation remains pending.
- Independent Standards and Spec reviews against baseline `79df479` found no required changes. Task 04 cleanup and task 05 interaction are not implemented in this slice.
