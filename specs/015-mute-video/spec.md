# Spec 015 · Mute video

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

Removing the sound of a clip before sharing it, without losing any picture quality.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a quick converter, I want a copy of a video without sound, so that I can share it.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S015-R1** WHEN at least one waiting file is a video with a moving picture and sound, THE APP SHALL offer the card "Mute", which fits only those files.
- **S015-R2** WHEN a video is muted, THE APP SHALL write a copy with no sound track.
- **S015-R3** WHILE the source is MP4, MOV, MKV or WebM, THE APP SHALL keep its format and copy its picture without encoding it again.
- **S015-R4** IF the source has another format, THEN THE APP SHALL write MP4 with the quality of S012.
- **S015-R5** THE APP SHALL name the result `name_muted.<ext>`.

## Non-functional requirements

- **S015-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S015-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

`name_muted.<ext>` (S000). The rest follows spec 004.

## Edge cases

- A video that already has no sound: no card for it.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- Replacing or lowering the sound.
- Muting only a part.

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
