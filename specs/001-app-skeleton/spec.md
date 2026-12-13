# Spec 001 · App skeleton and project checks

| | |
|---|---|
| **Status** | Implemented (accepted by the owners 2026-12-13, after T1 to T20 and the CI evidence) |
| **Owner** | Ekiar Studio |
| **Created** | 2026-12-13 |
| **Depends on** | S000, `CONSTITUTION.md`, D-002, D-017 to D-020 |
| **Mockup** | none (the window is empty in this spec) |

WHAT and WHY only. How it is built goes in `plan.md`.

## Context and goal

The repository holds documents and no code. Before any feature can be built,
there must be an app that opens, a single way to build and test it, and
automatic checks that hold every later change to the rules already agreed:
tests pass on three systems, every requirement of a finished spec has a test,
every dependency has an acceptable licence, and commits carry no AI
attribution.

This spec delivers that floor and nothing a user would call a feature. When it
is done, the next spec starts from a working, checked project.

## Users

- **The owners**, who review and merge every change.
- **Contributors**, human or agent, who clone the repository and work on a task.
- **People outside the studio**, who report problems. Their code is not
  accepted for now (D-022), but a pull request from a fork can still arrive
  and must be handled safely.

## User stories

- **H1** As a contributor, I want one documented way to set up, run and test
  the project, so that I can start a task without asking anyone.
- **H2** As an owner, I want every proposed change checked automatically on
  the three systems, so that I only review changes that already build and pass.
- **H3** As an owner, I want the specs and the tests compared automatically,
  so that a finished spec cannot drift away from the code unnoticed.
- **H4** As an owner, I want every dependency's licence checked, so that
  nothing is shipped that the project's licence does not allow.

## Functional requirements

**The app**

- **S001-R1** WHEN the app is started, THE APP SHALL open one main window that
  shows the product codename and the version number reported by the core.
- **S001-R2** WHEN the user closes the main window, THE APP SHALL exit and
  leave no process of its own running.
- **S001-R3** THE APP SHALL take its version number from a single place, used
  by the window, the core and the build.

**Working on the project**

- **S001-R4** WHEN a contributor follows the setup steps in `AGENTS.md` on
  Windows 11 with the listed tools installed, THE PROJECT SHALL start the app
  in development mode with one command.
