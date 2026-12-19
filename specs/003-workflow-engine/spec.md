# Spec 003 · Workflow engine and job queue

| | |
|---|---|
| **Status** | Approved (2026-12-14, by the owners, accepting the clarify review's proposed answers; D-041) |
| **Owner** | Ekiar Studio |
| **Created** | 2026-12-14 |
| **Depends on** | S000 (R4, R8, R10, R11), S001, S002, `CONSTITUTION.md` (articles II, III, IV, VI, VII, VIII, IX, XI, XIII), D-004, D-036 |
| **Mockup** | None: this spec adds no screen except the close question |

WHAT and WHY only. How it is built goes in `plan.md`.

## Context and goal

Every action in the app, from a quick action to an imported ComfyUI
workflow, is a workflow graph run by one job queue in the core (article
IV). Nothing can be converted, edited or generated until that engine
exists, and every later spec builds on it: FFmpeg (S005), Quick Drop (S010),
the Queue screen (S021), projects (S050) and the graph editor (S064).

This spec delivers the engine without any screen of its own: the workflow
format, the queue that runs workflows as jobs, progress, cancelling, retry,
limits on how much runs at once, and the question shown when the app is
closed with work in progress. It ends phase 0's goal: a workflow of one step
runs through the queue from a test.

## Users

- **Anyone who runs an action**, from S010 on: their files are processed in
  the background, with progress and a way to cancel, while the app and the
  computer stay usable.
- **The owners and contributors**, who add each new operation as a step the
  engine runs, instead of building a new way to run work for each feature.

## User stories

- **H1** As a user, I want to drop many files and have them all processed,
  so that one damaged file does not spoil the others.
- **H2** As a user, I want to see how far each job has got and to cancel it,
  so that I am never stuck waiting for something I no longer want.
- **H3** As a user, I want my computer to stay usable while the app works,
  so that I can keep doing other things.
- **H4** As a user, I want a failed or cancelled job to leave no files
  behind, so that my folders stay clean.
- **H5** As a user, I want to be asked before closing the app throws away
  work in progress, so that I never lose it by accident.
- **H6** As a contributor, I want workflows stored in a documented text
  format, so that a recipe saved today opens in the graph editor later
  without conversion (D-004).

## What this spec proves, and what later specs prove

No operation a user can choose exists yet. This spec's tests use steps that
exist only for automated checks, which can be told to take a set time,
report progress, write a file, fail, crash or hang; one of them runs as a
separate program, as real engines will (D-036). R30 keeps them out of the
shipped app.

The close question is tested in two halves here: the core's decision with
test steps, and the dialog in the interface with the core imitated. The first
spec with a real operation (S005 or S010) adds the test in the real app.
Each later spec that adds a real operation proves that it reports progress,
can be cancelled and announces the files it creates (R28).

## Functional requirements

### The workflow

- **S003-R1** THE APP SHALL describe every piece of work as a workflow: a
  graph of steps, where each step names a capability (what it does, such as
  "convert video") and its settings, and connections carry a result of one
  step into an input of another. A workflow may mark any setting or input as
  an input of the workflow, with a name and a kind, so that a form can show
  it (S000-R11). The kinds are image, video, animation, audio, text and
  number; a file input takes either one file or several. Later specs add
  kinds as they need them. A setting that a workflow leaves out takes the
  default its capability defines, which is the same for every engine.
- **S003-R2** A step SHALL name a capability, never a particular engine. The
  app holds which engine runs each capability, with one default per
  capability, not kept between launches and with no choice shown until spec
  022; running the same workflow file with a different engine leaves the
  file unchanged (article VIII).
- **S003-R3** THE APP SHALL store a workflow as a text file in a documented
  format that records its format version and the lowest app version that
  reads it. For a file of the current version written by the app, reading it
  and storing it again SHALL give the same bytes; for one written by hand,
  the same meaning in the app's own layout.
- **S003-R4** A workflow SHALL be allowed to branch (one result used by
  several steps), to merge (one step using the results of several) and to
  have several final results.
- **S003-R5** IF a submitted workflow cannot be read as a workflow, has no
  version, has a field the app does not know, a loop, no step, a step with an
  unknown capability, a setting whose value its step does not accept, a
  connection to a step that does not exist, a connection between a result
  and an input of different kinds, a missing required input, or a capability
  with no engine available, THEN THE APP SHALL refuse the whole submission
  before any step runs: nothing is added to the queue, and one message names
  the problem and the step, field or capability concerned, however many
  files came with it.
- **S003-R6** IF a workflow file was stored by a newer version of the format
  than the app reads, THEN THE APP SHALL refuse it, with a message that names
  the lowest app version that reads it, as recorded in the file.
- **S003-R7** THE APP SHALL read workflow files of the format's first
  version, those written before a capability gained a setting included. A problem with one input file is not a workflow problem: that
  file's job fails (R21) and the others carry on.

### Jobs and the queue

- **S003-R8** WHEN a workflow is submitted with its inputs, THE APP SHALL
  add it to the queue and answer at once, without waiting for any job to
  start or finish. Each job keeps a copy of the workflow and the input
  values as submitted; later changes to a recipe do not touch it.
- **S003-R9** WHEN several files are submitted to a workflow input that
  takes one file, THE APP SHALL make one job per file, grouped as a batch,
  with every other input the same in each job; to an input that takes
  several files, one job with all of them. Only one input of a submission
  may make a batch: several files given to two inputs that each take one
  file are refused as in R5. A workflow with no file input makes one job.
- **S003-R10** THE APP SHALL limit how many steps run at once, counted by
  kind of work:
  - work on the processor: half the computer's logical processors, rounded
    down, and at least one;
  - work on the graphics card: one;
  - work over the network: four, one total for the whole app.

  Each kind has its own waiting line, so a step never waits because another
  kind is full. Within a kind, steps start in the order their jobs were
  added: a ready step of an older job goes before any step of a newer one.
  The kind is declared by the engine that runs the step, never by the
  workflow; every step has exactly one kind, and a step with none declared
  counts as processor work. The limits are fixed in this spec; specs 060 and
  062 may amend the network limit, or make it per service, when the first
  network engine exists.
- **S003-R11** WHILE a job runs, THE APP SHALL run its steps that do not
  depend on each other at the same time, within the limits of R10.
- **S003-R12** THE APP SHALL run each step with the engine set for its
  capability; an engine that runs as a separate program runs at a priority
  below normal, so that other programs stay responsive.

### Progress and results

- **S003-R13** THE APP SHALL give every job one of these states: waiting
  (until its first step starts), running, done, failed or cancelled, and
  report each change of state.
- **S003-R14** WHILE a job runs, THE APP SHALL send a progress report at
  least twice and at most ten times a second, repeating the last values when
  nothing changed. A report lists every step running at that moment, each
  with its own percentage or "working", and the number of steps finished out
  of the total. The job's percentage is the average over all its steps (a
  finished step counts 100, one not started 0); if any running step cannot
  tell its length, the job reports "working" with the count of steps
  finished. The job's percentage never goes backwards.
