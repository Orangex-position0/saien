# Domain Docs

## Layout

Use a single context at the repository root: `CONTEXT.md` for domain vocabulary and `docs/adr/` for individual architecture decisions. The existing ADR template is a template, not an accepted decision.

## Read before domain work

- Read `docs/spec.md` for current MVP behavior and scope.
- Read the relevant sections of `docs/architecture.md` for module responsibilities, interfaces, and agreed implementation constraints.
- Read `CONTEXT.md` when present and ADRs relevant to the work. If these are absent, proceed without creating them just for setup.
- Treat `docs/roadmap.md` as proposals; it does not override approved requirements or architecture.

Use glossary terms when present, otherwise retain the names already agreed in the spec and architecture. Surface conflicts with approved requirements or ADRs before changing behavior.

Create glossary entries and numbered ADRs only when a domain term or durable decision is actually being recorded. Use the existing ADR template and the `adr-NNN-short-title.md` naming convention.
