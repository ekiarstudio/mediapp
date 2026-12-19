# Spec 018 · Tools with steps; save as recipe; pin

| | |
|---|---|
| **Status** | Approved (2026-12-18, by the owners; D-049) |
| **Owner** | Ekiar Studio owners |
| **Created** | 2026-12-18 |
| **Depends on** | S000, S002, S003, S004, S005, S010 to S017 |
| **Mockup** | `docs/plan/combined.html`, part 2, screens 2.1 and 2.3 (reference only) |

WHAT and WHY only. No technology, no file or function names; those go in `plan.md`.

## Context and goal

Quick Drop does one thing to a file with fixed settings. Some jobs need a
look first (where to crop, when to start) or several steps at once, and the
same people repeat them every week. With this spec a tool shows the file,
lets the user set one or more steps, runs them, and saves them as a recipe
that can be pinned to Quick Drop and run again with one drop.

## Users

The maker of S000: a designer, video editor or small studio that repeats the
same small chains. Also the quick converter, when a default is not enough.

## User stories

- **H1** As a quick converter, I want to see my video and choose the part
  and the moment I keep, so that the result is right the first time.
- **H2** As a maker, I want to put several steps together and run them at
  once, so that I do not convert the same file three times.
- **H3** As a maker, I want to save those steps as a recipe, so that I do not
  set them again.
- **H4** As a maker, I want to drop files on a pinned recipe, so that a
  repeated job is one gesture.

## Words used here

- **Step:** one thing done to the file. The kinds are Trim, Crop, Speed,
  Mute and Convert to.
- **Sample:** the one file a tool shows.
- **Recipe:** steps saved with their settings and a name.
- **Tile:** a pinned recipe on Quick Drop.

## Functional requirements

### The tools

- **S018-R1** THE APP SHALL have a "Tools" entry in the sidebar's Make group
  with four tools: Convert, Crop and trim, Speed and audio, and Animate.
- **S018-R2** WHEN the user opens a tool, THE APP SHALL show a place to drop
  or choose files and the tool's own steps already added: Convert to for
  Convert; Crop and Trim for Crop and trim; Speed for Speed and audio;
  Convert to, set to GIF, for Animate.
- **S018-R3** THE APP SHALL let the user add any kind of step that fits at
  least one of the files and is not there yet, and remove any step. Each kind
  is there at most once. What each step fits is in "What each step fits".
- **S018-R4** THE APP SHALL always apply and list the steps in this order,
  whatever order they were added in: Trim, Crop, Speed, Mute, Convert to.
- **S018-R5** WHEN files are added to a tool, THE APP SHALL take and read
  them as S010-R6 to R15 say, show the first usable one, by name, as the
  sample, and let the user choose another as the sample or take any out. A
  setting that does not fit a new sample is set to its limit, and the app
  says so.
- **S018-R6** WHEN the user drags files over a tool's screen, THE APP SHALL
  keep that screen and take the files there. This amends S010-R3.
- **S018-R7** WHILE the app is open, THE APP SHALL keep a tool's files and
  steps when the user goes to another screen and comes back.

### The preview

- **S018-R8** THE APP SHALL show the sample as it is, turned upright, with
  the steps' settings drawn over it: the crop area, and the start and end on
  a time line. A still image has no time line; a sound has no picture.
- **S018-R9** WHEN the user plays a sample that is a video, THE APP SHALL
  play only the part between start and end, at the chosen speed, and silent
  when there is a Mute step. IF the sound cannot be heard at that speed, THEN
  THE APP SHALL say that the result will have it.
- **S018-R10** IF the app cannot play a sample, or plays it with another
  picture size than the one read from the file, THEN THE APP SHALL say so and
  show the still picture of the moment chosen on the time line, so that every
  step can still be set.
- **S018-R11** THE APP SHALL say that the preview does not show the colours
  and quality of the result when there is a Convert to step.

### The steps

- **S018-R12** Trim SHALL keep the frames from a start up to an end, both set
  on the time line or typed in hundredths of a second, counted from the first
  frame. Picture and sound are cut at the same times, and their lengths in
  the result differ by less than 0.05 seconds. The end can be "end of the
  file", and a recipe keeps it so. The start is before the end by at least
  one frame. Typed times accept a point or a comma, and minutes.
- **S018-R13** Crop SHALL keep an area of a video's picture, as shown, that
  the user moves and resizes by hand or by typing its size and place, either
  freely or held to 1:1, 9:16, 16:9, 4:5 or 4:3. The area is at least 16 by
  16 pixels, its sides are even, and the app shows the rounded values.
- **S018-R14** WHEN a crop is applied to a file whose picture has another
  size, a free crop SHALL keep the same proportional place and size; a crop
  held to a shape SHALL keep that shape, the same proportional centre, and
  the same share of the largest area of that shape that fits the picture,
  moved inside the picture if needed.
