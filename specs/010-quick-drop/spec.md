# Spec 010 · Quick Drop: drop, pick an action, get results

| | |
|---|---|
| **Status** | Approved (2026-12-14, by the owners; D-046) |
| **Owner** | Ekiar Studio owners |
| **Created** | 2026-12-14 |
| **Depends on** | S000, S001, S002, S003, S004, S005 |
| **Mockup** | `docs/plan/combined.html`, part 2, the Quick Drop screen (reference only) |

WHAT and WHY only. No technology, no file or function names; those go in `plan.md`.

## Context and goal

Converting a file today means opening a converter, finding the setting and
choosing where to save. Quick Drop is the first screen of the app: the user
drops files, sees only the actions that fit them, clicks one, and the
results appear next to the originals with no other question (S000-R1 to
R7). With this spec the only action is converting to another format; specs
011 to 017 add their own actions to the same screen.

## Users

Anyone who needs a file in another format, often in a hurry, often with
several files at once, often from a folder that is open in the file
explorer.

## User stories

- **H1** As a quick converter, I want to drop files and pick an action, so
  that the results appear next to my files without any other question.
- **H2** As a quick converter, I want to see the progress of what I started
  and cancel it, so that I am never stuck waiting.
- **H3** As a quick converter, I want to open a result or show it in its
  folder, so that I can use it right away.
- **H4** As a keyboard or screen reader user, I want to choose files without
  dragging and hear what happened, so that Quick Drop works for me too.

## Functional requirements

### The screen

- **S010-R1** THE APP SHALL have a Quick Drop screen, shown by a "Quick
  Drop" entry in the sidebar's Make group, and SHALL open on it at start.
  This amends S002-R2 (the sidebar has Quick Drop and Settings) and removes
  S002-R16.
- **S010-R2** THE APP SHALL show the whole Quick Drop screen as a place to
  drop files, with a short text that says so and a "Choose files" button
  that opens the system's file picker for several files. A drop on a pinned
  recipe's tile goes to that recipe instead (S018-R33).
- **S010-R3** WHEN the user drags files over any screen of the main window
  and no question of the app is open, THE APP SHALL show Quick Drop, mark
  its entry as the current one, mark the screen as ready to take the files,
  and leave the keyboard focus where it was. A tool's screen keeps the files
  dropped on it instead (S018-R6). This amends S002-R3 for this
  case. Screens added later with a drop place of their own amend this
  requirement.
- **S010-R4** WHEN a drag that R3 brought to Quick Drop leaves the window
  without a drop, THE APP SHALL show again the screen that was shown before.
- **S010-R5** WHILE a question of the app is open (the destination question
  of R22, the close question of S003-R25), THE APP SHALL refuse drops and
  leave the screen as it is.

### Taking files

- **S010-R6** WHEN the user drops or chooses items, THE APP SHALL add to the
  files waiting for an action: each file as it is, and for each folder the
  files directly inside it, not those in its subfolders. Files dropped on a
  recipe's tile, or in a tool, do not join the waiting files (S018-R6, R33).
- **S010-R7** WHEN files are added, THE APP SHALL take each file only once,
  comparing paths as the file system does (S004-R3), and SHALL use paths as
  given, without following links.
- **S010-R8** THE APP SHALL leave out, inside a dropped folder, files the
  system marks as hidden or as system files (on macOS and Linux, names
  starting with a dot).
- **S010-R9** IF a dropped folder cannot be listed, THEN THE APP SHALL count
  it as one file that is not usable, with the reason "file cannot be read".
- **S010-R10** WHEN files are added, THE APP SHALL read each one and find its
  kind from its content: an image when its only picture has one frame and
  it has no sound, an animation when it is a GIF or WebP with more than one
  frame, a video for any other picture stream (a one-frame picture with
  sound, such as a cover, is a video), audio when it has sound and no
  picture, and otherwise not usable. Animated WebP is read by moving
  the pinned FFmpeg to a release that decodes it (D-047). This needs S005-R4 to report whether a picture
  stream has more than one frame; spec 005 is amended to say so.
- **S010-R11** Reading files SHALL NOT be a job of the queue and SHALL NOT
  count for the close question (S003-R25).
