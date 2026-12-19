# Spec 005 · FFmpeg engine

| | |
|---|---|
| **Status** | Approved (2026-12-14, in advance by the owners, after one review; D-044) |
| **Owner** | Ekiar Studio |
| **Created** | 2026-12-14 |
| **Depends on** | S001 (R16, R17), S003, S004, D-028, D-036, `CONSTITUTION.md` articles III, VII, VIII |
| **Mockup** | None: no screen |

WHAT and WHY only. How it is built goes in `plan.md`.

## Context and goal

Phase 1's actions all convert or change images, video and animations. They
run on FFmpeg, bundled as a separate program (D-036). This spec ships that
program with the app and makes it an engine of the queue: it can read what a
media file holds, convert a file, report progress, be cancelled and fail
cleanly. Each phase 1 action then adds only its own settings.

## Users

- **Anyone who runs an action** from spec 010 on: conversions work with no
  setup and no other program installed.
- **Contributors**: a phase 1 operation is a capability description and a
  list of FFmpeg options, nothing more.

## User stories

- **H1** As a user, I want conversions to work right after installing, so
  that I do not have to find and install FFmpeg myself.
- **H2** As a user, I want to see how far a conversion has got and to cancel
  it, so that a long video never traps me.
- **H3** As a user, I want a damaged file to fail on its own with a clear
  reason, so that the rest of my files are converted.

## Functional requirements

### The program

- **S005-R1** THE APP SHALL ship a GPL build of FFmpeg (the programs ffmpeg
  and ffprobe) that includes x264 and x265 and is not built as "nonfree", of
  one pinned version, beside its own executable, and SHALL use that copy
  only, never another FFmpeg found on the computer (Windows). A release build
  ignores any setting that points elsewhere.
- **S005-R11** EVERY run of FFmpeg or ffprobe SHALL read only local files:
  network protocols are refused, inputs are given as absolute `file:`
  paths, and file names are never read as patterns, so a playlist or a
  reference inside a file can never make the app use the network (article
  III).
- **S005-R2** THE project SHALL record the build in
  `third_party/binaries.toml` with its version, licence, build flags, the
  address of its exact source and the SHA-256 of every shipped file, and the
  setup SHALL fetch the build, check every hash and refuse a file whose hash
  differs (S001-R16, D-036).
- **S005-R3** IF the bundled FFmpeg is missing, cannot run, or is not the
  pinned version, THEN THE APP SHALL report its capabilities as unavailable,
  so that a submission is refused with that reason (S003-R5). The check runs
  in the background at start and never makes a submission wait. The reason
  is given as a code (checking, missing, cannot run, other version,
  changed, other), so that it is shown in the user's language.

### What it does

- **S005-R4** THE APP SHALL offer a capability that reads a media file and
  gives its duration, its container, and for each stream its kind (video,
  audio, other), codec, and for video its width, height, frame rate and
  whether it has more than one frame.
- **S005-R5** THE APP SHALL offer a capability that converts one file to a
  chosen container (at first MP4, WebM, MOV, MKV, GIF, WebP, PNG and JPG)
  with FFmpeg's default settings for it, writing the result by spec 004's
  rules (`name.<new ext>`). Allowed: video or animation to any of the
  eight (a still format takes the first frame); an image to PNG, JPG or
  WebP; audio-only input to MP4, WebM, MOV or MKV. Any other pair is refused
  before any file is created, with the reason "other" and the text
  "unsupported conversion". Streams other than video and audio are left out;
  sizes are made even where the codec needs it. Each phase 1 spec adds its
  own settings; spec 018 adds trim, the free crop, speeds from 0.1 to 10,
  the quality, and the size and rate of animations.
- **S005-R6** WHILE FFmpeg runs, THE APP SHALL report progress as the share
  of the input's duration already written, or "working" when the duration is
  unknown (S003-R14).
- **S005-R7** WHEN a job running FFmpeg is cancelled, THE APP SHALL stop
  FFmpeg within the second of S003-R18 and remove its unfinished output.
- **S005-R8** IF the input does not exist, THEN THE APP SHALL fail the job
  with "file not found"; if it cannot be opened or is not media FFmpeg can
  read, "file cannot be read"; if the disk fills, "not enough space"; if the
  folder cannot be written, "cannot write to the folder" (S004-R7);
  otherwise "other". FFmpeg's own last messages go to the log (S003-R23).
- **S005-R9** THE APP SHALL run FFmpeg below normal priority, with no window
  of its own, ending with the app (S003-R12, R29).

### Licence

- **S005-R10** THE licence inventory SHALL list the bundled FFmpeg with its
  licence, the address of its exact source and of the build scripts that pin
  the source of every library it includes, and the licence check SHALL
  pass with it (S001-R17, D-028).

## Non-functional requirements

- **S005-N1** Reading a local media file (R4) answers in under one second on
  the reference machine (S001-N2), not counting the first start of FFmpeg
  after the computer starts.
- **S005-N2** Supported system: Windows 11, as in S001-N1. Fallback until
  specs 072 and 073 (article VII): on macOS and Linux the app and the checks
  use the FFmpeg found on the computer; the checks skip FFmpeg tests where
  none is found, naming why.
- **S005-N3** Test media are made by FFmpeg itself during the checks; no
  media file is added to the repository.

## Edge cases

- A file that is not media (a text file renamed `.mp4`): fails with "file
  cannot be read".
- A video without audio, an audio file without video: read and converted.
- A GIF or a single image as input: its duration may be unknown; progress
  shows "working".
- A path with spaces, accents or non-Latin letters: read and written
  correctly.
- FFmpeg hangs on a damaged file: the user cancels (S003-R18).

## Out of scope

- Each action's settings, quality and codecs: specs 011 to 017.
- A linked FFmpeg for frames (D-036).
- The studio's own mirror of the build: before the first public release.
- Hardware encoding (NVENC and others).
- Releases for macOS and Linux: specs 072 and 073.

## Done when

- Every requirement has a passing automated test on Windows.
- A one-step workflow converts a generated video through the queue, with
  progress and cancel.
- `npm run licenses` passes with FFmpeg in the inventory.

## Open questions

None.

## Changelog

- 2026-12-14: R3 gives its reason as a code, for spec 010 (additive).
- 2026-12-14: R4 reports whether a picture stream has more than one frame,
  for spec 010 (D-046).
- 2026-12-14: review by Claude Sonnet 5.5; its proposed answers applied:
  ffprobe named and nonfree excluded (R1), availability checked in the
  background against the pinned version (R3), which conversions are allowed
  (R5), error reasons (R8), library sources (R10), local files only (R11).
- 2026-12-14: drafted. The owners chose a GPL build with x264 and x265, a
  pinned third-party build checked by hash, and approved this spec in
  advance, after one review (D-044).
- 2026-12-18: R5 names the settings of spec 018. Approved by the
  owners with spec 018 (D-049).