- **S001-R5** THE PROJECT SHALL provide one documented command for each of:
  running all tests, checking formatting and code quality, and producing a
  release build (the app's executable, without an installer).
- **S001-R6** IF a tool required by the setup is missing or too old, THEN THE
  PROJECT SHALL stop and name the tool and the version it needs.
- **S001-R7** WHEN the tests are run with no network connection after setup
  has completed once, THE PROJECT SHALL run all of them.

**Automatic checks on proposed changes**

- **S001-R8** WHEN a change is proposed to the default branch, THE PROJECT
  SHALL run the tests and the formatting and code-quality checks on Windows,
  macOS and Linux, and report the result on the change.
- **S001-R9** WHEN a change is proposed from a fork, THE PROJECT SHALL run the
  same checks without access to any secret.
- **S001-R10** IF any check fails, THEN THE PROJECT SHALL mark the change as
  failing so that it cannot be merged without an owner overriding it.

S001-R8, R9 and R10 describe what the hosting service does. They are verified
by a test of the project's configuration, plus one real run recorded as
evidence in the validation table.

**Specs and tests stay together**

- **S001-R11** IF a spec with status Implemented has a functional requirement
  that no automated test names, THEN THE PROJECT SHALL fail the check and list
  the requirement.
- **S001-R12** IF a test names a requirement ID that no spec defines, or one
  marked removed, THEN THE PROJECT SHALL fail the check and list the test.
- **S001-R13** IF a spec file has a missing or unknown status, THEN THE
  PROJECT SHALL fail the check and name the file.
- **S001-R14** THE PROJECT SHALL run this check on every proposed change and
  with one documented command on a contributor's machine.

**Licences**

- **S001-R15** THE PROJECT SHALL carry the text of the GNU General Public
  License version 3 at its root and state "GPL-3.0-or-later" in the metadata
  of every package it defines.
- **S001-R16** THE PROJECT SHALL keep an inventory, generated from the
  project's own dependency data, of every third-party dependency and bundled
  binary with its name, version and licence.
- **S001-R17** IF a dependency has a licence that is not on the project's
  allowed list, or no stated licence, THEN THE PROJECT SHALL fail the check
  and name the dependency. The allowed list holds the licences compatible
  with GPL-3.0-or-later; the exact list is in the plan and the owners approve it.
  Tools used only to build or test the app, and not distributed with it, are
  checked against a second list in the plan, which the owners also approve.

**Commit rule**

- **S001-R18** IF a commit in a proposed change contains an AI co-author
  trailer, a session trailer or a "Generated with" line, THEN THE PROJECT
  SHALL fail the check and name the commit.

**Contributions**

- **S001-R19** THE PROJECT SHALL state, in a note at its root, that problem
  reports are welcome and that code from outside the studio is not accepted
  for now.

## Non-functional requirements

- **S001-N1** Supported system for running the app: Windows 11. The app is
  also built and tested on macOS and Linux by the automatic checks; no release
  is made for them in this spec.
- **S001-N2** Reference machine for every performance target in this project:
  a laptop with 4 processor cores, 8 GB of memory, integrated graphics and a
  solid-state drive, running Windows 11 on mains power.
- **S001-N3** On the reference machine, the main window is shown and
  responsive within 2 seconds of starting the app (S000-N2). The automatic
  checks measure this on their own machines as an approximation. A measurement
  on a machine that matches S001-N2 is recorded before each public release.
- **S001-N4** The automatic checks need no paid service.
- **S001-N5** The repository is public, hosted under the studio's GitHub
  organisation, and named `mediapp` until the product name is chosen.

## Exception to the constitution

Approved by the owners on 2026-12-13 (D-023). Article XI requires light and
dark themes, both languages and keyboard access on every screen. Those arrive
with spec 002. The window delivered by this spec is a placeholder: no build is
released to users before spec 002 is Implemented.

## Output and naming

Not applicable. This spec writes no user files.

## Edge cases

- A proposed change touches only documents: all checks still run.
- A spec is Draft, Approved or In progress: its requirements may have no tests
  yet and the check passes (R11 applies to Implemented specs only).
- A requirement is marked removed but a test still names it: the check fails (R12).
- Two tests name the same requirement: allowed.
- A spec is Superseded: its requirements need no tests, and tests may still
  name its IDs unless they are marked removed.
- A dependency states two licences as alternatives: it passes if at least one
  is allowed.
- The app is started while it is already running: not defined here. It is
  defined by spec 019 (the pad).
- A contributor works on macOS or Linux: the automatic checks cover those
  systems, but setup steps for them are not promised by this spec.
- The window holds a name and a number and no words to translate.

## Out of scope

- Any screen content beyond the codename and version: spec 002.
- The sidebar, themes and languages: spec 002.
- The workflow engine and queue: spec 003.
- FFmpeg and any other bundled binary: spec 005 (the inventory in R16 must be
  able to list bundled binaries, but none exists yet).
- An installer, code signing and updates: spec 023.
- The final product name and the app's permanent identifier: D-006, settled
  before spec 023.
- The website and the support page: EkiarBrand.

## Done when

- A contributor with the listed tools can clone, run one command and see the
  window with the codename and version on Windows 11.
- A proposed change shows passing checks for Windows, macOS and Linux.
- Every functional requirement of this spec has a passing test that names it,
  and the spec-and-test check passes on this spec itself.
- `AGENTS.md` lists the real setup, run, test and check commands.
- An owner has switched on the repository setting that blocks merging while
  checks fail (S001-R10).

## Open questions

None. The seven raised in the first draft were answered by the owners on
2026-12-13 and are written into the text above.

## Changelog

- 2026-12-13: drafted after the owners' answers on licence, repository
  visibility, reference machine and minimum Windows version.
- 2026-12-13: reviewed for gaps. R4 limited to Windows 11, R5 and R17 made
  precise, two edge cases and two open questions added.
- 2026-12-13: open questions closed with the owners' answers: N3 measurement,
  N5 repository, R19 contributions, the exception to article XI, how R8 to
  R10 are verified, and an owner step for R10. R18 confirmed as written.
- 2026-12-13: approved by the owners.
- 2026-12-13: amended with the owners' approval while planning (D-029): R17
  gains a second list for build and test tools; edge case for Superseded
  specs added.
- 2026-12-13: plan approved (D-030); tasks written.
- 2026-12-13: Implemented. The owners accepted the validation in `tasks.md`:
  every requirement has a passing test, and the R8 to R10 evidence comes from
  pull requests #1 to #3.
