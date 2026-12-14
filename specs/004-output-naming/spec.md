# Spec 004 · Output naming and safe writing

| | |
|---|---|
| **Status** | Approved (2026-12-14, in advance by the owners, after one review; D-044) |
| **Owner** | Ekiar Studio |
| **Created** | 2026-12-14 |
| **Depends on** | S000 (R5 to R8, "Output and naming"), S003 (R15, R18, R21, R24, R28), `CONSTITUTION.md` article II |
| **Mockup** | None: no screen |

WHAT and WHY only. How it is built goes in `plan.md`.

## Context and goal

Every action that writes a file needs the same rules: where the result goes,
what it is called, what happens when the name is taken, and how a file being
written is told apart from a finished one. This spec gives the engine one
place for those rules, so that every operation from spec 005 on follows them
and article II holds by construction.

## Users

- **Anyone who runs an action**, from spec 010 on: results appear next to
  their files with names they can predict, and nothing of theirs is ever
  overwritten.
- **Contributors** writing an operation: they ask for an output path and get
  one that is safe to write.

## User stories

- **H1** As a user, I want each result next to its source with a name that
  says what was done, so that I find it without searching.
- **H2** As a user, I want an existing file never to be replaced, so that I
  never lose work.
- **H3** As a user, I want a file still being written to look unfinished, so
  that I never open half a video by mistake.

## Functional requirements

- **S004-R1** WHEN an operation asks for the output of a job whose source is
  a file, THE APP SHALL place it in the folder of that source file, unless
  the job was given a destination folder (R6) (S000-R5).
- **S004-R2** THE APP SHALL build the output name from the source's name
  without its extension, then each step's suffix in step order joined by
  `_`, then the output's extension, as in S000's naming table: for example
  `clip_speed_2x_muted.mp4`. A step with no suffix adds nothing; an action
  whose name the user typed uses that name, cleaned by R11, without suffixes.
  The job's source is the first file of the input that made the batch, else
  of the first file input. Only a step that gives a final result of the
  workflow writes a named output; a step whose file only feeds another step
  writes an unfinished scratch file that never gets a final name.
- **S004-R3** IF a file or folder with the output name already exists in the
  destination, compared as the file system compares names, THEN THE APP
  SHALL use the first free name of the form `name (2).ext`, `name (3).ext`,
  and so on, and leave the existing file unchanged (S000-R6, article II).
- **S004-R4** WHILE an output is being written, THE APP SHALL write it under
  an unfinished name in the destination folder, `name.ext.part`, reserved
  through the engine (S003-R28), so that a person can tell it is not done.
- **S004-R5** WHEN a step's output is complete, THE APP SHALL give it its
  final name with a rename that never replaces a file: if the final name was taken while the job
  ran, the next free name of R3 is used. The unfinished file disappears in
  the same step.
- **S004-R6** THE APP SHALL let a submission name one destination folder for
  all the jobs of a batch, used instead of each source's folder. Asking the
  user for it when a source folder cannot be written (S000-R7) is the
  interface's part, from spec 010.
- **S004-R7** IF the destination folder cannot be written, does not exist,
  or the job has neither a source file nor a destination, THEN THE APP SHALL
  fail the job when its first output is requested, before any file of it is
  created, with the reason "cannot write to the folder" naming that folder
  (S003-R21), so that an interface can ask for a destination (R6). A retry
  may be given a destination.
- **S004-R8** IF an output name would be longer than the file system allows
  (255 UTF-16 units on Windows, 255 bytes elsewhere, and on Windows a full
  path of 259 characters unless long paths are on), THEN THE APP SHALL
  shorten the part taken from the source's name, on a character boundary,
  keeping the suffixes, the number and the extension whole; if that cannot
  fit, the job fails with "cannot write to the folder". The number search
  stops at 10,000 the same way.
- **S004-R9** THE APP SHALL never give an output the same path as any input
  of its job, even when the name rule gives the same name (for example PNG to
  PNG); R3 applies instead.
- **S004-R10** WHILE several jobs write into one folder at the same time, no
  two outputs SHALL be given the same name.
- **S004-R11** THE APP SHALL turn a typed name into one file name inside the
  destination: separators, the characters `< > : " / \ | ? *` and control
  characters become `_`, trailing dots and spaces are removed, a reserved
  Windows name (CON, NUL, COM1 and so on) gets a `_` in front, and an empty
  name becomes `output`.

## Non-functional requirements

- **S004-N1** Choosing a name, including a search past 1,000 taken names,
  takes under 100 milliseconds on the reference machine (S001-N2).
- **S004-N2** Windows, macOS and Linux follow the same rules; names are
  compared as each file system compares them (case-insensitive on Windows and
  by default on macOS, case-sensitive on Linux).

## Edge cases

- A source without an extension: the output gets the output's extension.
- A source name with dots (`my.holiday.mov`): only the last extension is
  removed (`my.holiday.mp4`).
- A source whose name is already `clip (2).mp4`: the number is part of the
  name; a clash gives `clip (2) (2).mp4`.
- The app ends abruptly while writing: the `.part` file stays and shows it is
  unfinished (S003 edge case).
- A `.part` file of the same name left by an earlier crash exists: the
  reservation fails, and the next free name of R3 is used.

## Out of scope

- Asking for a destination on screen, and remembering it: spec 010.
- Actions that replace a file (article II's exception): none yet.
- Projects and their own folders: spec 050.
- Each action's own suffix: its feature spec (S011 to S017).

## Done when

- Every requirement has a passing automated test.
- The engine's operations get their output paths only through this spec's
  rules.

## Open questions

None.

## Changelog

- 2026-12-14: review by Claude Sonnet 5.5 (12 findings across S004 and
  S005); its proposed answers applied: source and scratch files (R2), a
  rename that never replaces (R5), when and how an unwritable folder fails
  (R7), length limits (R8), typed names cleaned (R11), N1 at 100 ms.
- 2026-12-14: drafted. The owners chose `name (2).ext` for clashes and
  approved this spec in advance, after one review (D-044).