- **S018-R15** Speed SHALL accept any value from 0.1 to 10, rounded to
  hundredths, with buttons for 0.25, 0.5, 1.5, 2 and 4, and follow S014-R2,
  R3 and R6 over the whole range. THE APP SHALL show the duration of the
  result before running.
- **S018-R16** Mute SHALL leave the result without sound.
- **S018-R17** Convert to SHALL offer the formats S005-R5 allows for the
  files and follow specs 011 to 013. For a video made a GIF or animated WebP
  it SHALL also let the user choose the frames a second, from 1 to 50, and
  the long side, from 16 pixels, with the values of spec 013 as defaults. The
  result never has more frames a second than the source nor a larger picture
  than the one left after Crop, and its average rate is within 5% of the one
  chosen. An animation keeps its own (S013-R5).
- **S018-R37** Convert to SHALL offer three qualities: High, Normal and Small
  file, with Normal as default, the quality of specs 011 to 013. High never
  looks worse than Normal and Small file never makes a larger file than
  Normal. PNG and GIF offer none.
- **S018-R18** WHEN there is no Convert to step, THE APP SHALL write the
  source's format as S014-R4 and S016-R5 say.
- **S018-R19** WHEN several steps run on one file, THE APP SHALL encode its
  picture and its sound at most once, and write one result. When Mute is the
  only step that changes the file, the picture is copied (S015-R3).
- **S018-R20** WHEN there are two or more images in Animate, THE APP SHALL
  offer "Join into one file", on by default, which follows spec 017 and its
  question for the name, and lets the user choose the seconds each image is
  shown, from 0.02 to 60, with 0.5 as default. No image is left out, and each
  is shown for its time within one frame.

### What each step fits

| Step | Fits |
|---|---|
| Trim | a video with a moving picture |
| Crop | a video with a moving picture |
| Speed | a video with a moving picture |
| Mute | a video with a moving picture |
| Convert to | what S005-R5 allows |

A recipe remembers whether it takes images, animations, videos or sounds
when Convert to could fit several; the tool proposes the kind of the sample.

### Running

- **S018-R21** THE APP SHALL show, before running, the name proposed for the
  sample's result (a clash may add a number, S004-R3), and which files will
  not run and why.
- **S018-R22** WHEN the user runs a tool, THE APP SHALL run all its steps on
  every file they all fit, as one batch, and keep the files and the steps in
  the tool. It SHALL never run only some of the steps on a file.
- **S018-R23** THE APP SHALL show the batches started in a tool on that
  tool's screen and on Quick Drop, as one list, with everything S010-R22 to
  R37 gives a batch. Clearing them on one screen clears them on the other.
- **S018-R24** IF a file ends before the start of a Trim, THEN THE APP SHALL
  not run it and say why; IF it ends before the end of the Trim, THEN THE
  APP SHALL keep up to its own end and say so.
- **S018-R25** A step whose result a file already has (Mute on a video with
  no sound, Convert to its own format with Normal quality or with a format
  that has none) SHALL count as fitting. IF no step
  would change a file, THEN THE APP SHALL not run it and say why.

### Recipes

- **S018-R26** WHEN the user chooses "Save as recipe", THE APP SHALL ask for
  a name, with one proposed from the steps, and whether to pin it, and save
  the steps and their settings without any file (S000-R9).
- **S018-R27** THE APP SHALL store each recipe on this computer as a workflow
  file of S003-R3, and apart from it which recipes are pinned and their
  order, also in a documented text file. Both stay after the app ends.
- **S018-R28** THE APP SHALL have a "Library" entry in the sidebar's Organise
  group with one section, Recipes, that lists every recipe with its name,
  its steps and whether it is pinned.
- **S018-R29** THE APP SHALL let the user rename, duplicate, edit, pin,
  unpin and delete a recipe there. Deleting asks first, and never touches a
  file made with it.
- **S018-R30** WHEN the user edits a recipe, THE APP SHALL open its steps in
  the tool they belong to, with "Save" to change that recipe and "Save as
  recipe" to make another. IF that tool already holds steps the user changed,
  THEN THE APP SHALL ask before replacing them.
- **S018-R31** IF a stored recipe cannot be read, was written by a newer
  version, or is a workflow that is not made of these steps, THEN THE APP
  SHALL list it with that reason, offer only to show it in its folder or to
  delete it, show no tile for it, and go on with the others.

### Pinned recipes on Quick Drop

- **S018-R32** THE APP SHALL show each pinned recipe as a tile on Quick Drop,
  with its name, its number of steps and an example of the result's name, in
  an order the user can change with the mouse and with the keyboard.
- **S018-R33** WHEN the user drops files on a tile, THE APP SHALL read them
  and at once run the recipe on those it fits, as one batch, without asking,
  and list the others with the reason. The files waiting on Quick Drop stay
  as they are. This amends S010-R2 and R6 for drops on a tile.
