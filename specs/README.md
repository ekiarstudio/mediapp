# How specs work here

This project uses spec-driven development in two stages:

- **Spec-first.** A feature starts as a written spec that the owners agree on.
  Nothing is built until a human has approved it.
- **Spec-anchored.** Once built, the spec is not thrown away. It stays next to
  the code and is kept true for as long as the feature exists. Whoever changes
  the behaviour changes the spec first, then the code.

We do not go further than that. Code is written and edited by hand and by
agents; it is not regenerated from specs.

## The flow

```
Constitution -> Spec -> Clarify -> Plan -> Tasks -> Implement -> Validate -> Change
                                           (one task at a time,            (spec first,
                                            tests first)                    then code)
```

| Step | What happens | Output | Gate |
|---|---|---|---|
| Constitution | Short, checkable principles for the whole project. Done once, amended rarely. | `CONSTITUTION.md` | Owner ratifies |
| Spec | Interview the owner, then write WHAT and WHY only. No code, no technology, no file names. | `spec.md` | |
| Clarify | Review the spec as a tester would: ambiguities, contradictions, missing edge cases, conflicts with the constitution. Detect only; the owner resolves. | Spec with no `[NEEDS CLARIFICATION]` left | Owner approves the spec |
| Plan | HOW: modules, data model, each decision with the alternative that was rejected, test strategy, which requirement each part covers. Still no code. | `plan.md` | Owner approves the plan |
| Tasks | Split the plan into small tasks (about 30 minutes each), each with the requirements it covers and a "Done when" line. | `tasks.md` | |
| Implement | Every task of the approved plan, in order, in one batch. Tests first for each. Tick each task, stop after the last. | Code and tests | Human reviews the batch |
| Validate | Go through every requirement, name the test that covers it and its result. Verdict: is the spec met? | Validation table in `tasks.md` | Owner accepts; spec becomes Implemented |
| Change | A new or changed requirement edits the spec first and shows the diff. Code follows only after approval. | Spec diff, then code | Owner approves the diff |

## The folder for one feature

```
specs/014-video-speed/
  spec.md     what and why, in user terms
  plan.md     how it will be built
  tasks.md    ordered small tasks, then the validation table
```

Templates are in `specs/_templates/`. The list of all specs and their status is
`specs/ROADMAP.md`.

## Status of a spec

| Status | Meaning |
|---|---|
| Draft | Being written. `[NEEDS CLARIFICATION]` items allowed. |
| Approved | No open items. The owner has approved it. A plan may be written. |
| In progress | Plan approved, tasks under way. |
| Implemented | Validated: every requirement has a passing test. The spec is now anchored. |
| Superseded | Replaced by another spec, which it names. Kept for history. |

**Deferred decisions.** The owner may approve a spec while postponing a
decision that does not change what is built next. Each one is listed in the
spec under "Deferred decisions" with the spec that must settle it, and that
later spec cannot be approved until it is settled. Only the owner defers a
decision; an author marks it `[NEEDS CLARIFICATION]` and asks.

## Writing requirements

Functional requirements use EARS notation, so each one can be tested as written:

- `WHEN <trigger>, THE APP SHALL <response>.`
- `WHILE <state>, THE APP SHALL <response>.`
- `IF <unwanted condition>, THEN THE APP SHALL <response>.`
- `THE APP SHALL <response>.` (always true)

Each requirement has a permanent ID, for example `S014-R3`. Each requirement is
also an acceptance criterion: the feature is done when all of them pass.

## Anchoring rules

These keep specs true after the first build.

- **Traceability.** Every functional requirement ID is named by at least one
  automated test: the test's name starts with the ID in lower case, for
  example `s014_r3_keeps_audio_pitch`. A comment does not count, and neither
  does a test marked to be skipped. A test that runs only on some systems
  counts if it is always declared and skips itself at run time on the others.
  Non-functional requirements (`N`) need no test, but a test may name them. A
  Superseded spec needs no tests; its IDs stay valid unless marked removed. A
  check in CI, delivered by spec 001, fails when an Implemented spec has a
  functional requirement with no test, or a test names a requirement that
  does not exist or is marked removed.
- **Changes start in the spec.** Edit the spec, show the diff, get it approved,
  then change the code. Both land together.
- **Bug or wrong spec?** If the code disagrees with the spec, either the code
  has a bug (fix the code) or the spec was wrong (amend the spec). Decide with
  the owner. They are never left disagreeing.
- **The spec describes the present.** Rewrite the text so it is correct today
  and note what changed in its changelog. Do not stack "update" sections.
- **IDs are permanent.** A removed requirement keeps its ID, marked
  `(removed YYYY-MM-DD)`. IDs are never reused or renumbered.
- **Small changes use the same path, shortened.** A change that touches one or
  two requirements needs the spec diff and its approval, and can skip a new plan.

## What goes where

| Question | File |
|---|---|
| What must always be true of this project? | `CONSTITUTION.md` |
| What is the product and how is it organised? | `specs/000-product/spec.md` |
| What does this feature do for the user? | `specs/NNN-slug/spec.md` |
| How will we build it? | `specs/NNN-slug/plan.md` |
| What do I do next? | `specs/NNN-slug/tasks.md` |
| Why did we choose X over Y? | `docs/DECISIONS.md` |
| How should an agent behave in this repo? | `AGENTS.md` |

## Sources

- The flow, the EARS requirements and the one-task-at-a-time rule follow
  MoureDev's course repository `mouredev/hello-sdd`.
- The spec-first, spec-anchored and spec-as-source levels come from the paper
  "Spec-Driven Development" (arXiv 2602.00180) and Birgitta Böckeler's article
  "Understanding Spec-Driven-Development" on martinfowler.com.
- The guardrails for agents (limited write access, tests before merge, human
  review of every change, a record of what the agent did) follow IBM's
  "What is agentic coding?".
- Everything here is plain Markdown. No tool is required.
