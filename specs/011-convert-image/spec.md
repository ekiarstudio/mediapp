# Spec 011 · Convert image

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

Converting a picture already works with FFmpeg's own defaults (S005-R5). This spec sets the quality people expect, so that a converted picture looks like the original with no setting touched.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a quick converter, I want a converted picture to look like the original, so that I never have to redo it elsewhere.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S011-R1** WHEN an image is converted to JPG, THE APP SHALL write it at high quality (at least 90 on the usual 0 to 100 scale).
- **S011-R2** WHEN an image or an animation with transparency is converted to a format without it (JPG, MP4, WebM, MOV, MKV), THE APP SHALL show its transparent parts as white.
- **S011-R3** WHEN an image is converted to WebP, THE APP SHALL write it at high quality (90) and keep its transparency.
- **S011-R4** WHEN a photo carries an orientation mark, THE APP SHALL write the result upright, so that it is shown the same way as the source.
- **S011-R5** WHEN an image is converted, THE APP SHALL keep its width and height, as shown when R4 turns it.

## Non-functional requirements

- **S011-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S011-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

`name.<new ext>` (S000, S005-R5). The rest follows spec 004.

## Edge cases

- A 16-bit PNG, a CMYK JPG: converted to what the target holds.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- Reading or writing HEIC, AVIF, TIFF or PSD as a promise; what FFmpeg reads is read.
- Choosing the quality: the tools of spec 018 (S018-R37).
- Resizing and removing metadata: spec 032.
- SVG: phase 2.
- Colour profiles: WebP loses them, so a wide-colour photo can look different there (spec 032).

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
- 2026-12-18: the quality can be chosen in a tool. Approved by the
  owners with spec 018 (D-049).