- **S018-R34** WHEN the user picks a tile with the mouse or the keyboard, THE
  APP SHALL run it on the waiting files it fits and take those out of the
  waiting files. With none waiting, it SHALL open the file picker and run the
  recipe on the files chosen; with some waiting and none that fits, it SHALL
  say so and start nothing. While files are read, tiles wait as cards do.
- **S018-R35** WHEN the app starts and has no store of recipes yet, THE APP
  SHALL make one with four pinned recipes: image to WebP, video to MP4, video
  to GIF, and speed 2x with mute, each fitting only the kind in its name. They
  are ordinary recipes, named in the language of that moment; one the user
  deletes does not come back.
- **S018-R36** IF a recipe joins images, THEN THE APP SHALL name its result
  after the first image when it runs from a tile, without asking.

## Non-functional requirements

- **S018-N1** On the reference machine (S001-N2), a change of a setting shows
  in the preview within 100 milliseconds, and the still picture of R10 within
  1 second, for a 1080p video.
- **S018-N2** For up to 20 files on the local disk dropped on a tile, the
  batch is in the list within 1 second.
- **S018-N3** Every screen, the crop area and the time line included, can be
  used with the keyboard alone and a screen reader (S000-N4). The arrow keys
  move the crop area, and the start and the end, by the smallest amount, and
  by a larger one with Shift; a screen reader hears the new values; and
  everything that can be dragged can also be typed or moved with keys.
- **S018-N4** Every text is in Spanish and English; the screens follow
  S010-N5.
- **S018-N5** Works on Windows 11 with no network connection. macOS and Linux
  are not blocked; where the system cannot play a format, R10 applies.

## Output and naming

Suffixes in step order (S004-R2), then the extension: `name_trim.<ext>`,
`name_crop.<ext>`, `name_speed_<n>x.<ext>`, `name_muted.<ext>`; Convert to
adds only the extension. For example `clip_trim_crop_speed_2x.gif`. `<n>` has
no needless zeros: `1.5`, `2`. A file converted to its own format gets a
number, such as `clip (2).mp4` (S004-R3).

## Changes to other specs

Applied when this spec was approved (2026-12-18):

- S000, naming table: a row "Trim video", `name_trim.<ext>`.
- S002-R2: the entries are Quick Drop, Tools, Library and Settings.
- S003: the workflow format's document gains what these steps and the kinds
  of a recipe need; a file written before stays readable (S003-R7).
- S011 and S012, "Out of scope": the quality is chosen here (R37).
- S005-R5: the new settings of the FFmpeg engine.
- S010-R2, R3, R6, R16, R19 and R37: drops on a tool (R6) and tiles (R33,
  R34); its "Out of scope" no longer names tiles.
- S016, edge case: non-square pixels are cropped as shown.
- S017-R5: the time of each image can be chosen here. Its "Out of scope" no
  longer sends the order and the size to this spec; they stay out.

## Edge cases

- A file removed or changed after it was added: the job fails (S010).
- A very long video: the time line can be set to the hundredth by typing.
- A source whose first frame is not at time 0: times count from that frame.
- At 0.1x a video lasts ten times longer: R15 shows it before running.
- The store of recipes cannot be written: the app says so and keeps working;
  nothing is saved.
- Running the same steps twice: a second result with a number (S004-R3).
- Many joined images: the space is checked before starting, as in S017.
- A video without a known duration: Trim by typed times only.
- Two recipes with the same name: allowed; each is its own.
- Images: only Convert to, and joining, fit them; Crop for images is spec 032.
- The engine missing: tools, tiles and recipes say so, as S010-R20.

## Out of scope

- A preview of the real result, and playing files the system cannot play: a
  light copy made to play them can come later.
- Other image edits (spec 032), volume, fades, and several cuts of one video.
- Opening a recipe as a workflow graph (S000-R10): phase 5.
- The pad (spec 019) and search (spec 020).
- Sharing recipes between computers.

## Done when

- From a clean install, a video can be trimmed, cropped by hand, sped up and
  made a GIF in one run from a tool, saved as a recipe, pinned, and run again
  by dropping another video on its tile.
- Every requirement has a passing test with its ID in its name.

## Open questions

None.

## Changelog

- 2026-12-18: drafted from S000, the mockup and the owners' answers in chat:
  four tools; trim included; one sample, several files on run; four example
  recipes; the original with the settings over it as preview; speeds from
  0.1x to 10x; recipes in Library; a drop on a tile runs at once.
- 2026-12-18: revised after one review (Claude Sonnet 5.5, 15 findings):
  what each step fits, all the steps or none on a file, one encoding, crops
  on other sizes, exact trim, limits of GIF and WebP, joining, recipes that
  cannot be read, keyboard use, and the other specs this one changes. How a
  chain is stored and run is left to the plan.
- 2026-12-18: the owners settled the open questions in chat: three qualities,
  and still pictures for videos the app cannot play.
- 2026-12-18: approved by the owners in chat (D-049).
- 2026-12-18: R25 amended with the plan: a file converted to its own format
  with High or Small file quality runs. Approved by the owners (D-050).
