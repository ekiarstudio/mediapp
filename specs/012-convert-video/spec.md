# Spec 012 · Convert video

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

Converting a video already works with FFmpeg's own defaults (S005-R5), which can give a file some players refuse. This spec sets the quality and makes the result play everywhere.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a quick converter, I want the converted video to play on any phone, browser or player, so that I can send it without checking.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S012-R1** WHEN a video is converted to MP4 or MOV, THE APP SHALL write H.264 with 8-bit 4:2:0 colour and AAC sound, with the index at the start of the file, so that it plays in browsers and phones and starts before it is fully loaded.
- **S012-R2** WHEN a video is converted to WebM, THE APP SHALL write VP9 with 8-bit 4:2:0 colour and Opus sound, at constant quality.
- **S012-R3** WHEN a video is converted to MKV, THE APP SHALL write H.264 with 8-bit 4:2:0 colour and keep its sound.
- **S012-R4** WHEN a video is converted, THE APP SHALL keep its duration and its size, made even where the codec needs it (S005-R5).
- **S012-R5** WHEN a video filmed on its side carries a rotation mark, THE APP SHALL write the result upright.
- **S012-R6** WHEN a sound track has a speaker layout the target sound format cannot hold, THE APP SHALL write it in the nearest one it can, and neither fail nor leave the track out.

## Non-functional requirements

- **S012-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S012-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

`name.<new ext>` (S000, S005-R5). The rest follows spec 004.

## Edge cases

- A video without sound, or with several sound tracks: every sound track is kept.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- Choosing the quality: the tools of spec 018 (S018-R37). Choosing the codec
  or the size of a video: no spec yet.
- Hardware encoding.
- Converting HDR colours to standard ones: the result may look pale.
- Copying streams without encoding them again.
- Subtitles (S005-R5).

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
- 2026-12-18: the quality can be chosen in a tool; codec and size stay out. Approved by the
  owners with spec 018 (D-049).
