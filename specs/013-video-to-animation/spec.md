# Spec 013 · Video to GIF or animated WebP

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

A GIF made with FFmpeg's defaults is huge and has poor colours. This spec makes "Convert to GIF" and "Convert to WebP" of a video give something that can be posted as it is.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a quick converter, I want a GIF of a clip that looks good and is not huge, so that I can paste it in a chat.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S013-R1** WHEN a video is converted to GIF, THE APP SHALL write at most 15 frames a second and at most 640 pixels on its long side, never enlarging it.
- **S013-R2** WHEN a video is converted to WebP, THE APP SHALL write at most 20 frames a second and at most 800 pixels on its long side, never enlarging it.
- **S013-R3** WHEN a video or an animation is converted to GIF, THE APP SHALL choose the colours from the picture itself, not from a fixed palette.
- **S013-R4** THE APP SHALL write animations that repeat without end.
- **S013-R5** WHEN an animation is converted to GIF or WebP, THE APP SHALL keep its size, its number of frames and its transparency.

## Non-functional requirements

- **S013-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S013-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

`name.gif` or `name.webp` (S000). The rest follows spec 004.

## Edge cases

- A long video: the memory used does not grow with its length.
- A video smaller or slower than the limits: kept as it is.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- Choosing a part of the video, its size or its frame rate: spec 018.
- A limit on the file size.

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