- **S010-R12** WHILE files are being read, THE APP SHALL show how many are
  read out of how many, and let the user stop the reading. Stopping takes
  the files not yet read out of the waiting files; cards are shown for the
  files already read.
- **S010-R13** IF a file cannot be read within 10 seconds, THEN THE APP
  SHALL count it as not usable, with the reason "file cannot be read".
- **S010-R14** IF the reading capability is not available (S005-R3), THEN
  THE APP SHALL say so with the reason, in place of the cards, and SHALL NOT
  call the files not usable.
- **S010-R15** THE APP SHALL let the user clear the waiting files at any
  time, including while they are read. Clearing never touches the files.

### Picking an action

- **S010-R16** WHEN every waiting file is read, THE APP SHALL show one card
  for each action that applies to at least one usable waiting file
  (S000-R1); a card that does not apply to every usable file SHALL say how
  many of them it applies to. With this spec the actions are "Convert to
  <format>", one per format of S005-R5; specs 014 to 017 add theirs after
  them. Pinned recipes are shown as tiles, apart from the cards (S018-R32).
- **S010-R17** A "Convert to <format>" card SHALL NOT apply to a file that
  is already in that format.
- **S010-R18** THE APP SHALL list the waiting files no card applies to, each
  with its reason: not usable, cannot be read, or no action for its kind.
- **S010-R19** WHEN the user picks a card, THE APP SHALL start the action on
  every waiting file it applies to, as one batch, with the action's default
  settings and without asking anything else (S000-R2), and SHALL then empty
  the waiting files. A tile takes out only the files it runs on (S018-R34).
- **S010-R20** IF the engine an action needs is not available (S005-R3),
  THEN THE APP SHALL show its card as unavailable, with the reason, and not
  start it.
- **S010-R21** IF the queue refuses a submission when a card is picked
  (S003-R5), THEN THE APP SHALL show the reason and keep the waiting files
  and the cards.

### The destination question

- **S010-R22** IF a job fails with "cannot write to the folder" (S004-R7)
  and its batch has no destination yet, THEN THE APP SHALL ask the user once
  for a destination folder for that batch.
- **S010-R23** WHEN the user gives a destination, THE APP SHALL retry
  (S003-R20) with it every job of that batch that failed for that reason,
  and SHALL retry with it, without asking, every job of that batch that
  fails later for that reason. Jobs whose folder can be written stay next to
  their source (S000-R7, S004-R6).
- **S010-R24** IF the user declines the question, or a retry with the
  destination fails again for that reason, THEN THE APP SHALL leave those
  jobs failed and not ask again for that batch.
- **S010-R25** WHILE one destination question is open, THE APP SHALL keep
  the questions of other batches waiting and ask them one at a time.

### Progress and results

- **S010-R26** WHILE a batch runs, THE APP SHALL show each of its jobs with
  its source name (and its folder when two sources of the list share a
  name), its state (S003-R13) and its progress.
- **S010-R27** WHILE a batch runs, THE APP SHALL show how many of its jobs
  have ended out of how many.
- **S010-R28** THE APP SHALL let the user cancel one job, a whole batch, or
  everything (S003-R18, R19).
- **S010-R29** WHEN a job is done, THE APP SHALL show its result's name with
  an "Open" action that opens it in the system's default app and a "Show in
  folder" action that opens its folder with the file selected (S000-R3).
- **S010-R30** IF a result no longer exists when the user opens it or shows
  it, THEN THE APP SHALL say "file not found".
- **S010-R31** WHEN a job fails or is cancelled, THE APP SHALL show its
  reason in the user's language (S003-R21) and a "Retry" action
  (S003-R20).
- **S010-R32** WHEN every job of a batch has ended, THE APP SHALL say how
  many were done, failed and cancelled (S003-R16), counting a retried job
  in place of the job it retried.
- **S010-R33** THE APP SHALL keep the batches of the current session on
  Quick Drop until the user clears them or the app ends. Nothing of this
  list is kept after the app ends.
- **S010-R34** THE APP SHALL let the user clear every batch that has ended.
  Clearing never touches a file.
- **S010-R35** THE APP SHALL let the user drop more files and start more
  batches while others run; each batch gets its own place in the list.
- **S010-R36** WHEN reading ends, a batch ends, or a job fails, THE APP
  SHALL announce it to screen readers without moving the keyboard focus.
