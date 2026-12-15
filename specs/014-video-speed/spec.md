# Spec 014 · Change video speed

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010, S012 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

Making a clip twice as fast or half as fast is a common need that usually takes a video editor.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a quick converter, I want to speed up or slow down a video with one click, so that I do not open an editor.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S014-R1** WHEN at least one waiting file is a video with a moving picture (not sound with a cover), THE APP SHALL offer the cards "Speed 2x" and "Speed 0.5x".
- **S014-R2** WHEN the speed is changed, THE APP SHALL change picture and sound together, so that the duration is the original divided by the speed.
- **S014-R3** WHEN the speed is changed, THE APP SHALL keep the pitch of the sound.
- **S014-R4** THE APP SHALL write the result in the source's format when it is MP4, MOV, MKV or WebM, and otherwise in MP4, with the quality of S012.
- **S014-R5** THE APP SHALL name the result `name_speed_<n>x.<ext>`, for example `clip_speed_2x.mp4` and `clip_speed_0.5x.mp4`.
- **S014-R6** WHEN a video is made faster, THE APP SHALL NOT raise its frame rate.

## Non-functional requirements

- **S014-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S014-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

`name_speed_<n>x.<ext>` (S000). The rest follows spec 004.

## Edge cases

- A video without sound: only the picture changes.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- Any other speed: spec 018 offers the choice.
- Inventing frames for smooth slow motion.
- Animations and sound files.

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
