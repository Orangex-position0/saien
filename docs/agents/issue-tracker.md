# Issue Tracker: Local Markdown

## Sources and locations

- Track each feature under `.scratch/<feature-slug>/`.
- Store one implementation ticket per file at `.scratch/<feature-slug>/issues/<NN>-<slug>.md`, numbered from `01` in dependency order.
- The current MVP requirements are maintained in `docs/spec.md`; architecture decisions and module contracts are maintained in `docs/architecture.md`. Reference them rather than copying their contents into a second full spec.
- For future features, store tracker specs at `.scratch/<feature-slug>/spec.md` unless the ticket explicitly references another canonical spec.

## Ticket operations

- When a skill says to publish, create a local Markdown file; do not call a remote tracker.
- When a skill says to fetch, read the referenced local file.
- Record triage state near the top as `Status: <label>`, using `triage-labels.md`; Markdown bold labels such as `**Status:**` are equivalent.
- List blocking tickets under `Blocked by`. Work only on tickets whose blockers are complete.
- Tickets produced by `to-tickets` are `ready-for-agent` and do not need a separate triage pass. Approval of the breakdown does not mean implementation has started.
- Append subsequent discussion under `## Comments`, preserving the existing ticket body and history.
- Keep local tracker files versionable; do not ignore `.scratch/` by default.
