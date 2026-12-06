# 01: Preview a local template without variables

**What to build:** Developers can inspect a literal local template through the actual CLI and receive a complete, deterministic, zero-write preview. This establishes the real input-to-plan-to-output path and the first behavior tests, rather than isolated module scaffolding.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

**Execution:** completed

## Acceptance criteria

- [x] A valid descriptor with no variables loads; omitted template description and an omitted or empty variable table are accepted. Unsupported descriptor versions and malformed required metadata fail before target mutation.
- [x] Literal directories, empty directories, text-template filenames with the trailing marker removed, and ordinary resources appear in the preview. Ordinary resources preserve bytes; text templates validate UTF-8 before use.
- [x] Relative input and output locations use the invocation working directory. The output location need not exist; preview never creates it or any parents.
- [x] The complete plan is validated before display as successful: reject target overlap, symlinks, invalid names, non-UTF-8 names, output escape, final-path duplicates, file/directory conflicts, existing files, and ASCII case aliases, including existing directory aliases.
- [x] Shared parent directory requirements are consolidated; distinct source entries that resolve to the same final output are rejected. Existing exact-name real directories may be reused.
- [x] Directories sort shallowest first, with relative-path tie breaking; files sort by relative path. Comparisons use original UTF-8 bytes by path component and are locale independent; conflict keys fold ASCII only.
- [x] Preview lists planned new files and directories, marks that nothing was written, excludes reused directories from new counts, and includes any output root or necessary parents that would be created.
- [x] Preview output uses stdout; diagnostics use stderr. Successful preview returns 0, validation errors 2, and read failures 1. Help and version use the argument parser's behavior.
- [x] This slice supports literal preview only. Variable-dependent inputs and formal generation requests are explicitly rejected without writes; they must not silently become previews or partially supported generation.
- [x] Add real CLI and temporary-directory behavior tests, including a conflict late in traversal with zero writes. Remove the bootstrap no-tests warning exemption from both local test hooks and CI once these tests exist.

## Specification coverage

MVP acceptance cases: A8, A9, A10, A14, A20, A29, A33, A36, A42, A45, A46, A47, A48, A52, A53, A55, A57, A62, A63, A64, A74, A75, A76, A77, A78, A79, A80, A84. These IDs identify behavior covered by this slice; overlapping IDs must remain passing in later slices. Read the canonical requirements and architecture through the configured domain-doc rules.

## Implementation guardrails

Use the approved single-crate lightweight architecture, concrete module interfaces, dependency choices and test strategy. Exercise the highest practical existing interface; add only the planned narrow test hooks for deterministic failures. Scope-limited intermediate slices must reject capabilities they have not connected rather than silently downgrading them.

Ticket publication is planning only. Implementation requires a separate user instruction.

## Comments

### 2026-12-06 — Task 01 completed

- Implemented the literal-preview CLI, descriptor validation, byte-owning plan, path and conflict checks, sorted output, and explicit rejection of variable rendering and formal generation. No later ticket was implemented.
- Preserved missing output roots and parents during preview and failures. Existing content remains unchanged, including case-alias conflicts and source/target symlink scenarios.
- Both review axes used the approved task-start snapshot because the repository initially had no commits. Fixed the filesystem case-alias overlap bug and moved literal-template semantics back into the template module; reviewer rechecks found no remaining blocking findings. Fixture deduplication remains an optional future improvement.
- Verified 17 tests on macOS with zero skipped tests, formatting, warnings-denied Clippy, TODO review, locked release build, and prek config validation. Windows/Linux remote execution remains for cross-platform acceptance; it is not claimed by these local results.
- Local hooks and CI now fail when no tests are found. Application workflow dependencies were not globally installed.
