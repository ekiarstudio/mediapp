# Specs 011 to 017 · Shared plan

| | |
|---|---|
| **Spec** | `spec.md` of 011, 012, 013, 014, 015, 016 and 017 |
| **Status** | Approved |
| **Approved by** | The owners, in advance (D-048) |

## Constitution check

| Article | How this plan respects it |
|---|---|
| II. Originals are never touched | Every result goes through `StepContext::output` and `finish` (S004); no new way to write a file |
| III. Local | Every input is read with the local-only options of S005-R11 |
| IV. One engine | New capabilities of the FFmpeg engine, run as one-step workflows by the queue |
| VI. The interface never waits | Nothing runs outside the queue |
| VII. Cross-platform | FFmpeg options only, no system call |

**Exceptions:** none.

## Modules

| Part | Where | Requirements |
|---|---|---|
| Better defaults of `media.convert` | `crates/ffmpeg/src/convert.rs` | S011 all, S012 all, S013 all |
| New capabilities `media.speed` (number `speed`), `media.mute`, `media.crop` (text `ratio`) | `crates/ffmpeg/src/edit.rs` | S014-R2 to R6, S015-R2 to R5, S016-R2 to R6 |
| New capability `media.join` (input `files`, settings `format` and `name`) | `crates/ffmpeg/src/join.rs` | S017-R5 to R9 |
| Actions in place of formats: `mp4` ... `jpg`, `speed-2x`, `speed-0.5x`, `mute`, `crop-1x1`, `crop-9x16`, `crop-16x9`, `join-gif`, `join-webp`, `join-mp4` | `src-tauri/src/quick_drop/actions.rs`, `cards.rs`, `batches.rs` | S014-R1, S015-R1, S016-R1, S017-R1, R4 |
| Card names, and the name question under the cards | `src/` | S017-R2, R3; N2 of all |

## Decisions

| Decision | Chosen | Rejected, and why |
|---|---|---|
| GIF palette | One palette per frame | One palette for the whole clip: FFmpeg keeps every frame in memory until the end, so a long video fills it |
| Own format kept by speed, mute and crop | By extension and container, as S010-R17; else MP4 | Always MP4: changes the user's format for nothing |
| Joining images of any size and format | Each image is decoded to the same raw size into a scratch file, then one run encodes them | One run with every image as an input: the command line of Windows ends at 32,767 characters. The concat reader: breaks when formats differ |
| The name question | A field under the cards, in the page | A modal dialog: it would have to refuse drops (S010-R5) |
| The name as a setting of the step | `name`, empty by default, passed to `OutputRequest::named` | A new field of the submission: changes the workflow format |

## Test strategy

Real FFmpeg through the queue with generated media (S005-N3) for what a result
holds; tables for cards and arguments; jsdom for the interface.

## Values

H.264 at crf 20, VP9 at crf 31, AAC at 192 kbit/s, Vorbis at quality 5, JPG at
q 2, WebP at 90 for stills and 75 for moving pictures.

## Review

One review by Claude Sonnet 5.5 (2026-12-15), ten findings. Applied: no edit
cards for sound with a cover, surround sound to WebM, what is joined when files
change, space checked first, order and extension of joins, sizes as shown.
Recorded as limits: colour profiles in WebP, identical images in WebP. Not
applied: numeric memory and time targets; the GIF path keeps one frame at a
time by design, and no such target was approved.

## Risks

- VP9 is slow: `-cpu-used 4 -row-mt 1` is used; the quality stays constant.
- Raw frames of S017 need disk: width x height x 4 bytes per
  image (14 MB for a square MP4), beside the result under S004's scratch name,
  removed at the end; the space is checked before;
  a full disk is reported as such (S005-R8).