- **S003-R15** WHEN a job is done, THE APP SHALL report its final results
  only; files passed between steps are removed.
- **S003-R16** WHEN every job of a batch has ended, THE APP SHALL report how
  many are done, failed and cancelled.
- **S003-R17** THE APP SHALL keep the list of jobs of the current session,
  with their state, files, result or error and how long they took, until the
  app closes; nothing of the list is kept after that.

### Cancel, retry and failure

- **S003-R18** WHEN the user cancels a job, THE APP SHALL, within one second
  of the cancel, stop its steps, remove every file the job created, finished
  or not, and report it cancelled. A waiting job is cancelled at once and
  stays in the list, marked cancelled.
- **S003-R19** THE APP SHALL let the user cancel a whole batch, or every
  job, in one action, with the effect of R18 on each job.
- **S003-R20** WHEN the user retries a failed or cancelled job, THE APP SHALL
  add a new job at the end of the queue with that job's copy of the workflow
  and inputs, run with the engines set at the time of the retry. The new job
  stands alone: it is not part of the old batch, and no batch report is given
  again. The old job stays in the list unchanged and may be retried again.
- **S003-R21** IF a step fails, THEN THE APP SHALL stop the rest of that job
  within one second, remove every file the job created, finished or not, and
  mark the job failed. The job keeps the step, the file when the job has one,
  and one reason from this list: file not found, file cannot be read, not
  enough space, cannot write to the folder, the engine stopped, or other.
  The message shown is made from these in the language in effect when it is
  shown. Other jobs, including the rest of its batch, carry on.
- **S003-R22** IF an engine that runs as a separate program stops
  unexpectedly or crashes while running a step, THEN THE APP SHALL treat it
  as a failure of that step (R21) and keep running. An engine inside the app
  returns its failures as errors.
