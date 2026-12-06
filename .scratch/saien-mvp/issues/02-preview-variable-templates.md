# 02: Preview templates with variables and text rendering

**What to build:** Developers can preview the actual names and content implied by their variable values, with useful diagnostics and no target writes. This extends the existing preview path rather than introducing another renderer or planner.

**Blocked by:** 01: Preview a local template without variables

**Status:** ready-for-agent

**Execution:** completed

## Acceptance criteria

- [x] Validate the descriptor schema, required version and nonblank name, optional template description, required nonblank variable descriptions, ASCII variable names, and string-only defaults. Unknown fields are errors.
- [x] Preserve repeated variable input long enough to reject duplicate keys, even with identical values. Reject unknown input keys and missing required values; split an assignment at its first equals sign only.
- [x] Explicit strings override defaults, including explicit empty strings. Strings resembling numbers or booleans remain strings; no automatic naming-style conversion occurs.
- [x] The small sequential renderer accepts optional whitespace around a variable name, rejects internal whitespace, empty or unclosed placeholders, unknown placeholders and unsupported expressions, and reports source and position.
- [x] Text escaping preserves literal opening delimiters without querying a variable. Inserted values and escaped output are not parsed again.
- [x] Render directory and file names by component. A path variable cannot introduce either platform's directory separator or resolve to an empty, dot or parent component. The same value remains valid in ordinary text if it violates no text rule.
- [x] Name rendering supports variable substitution but no literal-placeholder escape. Detect collisions after substitution and removal of a text file's trailing marker; directory names do not lose this file marker.
- [x] Render only marked UTF-8 text content, retain its existing line endings, and copy other content as bytes. A source-content rendering error fails before any target write.
- [x] Previews use the complete rendered plan and preserve the path protections, output channels, ordering and counts from the literal preview slice. Formal generation remains explicitly unavailable until the generation slice.
- [x] Cover behavior with table-driven renderer and descriptor tests plus CLI previews and temporary-directory conflict tests; tests assert results and diagnostics rather than private helper call sequences.

## Specification coverage

MVP acceptance cases: A3, A4, A5, A6, A7, A13, A15, A16, A17, A18, A30, A31, A32, A34, A35, A37, A38, A39, A40, A41, A43, A44, A56, A58, A59, A60, A61, A68, A69, A70, A71, A72. These IDs identify behavior covered by this slice; overlapping IDs must remain passing in later slices. Read the canonical requirements and architecture through the configured domain-doc rules.

## Implementation guardrails

Use the approved single-crate lightweight architecture, concrete module interfaces, dependency choices and test strategy. Exercise the highest practical existing interface; add only the planned narrow test hooks for deterministic failures. Scope-limited intermediate slices must reject capabilities they have not connected rather than silently downgrading them.

Ticket publication is planning only. Implementation requires a separate user instruction.

## Comments

### 2026-12-06 — Task 02 completed

- Connected descriptor variables, string defaults, explicit input precedence, duplicate/unknown/missing assignment checks, first-equals splitting and explicit empty values to the existing preview path.
- Added one sequential renderer for source names and marked text, with text-only opening-delimiter escaping, original Unicode-aware source positions and no second evaluation of inserted values. Name substitution cannot inject directory separators; final names and collisions remain checked by the planner.
- Ordinary resources retain their source bytes; text markers are determined by source file type, and directory marker-looking suffixes remain intact. Preview still performs no target writes, and formal generation remains rejected.
- Standards and Spec review against task 01 commit c72ad60 found no blocking issues. No dependency or workflow expansion was required.
- Verified 32 tests on macOS with zero skipped tests, formatting, all-target warnings-denied Clippy, TODO review and locked release build. Windows/Linux CI remains unexecuted locally; cross-platform acceptance remains a later task.
