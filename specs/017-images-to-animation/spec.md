# Spec 017 · Images to animation or video

| | |
|---|---|
| **Status** | Approved |
| **Owner** | The owners of Ekiar Studio |
| **Created** | 2026-12-15 |
| **Depends on** | S000, S004, S005, S010, S012, S013 |
| **Mockup** | `docs/plan/combined.html`, part 2 (reference only) |

## Context and goal

Turning several pictures into one GIF, animated WebP or MP4, in one go.

## Users

Anyone on Quick Drop (S010) who wants the result with one click.

## User stories

- **H1** As a maker, I want to join pictures into one animation, so that I can show a sequence as one file.

## Functional requirements

The card follows S010: it says how many files it fits, starts one batch, asks nothing else, and the source is never changed.

- **S017-R1** WHEN at least two waiting files are images, THE APP SHALL offer the cards "Join into GIF", "Join into WebP" and "Join into MP4", which fit only the images.
- **S017-R2** WHEN the user picks one of these cards, THE APP SHALL ask for the name of the result, with the first image's name already written, and SHALL start when the user accepts it. The images joined are the ones waiting then; if the waiting files change meanwhile, the question closes and nothing starts. This is the one exception to S000-R2 in phase 1, because S000 names this result by what the user types.
- **S017-R3** WHEN the user leaves that question without accepting, THE APP SHALL start nothing and keep the waiting files and the cards.
- **S017-R4** THE APP SHALL put the images in the order of their names, without regard to case, comparing numbers inside them as numbers (`frame2` before `frame10`), and equal names by their folder. The first image is the first in this order.
- **S017-R5** THE APP SHALL show each image for half a second; a tool lets the user choose another time (S018-R20).
- **S017-R6** THE APP SHALL make the result as large as the first image, with at most 1920 pixels on its long side for MP4 and 800 for GIF and WebP; the other images are fitted inside it, centred, without stretching, with the rest transparent in GIF and WebP and white in MP4.
- **S017-R7** THE APP SHALL write one result beside the first image, under the accepted name, cleaned by S004-R11, without adding the extension twice when it was typed.
- **S017-R8** IF one of the images cannot be read, THEN THE APP SHALL fail the whole run, naming that image, and leave no file behind, unfinished ones included.
- **S017-R9** WHILE the images are joined, THE APP SHALL show the run as one job, with its progress and a way to cancel it.

## Non-functional requirements

- **S017-N1** Works on Windows 11 with no network connection; nothing blocks
  macOS or Linux (S000-N1, S005-N2).
- **S017-N2** Every text is in Spanish and English and the cards follow
  S010-N4 and N5.

## Output and naming

The name the user accepts, with the chosen extension (S000, S004-R2, R11). The rest follows spec 004.

## Edge cases

- Hundreds of images: allowed; the work goes image by image.
- Images of different formats and sizes together: R6.
- An empty name: S004-R11 gives `output`.
- Only identical images joined into WebP: the result is a still picture.
- Cancelled, source removed, no space, folder that cannot be written: as in
  S005-R7, S005-R8 and S010-R22.

## Out of scope

- Choosing the order or the size. The time of each image is chosen in a
  tool (S018-R20).
- Transitions, sound, text.

## Done when

- The card works from Quick Drop with a real file and the result has the name
  above.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-15: drafted. The owners approved specs 011 to 017 and their plan in
  advance, after one review by another model (D-048).
- 2026-12-18: the time of each image can be chosen in a tool. Approved by the
  owners with spec 018 (D-049).