- **S003-R23** WHEN a job fails, or a file of a job cannot be removed, THE
  APP SHALL write an entry to a log file on this computer: the time, the
  capability, the step, the file paths and the engine's own error text. The
  log holds at most 2 MB, dropping its oldest entries when full, and survives
  a restart. A value that a step marks as secret is never written to it.
  Nothing of the log leaves the computer.
- **S003-R24** THE APP SHALL never modify, move or delete an input file, and
  SHALL remove only files that the job itself created, as announced by its
  engine (R28) (article II). If such a file cannot be removed, the job is
  still marked failed or cancelled, and the file is named in the log.

### Engines

- **S003-R28** Every engine SHALL give the queue: the capabilities it runs,
  the kind of work of each step (R10), its progress or "working" (R14),
  stopping when asked (R18), and each file it is about to create, before
  creating it, so that the app can remove it (R18, R21, R24). An engine can
  also be run by the app outside the queue, for reading that writes
  nothing (S010-R11); it then gets a context that refuses every file it
  would create, and stops when asked within the time of R18.
- **S003-R29** WHEN the app ends for any reason, including a crash or being
  ended from outside, no engine program it started SHALL keep running.
- **S003-R30** THE APP as shipped SHALL know none of the steps that exist
  only for automated checks: submitting one to the release build is refused
  as an unknown capability (R5).

### Closing the app with work in progress

- **S003-R25** WHEN the user closes the main window while any job is waiting
  or running, THE APP SHALL ask whether to cancel those jobs and quit, giving
  their number (singular for one job, in both languages), with two answers:
  cancel the jobs and quit, or keep working. A minimised window is restored
  and brought forward to ask. The question is in the user's language, usable
  with the keyboard alone and with a screen reader, and keep working is
  chosen if the user presses Escape. While the question is open, the number
  follows the jobs as they end; at zero, the text says the work has finished
  and the answers become quit and keep working.
- **S003-R26** WHEN the user chooses to cancel the jobs and quit, THE APP
  SHALL cancel every job as in R19 and have quit within 3 seconds, ending by
  force any engine that has not stopped; nothing resumes at the next start.
  IF the question cannot be shown within 5 seconds, THEN THE APP SHALL treat
  that close as keep working, and quit as in this requirement on a second
  close.
- **S003-R27** WHEN the user closes the main window with no job waiting or
  running, THE APP SHALL close without asking (S001-R2).
- **S003-R31** WHEN the operating system ends the session (shut down,
  restart, sign out) while jobs are waiting or running, THE APP SHALL not
  ask: it cancels every job and removes their files as far as the system
  gives it time.

## Non-functional requirements

- **S003-N1** On the reference machine (S001-N2), with 1,000 jobs waiting
  and the limits full: a cancelled job is reported cancelled within one
  second (R18); progress is sent between twice and ten times a second (R14);
  the time from the later of "job added" and "slot free" to the moment the
  app hands the step to its engine is under 50 milliseconds, not counting
  the engine's own start; submitting 1,000 files answers within 100
  milliseconds; and the interface answers a user action within 100
  milliseconds. The automatic checks measure these as an approximation; they
  are measured on a machine matching S001-N2 before each public release, as
  S001-N3 is.
- **S003-N2** Supported system: Windows 11, as in S001-N1. The automatic
  checks also build and test the engine on macOS and Linux; where a system
  gives no way to lower a program's priority, work runs at normal priority.
  Fallbacks until those systems are released (article VII): on macOS, an
  engine program that does not stop when the app's connection to it closes
  may outlive a crash of the app (R29), until spec 005 adds the FFmpeg
  engine there; on macOS and Linux, the end of a session (R31) is handled as
  an abrupt end, until specs 072 and 073.
- **S003-N3** The close question meets article XI: both languages, both
  themes and colours, keyboard access and visible focus, as spec 002's
  screens do.
- **S003-N4** The workflow format is described in a document in the
  repository, with an example, so that a person or another program can read
  and write it (article IX).

## Rule for later format versions

The first spec that changes the workflow format raises its version and adds,
with a test, the upgrade of older files in memory: an older file opens in the
newer app and runs, and the file itself is unchanged until the user saves it.
Any addition to the format raises the version, so a file with a field an
older app does not know is refused by R5 or R6.

## Output and naming

Where a step writes its result and what it is called belong to spec 004.
This spec only requires that a job that fails or is cancelled leaves none of
the files it created, that a done job leaves only its final results (R15,
R18, R21), and that no other file is touched (R24).

## Edge cases

