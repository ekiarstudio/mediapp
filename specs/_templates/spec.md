# Spec NNN · Feature name

| | |
|---|---|
| **Status** | Draft |
| **Owner** | |
| **Created** | YYYY-MM-DD |
| **Depends on** | S000, ... |
| **Mockup** | `docs/plan/...` (reference only) |

WHAT and WHY only. No technology, no file or function names; those go in `plan.md`.

## Context and goal

Two or three sentences: the problem, who has it, what they can do once this exists.

## Users

Who uses this and in what situation.

## User stories

- **H1** As a ..., I want ..., so that ...

## Functional requirements

EARS notation. Each one is testable as written and is an acceptance criterion.

- **SNNN-R1** WHEN <trigger>, THE APP SHALL <response>.
- **SNNN-R2** WHILE <state>, THE APP SHALL <response>.
- **SNNN-R3** IF <unwanted condition>, THEN THE APP SHALL <response>.

## Non-functional requirements

Performance targets (measurable, on the reference machine defined in S001),
platforms, accessibility, languages.

- **SNNN-N1** ...

## Output and naming

Only for features that write files: where the result goes and what it is
called. Must follow article II of the constitution.

## Edge cases

Empty input, huge input, unsupported format, no disk space, cancelled midway,
file changed or removed while working, offline.

## Out of scope

What this spec deliberately does not cover, and where it is covered instead.

## Done when

The short list that tells the owner this feature is finished.

## Open questions

- [NEEDS CLARIFICATION] Question, and who can answer it.

A spec with open questions cannot be approved.

## Changelog

- YYYY-MM-DD: drafted.
