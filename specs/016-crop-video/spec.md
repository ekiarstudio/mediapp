# Spec 016 · Crop video

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010, S012 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

Turning a wide video into a square or vertical one for social networks, or the other way round.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a quick converter, I want to crop a video to a square, vertical or wide shape with one click, so that I can post it.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S016-R1** WHEN at least one waiting file is a video with a moving picture (not sound with a cover), THE APP SHALL offer the cards "Crop to 1:1", "Crop to 9:16" and "Crop to 16:9".
- **S016-R2** WHEN a video is cropped, THE APP SHALL keep the largest centred area with that shape, without enlarging or stretching it, with width and height made even, at most one pixel smaller each.
- **S016-R3** WHEN a video is cropped, THE APP SHALL keep its sound and its duration.
- **S016-R4** THE APP SHALL crop the picture as it is shown, after any rotation mark.
- **S016-R5** THE APP SHALL write the result in the source's format when it is MP4, MOV, MKV or WebM, and otherwise in MP4, with the quality of S012.
- **S016-R6** THE APP SHALL name the result `name_crop.<ext>`.

## Non-functional requirements

- **S016-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S016-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

`name_crop.<ext>` (S000). Two crops of one file give `name_crop.mp4` and `name_crop (2).mp4` (S004-R3). The rest follows spec 004.

## Edge cases

- A video that already has the shape: written with the same size, made even.
- A video so narrow that nothing is left: the job fails.
- A video with non-square pixels: cropped as it is shown.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- The free crop, drawn by hand on the picture: it needs a preview and moves to spec 018 (the owners, 2026-12-15).
- Adding borders instead of cutting.
- Animations and images (spec 032).

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
- 2026-12-18: non-square pixels are cropped as shown. Approved by the
  owners with spec 018 (D-049).