- A batch of many files (for example 1,000): every file becomes a job and
  waits its turn; the interface stays responsive (N1).
- An input file is removed or cannot be read when its step needs it: that
  job fails with the reason and the file named (R21); the others carry on. A
  changed file is used as it is when its step reads it; the app does not
  watch files for changes.
- The disk fills up while a step writes: the step fails with "not enough
  space" (R21) and the job's files are removed.
- The user cancels a job in the moment it finishes: it ends either done, with
  its final results, or cancelled, with none of its files; never in between.
- A step stops reporting progress and never ends: the user can cancel it
  (R18). Detecting a hang without the user is not in this spec.
- The user retries a job whose input file no longer exists: the new job
  fails with a message naming the file.
- A job is cancelled while one of its steps is still waiting for a free
  slot: that step never starts.
- A file of the job is held open by another program and cannot be removed:
  the job ends failed or cancelled all the same, and the file is named in the
  log (R24).
- A workflow without any file input (for example, text to an image in later
  phases): its failure message names no file (R21).
- The app itself is ended abruptly (power cut, killed from outside): jobs
  are lost, no engine program keeps running (R29), and unfinished files may
  remain; spec 004 gives them names that show they are unfinished.
- The close question is open and jobs end: the number follows them; at zero
  the question offers quit or keep working (R25).
- The user changes the language: messages of jobs already in the list are
  shown in the new language (R21).

## Out of scope

- Any screen listing jobs, and the controls a user clicks: the Queue screen,
  spec 021. Quick Drop's results: spec 010.
- Real operations, such as converting video: spec 005 and phase 1.
- Output names, destinations and safe writing: spec 004.
- History that survives a restart, and runs inside projects: spec 050.
- Pausing the queue, reordering jobs, detecting hung steps, keeping the
  computer awake, limits the user can change.
- Choosing and keeping an engine per capability: spec 022.
- Labels, order and help text of a workflow's form: specs 018 and 061.
- Editing workflows on screen: the graph editor, spec 064. Importing ComfyUI
  workflows: spec 061.

## Done when

- Every requirement has a passing automated test, using steps that exist
  only for the checks, one of them a separate program.
- A workflow of one step runs through the queue from a test (phase 0).
- The workflow format document exists, with an example that the tests read.
- The close question is checked in both languages and the four looks, with
  the keyboard and a screen reader in the manual pass; its test in the real
  app comes with the first spec that has a real operation (S005 or S010).

## Open questions

None.

## Changelog

- 2026-12-14: drafted from the owners' answers in chat: engine only with no
  screen of its own; limits by kind of work; ask, then cancel everything on
  close; one job per file, failures independent; newer workflow files
  refused, older ones upgraded in memory; any graph without loops; cancel
  within 1 second, progress twice a second, 50 milliseconds of overhead;
  jobs kept for the session only; cancel one, a batch or all, and retry;
  short message plus a local log; the close question built here; work at
  below-normal priority.
- 2026-12-14: clarify review by a different model (17 findings). The owners
  accepted every proposed answer in advance: limits count steps, one waiting
  line per kind, the kind declared by the engine (R10); network limit four,
  fixed (R10); the input's kind decides one job per file or one for all (R1,
  R9); a bad workflow refused whole at submission, with more cases (R5);
  same bytes on storing again, unknown fields refused (R3); the lowest app
  version recorded in the file, and the upgrade of older files moved to a
  rule for later versions (R6, R7); how progress is reported and worked out
  (R14); all or nothing for a job's files, announced by the engine (R15, R18,
  R21, R24, R28); retry stands alone (R20); a reason from a list, shown in
  the current language (R21); the log's size and content (R23); the close
  question when jobs end, a minimised window, quitting within 3 seconds, the
  system ending the session, no engine program left running (R25, R26, R29,
  R31); measurable targets (N1); test-only steps kept out of the shipped app
  (R30); what an engine gives the queue (R28); only removed or unreadable
  files fail a job (edge cases). Approved by the owners in chat, who asked
  for the reviewed spec to be approved without a further round (D-041).
- 2026-12-14: from the two plan reviews, on the owners' go-ahead with the
  proposed answers: a left-out setting takes its capability's default (R1);
  which input makes a batch when a workflow has several (R9); fallbacks for
  macOS and Linux (N2) (D-042).
- 2026-12-14: R28 lets the app run an engine outside the queue for reading,
  for spec 010 (additive).
- 2026-12-18: R7 covers settings added to a capability later. Approved by the
  owners with spec 018 (D-049).
