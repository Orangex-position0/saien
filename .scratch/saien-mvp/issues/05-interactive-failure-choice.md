# 05: Choose whether to retain or clean after a write failure

**What to build:** Developers receive the default failure choice in an interactive terminal, while scripts complete without waiting for input. The complete ask, keep and clean policies are now available through the CLI.

**Blocked by:** 04: Safely clean this invocation after a generation failure

**Status:** ready-for-agent

**Execution:** completed

## Acceptance criteria

- [x] Make ask the default failure policy and retain explicit keep and clean. Ask is invoked only for a caught write-phase failure; successful runs, previews, plan failures and explicit keep/clean never call the choice function.
- [x] The entry point supplies a concrete selection function receiving read-only failure context and actual creation information. The use case interprets its result and alone decides whether to request cleanup.
- [x] An interactive ask displays the failure and actual creation list and offers retain or clean. Prompts and intermediate diagnostics go to stderr, never into redirected normal output.
- [x] With no usable interactive terminal, default ask and explicit ask preserve content and exit 1 promptly without reading indefinitely. Canceling a choice or closing its input also preserves content and returns failure.
- [x] The choice function does not create or delete files or terminate the process. Core planning and execution remain independent of the concrete terminal and argument parser.
- [x] Final output emphasizes the chosen action and current remaining content instead of repeating identical pre-choice diagnostics and lists. Keep original error information in the returned result, regardless of what was printed.
- [x] Test use-case branches through the supplied selection function and test terminal input parsing separately. Include noninteractive CLI checks and output-channel assertions; do not add a terminal simulator framework or event bus.

## Specification coverage

MVP acceptance cases: A25, A26, A29, A50, A79, A81, A82, A83. These IDs identify behavior covered by this slice; overlapping IDs must remain passing in later slices. Read the canonical requirements and architecture through the configured domain-doc rules.

## Implementation guardrails

Use the approved single-crate lightweight architecture, concrete module interfaces, dependency choices and test strategy. Exercise the highest practical existing interface; add only the planned narrow test hooks for deterministic failures. Scope-limited intermediate slices must reject capabilities they have not connected rather than silently downgrading them.

Ticket publication is planning only. Implementation requires a separate user instruction.

## Comments

### 2026-12-07 — Implementation and validation

- Connected default and explicit ask to a concrete selection function supplied by main. App alone interprets Keep/Clean/Cancelled/Unavailable and requests cleanup; the original generation error and actual creation record are preserved.
- Terminal checks stdin and stderr interactivity before reading. Interactive input accepts k/keep, c/clean and q/cancel; EOF, interrupted or invalid input streams preserve content. Invalid choice lines are retried; blank input never selects cleanup.
- Failure context and prompts use stderr. Presentation state stays outside core data; final output shows the action and remaining content or cleanup report without repeating the original diagnostics and creation list.
- Tests cover all supplied-choice branches, all policies bypassing selection on preview/success/validation failure, explicit keep/clean bypassing selection on execution failure, terminal parsing/errors/EOF, output deduplication and noninteractive CLI behavior. Unix CLI failure tests use a child-process file-size limit while stdin remains open with a clean command, proving noninteractive ask does not read it.
- Validation on macOS: rustfmt, locked offline Cargo check, Clippy with warnings denied, cargo todo, 62 Nextest tests and release build passed. Windows/Linux runtime validation remains pending.
- Release smoke checks used a real PTY plus RLIMIT_FSIZE: keep/clean/cancel/EOF produced the correct filesystem state, stderr-only diagnostics appeared once and all returned exit 1. TTY stdin with redirected stderr also preserved content without prompting.
- Independent Standards and Spec reviews against baseline `aa46f0b` found no required changes. Task 06 Ta template acceptance is not included in this slice.