- **S010-R37** WHEN the user picks a card, THE APP SHALL move the keyboard
  focus to the new batch in the list, and likewise when the user picks a
  tile (S018-R34).

## Non-functional requirements

- **S010-N1** On the reference machine (S001-N2), the cards for a drop of up
  to 20 files on the local disk appear within 1 second of the drop.
- **S010-N2** For a drop of any size, the interface stays responsive
  (S000-N3) while files are read (R12).
- **S010-N3** Quick Drop is ready for a drop within 2 seconds of launch
  (S000-N2).
- **S010-N4** Every part of the screen can be used with the keyboard alone
  (S000-N4), and every card, file, job and action has a name a screen
  reader reads.
- **S010-N5** Every text is in Spanish and English; the screen follows the
  light and dark themes and colours of S002, fits at 200% text size
  (S002-R30), follows reduced motion and high contrast (S002-R32, R33), and
  passes the four-look checks of S002.
- **S010-N6** Platforms: everything works on Windows 11. On macOS and Linux
  nothing may be blocked; where the system's file manager cannot select a
  file, "Show in folder" opens its folder without selecting it.

## Output and naming

Each action writes by spec 004's rules: next to its source, or to the
destination given for its batch (R22 to R24); `name.<new ext>` for
"Convert to" (S000 naming table, S005-R5); `name (2).ext` on a clash, also
when the same file is in two batches (S004-R10); never over an existing
file, never in place of a source.

## Edge cases

- One file, thousands of files, or a folder with thousands of files: R6,
  R12, N1, N2.
- A folder with only subfolders: nothing is added; the screen says no file
  was found.
- An image and a video together: every card that fits either, each saying
  how many files it applies to (R16).
- A file and its folder in one drop, or the same file dropped twice: taken
  once (R7).
- A shortcut or link: used as given; a shortcut file is not usable (R7,
  R10).
- A file on a network drive or a mapped drive: taken like any other file;
  S005-R11 refuses network protocols, not files reached through a path.
- A path longer than the system allows: "file cannot be read".
- A slow or hung file (a cloud file not on the disk): R13.
- The source removed or changed after the drop: the job fails with "file
  not found" or "file cannot be read" (S005-R8).
- A read-only folder: R22 to R25.
- The engine missing or the wrong version: R14, R20.
- Closing the app while batches run: the close question of S003-R25; files
  being read do not count (R11).

## Out of scope

- Workflow tiles on Quick Drop: phase 5. Recipe tiles are spec 018.
- The pad: spec 019.
- Every action other than "Convert to" and its settings: specs 011 to 017.
- Keeping the history of runs after the app ends: projects (phase 2).
- Pasting files from the clipboard, and dropping links or text.
- Dropping on the app's icon or on the taskbar.

## Done when

- The app opens on Quick Drop; dropping an MP4 shows "Convert to" cards for
  the seven other formats, dropping a PNG shows JPG and WebP, and clicking
  one writes the results next to the sources.
- Progress, cancel, open, show in folder, retry and the destination
  question work from the screen, with the keyboard alone too.
- The real-app test of the close question with a real conversion running,
  which spec 003 leaves to the first spec with a real operation, passes.
- Every requirement above has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-14: drafted from S000 and the owners' answers in chat (drop on
  the whole screen, action cards, "Convert to" as the first action, folders
  to their first level, results kept until the app ends).
- 2026-12-14: revised after one review: cards for any file they fit, with a
  count; drops add to the waiting files; no card for a file's own format;
  a destination only for jobs that could not write; reading is not a job.
  Amends S002-R2 and R3, removes S002-R16, and amends S005-R4.
- 2026-12-14: approved by the owners in chat (D-046).
- 2026-12-14: amended from the plan, by the owners in chat: a one-frame
  picture with sound is a video (R10); stopping the reading drops the
  files not yet read (R12); platforms and the "Show in folder" fallback
  (N6). Animated WebP is open until a decoder is researched.
- 2026-12-14: animated WebP settled: the pinned FFmpeg moves to a release
  that decodes it (D-047, research note 2026-12-14-animated-webp).
- 2026-12-15: R16 names the specs that add actions (D-048).
- 2026-12-18: R2, R3, R6, R16, R19 and R37 name the tools and the recipe tiles. Approved by the
  owners with spec 018 (D-049).
