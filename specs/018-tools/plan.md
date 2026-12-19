# Spec 018 · Plan

| | |
|---|---|
| **Spec** | `specs/018-tools/spec.md` (Approved 2026-12-18, D-049) |
| **Status** | Approved (2026-12-18, by the owners; D-050) |
| **Approved by** | The owners, in chat, after one review |
| **Created** | 2026-12-18 |

HOW the approved spec is built. No code yet.

## Constitution check

| Article | How this plan respects it |
|---|---|
| II. Originals are never touched | Every result goes through spec 004's naming and reservation. The preview only reads. Deleting a recipe deletes only its own file in the recipes folder. |
| III. Local first | No network. The sample is served to the page by the app itself, from this computer, by id. |
| IV. One engine | Every run is a workflow submitted to the one queue. Stills are inspection: they write nothing and run outside the queue, as S003-R28 allows. |
| VI. The interface never waits | The overlay is drawn by the page alone. Reading, checks, stills and the store run off the window's thread; a still that is out of date is stopped. |
| VII. Cross-platform | Nothing new is Windows-only. A video the system cannot play falls to stills everywhere. |
| VIII. Engines are replaceable | Tools and recipes name capabilities (`media.edit`, `media.join`, `media.still`), never FFmpeg. |
| IX. Open formats | Recipes are workflow files; pins are a documented text file. |
| X. Clean licences | No new dependency. |
| XI. One design system | New screens use the shared values and components of specs 002 and 010. |
| XIII. Smallest thing | One new edit capability instead of fusing chains; Quick Drop's reading and batches are shared, not copied. |

**Exceptions:** none.

## Approach

```
page: steps, crop area, time line ──(steps as JSON)──► core: check ──► names, what will not run
                                                        │
place (Quick Drop, a tool, a drop on a tile) ─ files ───┤
                                                        ▼
                          one workflow: one `media.edit` or `media.join` step ──► queue ──► batches
                                                        ▲
                          recipes folder (the same workflow as a file) ──► tiles
```

### One capability for all the steps (R4, R18, R19, R37)

The FFmpeg engine gains `media.edit`: one file in, one file out, every step
as settings, run as **one** FFmpeg command. So the picture and the sound are
encoded at most once by construction.

| Setting | Values | Meaning |
|---|---|---|
| `steps` | text: any of `trim crop speed mute convert`, in that order, separated by spaces | which steps are there (R3) |
| `takes` | `any` (default), `image`, `animation`, `video`, `audio` | the kind the recipe takes |
| `start`, `end` | seconds; `end` 0 means the end of the file | Trim |
| `shape` | `free`, `1:1`, `9:16`, `16:9`, `4:5`, `4:3` | Crop |
| `x`, `y` | 0 to 1: the centre of the area | Crop |
| `width`, `height` | 0 to 1: share of the picture's sides; for a held shape only `width`, the share of the largest area of that shape | Crop (R14) |
| `speed` | 0.1 to 10 | Speed |
| `format` | the formats of S005-R5 | Convert to |
| `quality` | `normal`, `high`, `small` | Convert to |
| `rate`, `side` | frames a second, 1 to 50; long side, from 16; 0 means spec 013's default | Convert to GIF or WebP |

A setting's limits cannot say "0, or from 16", so the engine checks `rate`
and `side` itself and refuses the rest.

`media.join` gains `seconds` (0.02 to 60, default 0.5) and `quality`. The
capabilities of Quick Drop's cards keep their names, settings and limits
(speed 0.5 to 100), so workflows that name them still run. Inside,
`media.speed`, `media.mute` and `media.crop` build the same `Steps`, with one
step, so there is one code path; every test of specs 014 to 017 must pass on
it unchanged.

`crates/ffmpeg/src/steps.rs` is pure and is the only place with the rules:

- `Steps`: the settings above, read from and written to a step's settings.
- `kind` and `already_in`, moved from Quick Drop's `cards.rs`, which calls
  them here: one rule for what a file is (a one-frame GIF is an image) and
  for the format it already has.
- `fit(&Steps, &MediaInfo, &Path) -> Fit`: `Runs { suffixes, format,
  duration, ends_early }` or `Not(reason)`, with the reasons `wrong-kind`,
  `format`, `trim-after-end`, `trim-too-short`, `crop-too-small` and
  `no-change` (R22, R24, R25); a join of fewer than two images is
  `one-image`. The app calls it before running; the engine calls it again and
  refuses what does not fit, so no file ever gets only some steps.
- `area(&Steps, width, height)`: the pixels to crop, with even sides and
  place, at least 16 by 16 (R13, R14). It takes the size **as shown**, which
  `MediaInfo` gains (see "Data model"): today it holds only the stored one. The page has the same function in TypeScript, for the
  overlay; both are tested against one table of cases in
  `tests/fixtures/crop-areas.json`.

Every step that is there adds its suffix, whether or not it changes this
file, so one recipe names all its results alike. A whole Trim or Crop, speed
1, Mute without sound and Convert to the same format change nothing: with
only such steps the file does not run (R25).

### The FFmpeg command

Checked on 2026-12-18 with the pinned 9.1 (10 and 30 frames a second,
variable rate, a picture that starts after the sound, 0.1x, 1x and 10x, MP4,
WebM and MKV): picture and sound ended within 0.023 s of each other, and the
picture started at 0.

The whole chain applies when there is a Trim. Speed alone uses its `fps`
part; other steps alone keep the file's own times.

- **Trim (R12).** `-ss` and `-t` before the input, plus the time of the first
  frame, which `MediaInfo` gains (`start`). A plain cut is not enough: the
  picture started up to one frame late, 0.27 s at 0.1x. So:
  `setpts='if(eq(N,0),0,PTS/S)',fps=R,tpad=stop_mode=clone:stop=-1,trim=end_frame=N`,
  with N = round(length / S × R), at least 1, and for the sound
  `aresample=async=1:first_pts=0,<atempo>,apad,atrim=end=N/R`. The first
  part fills with silence a sound that starts after the picture; checked with
  a beep at a known time at 1x and 2x: within 0.02 s of its place. At 0.1x,
  where one second becomes ten, its edges were within 0.17 s.
- **R** is the file's own rate. For a variable rate it is the highest one it
  declares, at most 60, so that motion is kept; `MediaInfo` gains it.
- **Without a known duration and with an open end**, N is not known: the
  padding and the last cut are left out.
- **Crop.** First the picture as shown: non-square pixels are scaled to
  square ones (S016's edge case; only when there is a Crop); then
  `crop=w:h:x:y` with the pixels of `area`. The area belongs to one picture,
  so with a Crop only the first picture stream is kept: a fixed area fails on
  a second, smaller one.
- **Sound in WebM** keeps `OPUS_LAYOUTS`, as today, last in its chain.
- **Speed (R15).** Below 0.5, `atempo` is chained (0.1 is 0.5 · 0.5 · 0.5 ·
  0.8). Checked: the pitch stays.
- **GIF and WebP (R17).** After Crop and Speed, one `fps` with the lower of
  the rate chosen and R, and one `scale` that never enlarges. GIF stores
  hundredths of a second, so 33 becomes 33.3 on average, within 5%.
- **Mute alone** copies the picture (S015-R3).
- **Qualities (R37).** Normal is what specs 011 to 013 have today.

| | High | Normal | Small file |
|---|---|---|---|
| H.264 (MP4, MOV, MKV) | crf 16 | crf 20 | crf 26 |
| VP9 (WebM) | crf 24 | crf 31 | crf 40 |
| AAC | 128 kbit/s a channel, at least 192 | 192 kbit/s | 48 kbit/s a channel, at most 192 |
| Vorbis (MKV) | q 7 | q 5 | q 2 |
| Opus | 96 kbit/s a channel | its default | 32 kbit/s a channel |
| JPG | q 1 | q 2 | q 6 |
| WebP image / animation | 95 / 90 | 90 / 75 | 70 / 50 |

- **Join (R20).** Seconds are kept in hundredths. GIF and WebP read the
  images at 100/h a second. MP4 adds `fps=100k/h` with k = max(1, round(0.3 h)): 30 frames a second
  for the default, 50 for 0.02 s. The images are stored once on the disk, as
  today, and repeated only by the filter. Checked for 0.02, 0.07, 0.5 and 6 s:
  every image there, each for exactly its time.

### Places: files and reading shared (R5, R6, R33, R34)

Quick Drop's waiting files, reading, Stop and Clear move, with the same
behaviour, into a `Place`, together with the generation and the state of the
wait for the engine: clearing one place never stops the reading of another. There is one per tool, one for Quick Drop, and one short-lived for
each drop on a tile. The reading pool, the coordinator, the one lock, the
queue follower, the batches and the destination question stay single, so a
batch started anywhere is in the same list (R23).

- Each waiting file keeps its `MediaInfo`, which `fit` and the page need; a
  place can also take one file out (R5).
- A tool's place keeps its files after running (R22). The sample is the first
  usable file by name until the user picks another.
- A tile's place runs the recipe when its files are read, puts the files that
  did not fit in the batch's "not run" list with the reason, and goes away.
  If nothing fits, or the engine is unavailable, that list or that reason is
  shown under the recipe's name and no batch starts.

### Drops on a tile (R6, R33)

The core keeps the paths; the page knows what is under the pointer:

1. `Enter` and `Over` send the position, at most 30 times a second, so the
   tile under it is marked.
2. On `Drop` the core keeps the paths under a number and sends the number and
   the position. The page finds what is there with `elementFromPoint` and
   answers `drop_take(number, place)`: a tile, the tool on screen, or Quick
   Drop. If no answer comes within one second, or another drop arrives, the
   files go to Quick Drop, so none is ever lost. With a question open the
   drop is ignored, as today (S010-R5).

Positions are physical pixels of the window; the page divides by its
`devicePixelRatio`.

### The preview (R8 to R11, N1)

Checked on 2026-12-18 in the WebView2 engine (159) without a window, on the
studio machine:

| File | Result |
|---|---|
| H.264 (8 and 10 bits), HEVC, AV1, VP9, in MP4, MKV and WebM; AAC, AC-3, Vorbis | plays; a seek took 12 to 416 ms |
| Rotated, and non-square pixels | plays at the size as shown |
| ProRes in MOV | loads with size 0 × 0: caught by R10's size check |
| MPEG-2, AVI | refused: stills |
| Speeds 0.1 to 10 | real speed within 1%, with sound; below 0.0625 refused |

- **Playing.** `<video>` over a custom scheme, `sample`, that the core
  answers by file id with byte ranges of at most 1 MB. Only files in a place
  can be read, and the page never names a path. The content policy gains
  `media-src` and `img-src` for that scheme (`http://sample.localhost` on
  Windows, `sample:` elsewhere) and `data:` for images, nothing else.
- **Images and animations** use `<img>` over the same scheme.
- **Stills.** On an error, or a size that differs from the one read by more
  than 2 pixels, the page shows stills: a new capability, `media.still`,
  gives one frame at a time as a JPEG of at most 1280 pixels, in text, with
  nothing written to disk. One runs at a time for each tool; only the last
  moment asked for is kept. Measured: 0.5 s for a 1080p frame far from a key
  frame.
- **Sound not heard.** If the file has sound and the browser says it has
  decoded none after half a second of playing, the page says that the result
  will have it. Only Chromium gives that number; elsewhere nothing is said.
- **Overlay.** The crop area and the time line are drawn from the steps by
  the page, with no call to the core, so they follow within a frame. The
  names and the files that will not run are asked for 100 ms after the last
  change.
- **Hand, keys and typing (N3).** The area and the two ends of the time line
  are focusable, move with pointer events and with the arrow keys (2 pixels
  or 0.01 s; with Shift 20 pixels or 1 s), and each has number boxes. The ends
  are sliders, and the area has a named group of sliders, with their values
  as text. The area moves by 2 pixels because video keeps colour for each 2 by
  2 pixels, so that is the smallest true move.
- **What the page gets** for each file of a place: id, name, kind, size as
  shown, start, duration, rate, and whether it has sound. `tool_check`
  answers, for the steps given: the sample's result name and duration, and
  for each file that will not run or ends early, its id and reason.

### Recipes (R26 to R31, R35)

`src-tauri/src/recipes.rs`, in the folder that holds the user's choices
(`MEDIAPP_CONFIG_DIR` moves it in tests):

- `recipes/<id>.json`: one workflow file each, with one `media.edit` or
  `media.join` step and one input. The id is the file's name: a number
  above every one in the folder and in the pins, so a deleted recipe's pin is
  never inherited. The recipe's name is inside.
- `recipes.json`: the ids of the pinned recipes, in order, with a format name
  and a version.
- Files are written whole, then renamed, as the choices are, under one lock.
  Deleting takes out the pin first. A pin without its recipe is ignored.
- At start the folder is listed with the workflow reader and `Steps`, not
  with the check against the engines, so recipes are listed also when FFmpeg
  is missing. A file that does not read, is newer, or is any other workflow
  is listed with that reason (R31). A setting this version does not know
  counts as "not made of these steps".
- **The tool of a recipe (R30)** follows from its steps: Crop and trim with a
  Trim or a Crop; else Speed and audio with a Speed or a Mute; else Animate
  when it joins or makes a GIF or a WebP of something that moves; else
  Convert.
- **First start (R35).** If there is no `recipes` folder, any old
  `recipes.new` is removed, the four examples are written to a new one, then
  `recipes.json`, and last the folder is renamed to `recipes`:
  a stop half-way starts again, and a deleted example does not come back.
- Both files are described in a new `docs/formats/recipes.md`. The workflow
  format does not change and stays at version 1: everything new is a setting
  of a capability. `docs/formats/workflow.md` gains a line that points there.

### Running (R21 to R25, R36)

`tool_run` and `recipe_run` build one workflow from the steps and submit it
for all the files that fit, as Quick Drop does today; the registration of the
batch, the retries and the questions are the same code. The batch's title
becomes one of: a card's action, the steps of a tool, or a recipe's name. The
name shown before running comes from the same naming code as the result's, for
the sample.

## Modules

| Part | Where | Requirements covered |
|---|---|---|
| `steps.rs`: steps, kind, fit, area, suffixes | `crates/ffmpeg` | R3, R4, R12 to R18, R22, R24, R25 |
| `edit.rs`, `convert.rs`, `join.rs`: one command, qualities, seconds | `crates/ffmpeg` | R12 to R20, R37 |
| `still.rs`; `probe.rs` gains the start, the highest rate and the pixel shape | `crates/ffmpeg` | R8, R10, R12, R13 |
| Child program whose output is bytes; the name an output would get, without reserving it | `crates/engine` | R10, R21 |
| `place.rs`, from today's `mod.rs` and `reading.rs` | `src-tauri` `quick_drop` | R5 to R7, R33, R34 |
| `tools.rs`: check, run, stills | `src-tauri` | R21 to R25 |
| `recipes.rs` | `src-tauri` | R26 to R32, R35, R36 |
| `sample.rs`: the `sample` scheme | `src-tauri` | R8 to R10 |
| `src/tools/`: state, preview, crop area, time line, step cards | interface | R1 to R20, R37, N1, N3 |
| `src/screens/Tools.svelte`, `Library.svelte`; tiles in `QuickDrop.svelte` | interface | R1, R2, R21 to R34 |
| `batches.rs` and `BatchSection.svelte`: titles and "not run" | both | R23, R24, R33 |

## Data model

- `media.edit`, `media.still`, and the new settings of `media.join`: above.
- `MediaInfo` gains `start`; picture streams gain `top_rate`, `pixel_shape`
  and `turned` (the rotation mark). All optional, with defaults. One function,
  `shown_size()`, gives the size upright and with square pixels, to `area`, to
  the page and to R10's comparison.
- `recipes/<id>.json` and `recipes.json`: above. No database.

## Decisions

| Decision | Why | Alternative rejected |
|---|---|---|
| One `media.edit` with every step | One encoding by construction; no change to the queue or the format | A chain of today's capabilities, fused by the engine: the queue runs steps one by one, so it would need a planner that joins them. The price: a recipe opened as a graph in phase 5 shows one node |
| `takes` is a setting | The format stays at version 1 | A new input kind in the workflow format: a new version for one word |
| Crop as centre and share | One rule gives R14 on any size, and the exact pixels on the same size | Pixels and the size of the sample: the same, with more to store |
| Constant rate when there is a Trim | Picture and sound end together, also at 0.1x | Keeping a variable rate: the last frame's length is not under control |
| The page says where a drop fell | Only the page knows where the tiles are | Sending every tile's place to the core on each layout change |
| Own `sample` scheme by id | The page never names a path, as in S010-R29 | Tauri's asset scheme: paths in the page, and an allow list that only grows |
| Stills as text in the answer | Nothing written to disk | A temporary file for each moment |
| The highest declared rate, at most 60, for a variable rate | A screen recording that averages 9 frames a second in bursts of 30 keeps its motion | The average rate: loses two of every three frames in the bursts |
| Tiles reordered with pointer events and keys | The window takes file drags, which can stop HTML drag and drop on Windows | HTML drag and drop |
| No playable copy for other videos | Decided by the owners (D-049) | A light copy |

## New dependencies

None. The text of a still is written with the base64 encoding of a few lines
of our own.

## Test strategy

Each test's name starts with its requirement. Tests come first, and only the
tests of the task at hand are run; the real-app tests run once, before the
pull request, on the second screen.

| Requirement | Tests | Kind |
|---|---|---|
| R1, R2 | `s018_r1_tools_entry_and_four_tools`, `s018_r2_own_steps_already_added` | Interface |
| R3, R4 | `s018_r3_add_and_remove_steps_that_fit`, `s018_r4_steps_always_in_order` | Interface, Rust |
| R5, R7 | `s018_r5_first_usable_by_name_is_the_sample`, `s018_r5_settings_brought_to_the_limit`, `s018_r7_tool_kept_between_screens` | Rust, interface |
| R6 | `s018_r6_drop_goes_to_the_tool_on_screen` | Rust, interface |
| R8 to R11 | `s018_r8_overlay_follows_steps`, `s018_r9_plays_the_part_at_the_speed`, `s018_r10_error_or_other_size_shows_stills`, `s018_r10_still_of_a_moment` (MPEG-2, ProRes, rotated), `s018_r11_says_what_it_does_not_show`; `s018_r8_sample_served_by_id_with_ranges` | Interface, Rust |
| R12 | `s018_r12_picture_and_sound_cut_together` (the cases checked above), `s018_r12_times_typed` | FFmpeg, interface |
| R13, R14 | `s018_r13_area_even_and_at_least_16`, `s018_r14_area_on_other_sizes` (one table, Rust and TypeScript), `s018_r13_crops_as_shown` (rotated, non-square) | Rust, interface, FFmpeg |
| R15, R16 | `s018_r15_speeds_keep_pitch_and_length` (0.1, 0.25, 4, 10), `s018_r15_duration_shown`, `s018_r16_no_sound` | FFmpeg, interface |
| R17, R37 | `s018_r17_rate_and_side`, `s018_r17_never_more_than_the_source`, `s018_r37_sizes_in_order` (small ≤ normal, every format) and `s018_r37_high_is_closer_to_the_source` (SSIM) | FFmpeg |
| R12, sound | `s018_r12_late_sound_stays_in_its_place`, `s018_r12_end_of_file_kept`, `s018_r19_surround_sound_in_webm`, `s018_r13_crop_with_two_pictures` | FFmpeg |
| R18, R19 | `s018_r18_keeps_the_format`, `s018_r19_one_run_one_result`, `s018_r19_mute_alone_copies` | FFmpeg |
| R20 | `s018_r20_each_image_for_its_time` (0.02, 0.07, 0.5, 60 s; GIF, WebP, MP4) | FFmpeg |
| R21, R22, R24, R25 | `s018_r21_name_before_running_is_the_result`, `s018_r22_all_the_steps_or_none`, `s018_r24_ends_before_start_or_end`, `s018_r25_nothing_to_change` | Rust, interface |
| R23 | `s018_r23_one_list_of_batches` | Rust, interface |
| R26 to R30 | `s018_r26_saved_without_any_file`, `s018_r27_kept_after_restart`, `s018_r28_library_lists_recipes`, `s018_r29_rename_duplicate_pin_delete`, `s018_r30_edit_asks_before_replacing` | Rust, interface |
| R33, places | `s018_r33_unanswered_drop_goes_to_quick_drop`, `s018_r33_clear_elsewhere_does_not_stop_it`, `s018_r33_engine_missing_said` | Rust |
| R3, kinds | `s018_r3_same_kind_as_the_cards` (the cards' own cases) | Rust |
| R31, R35 | `s018_r31_bad_newer_and_other_files_listed`, `s018_r35_four_examples_once`, `s018_r35_stopped_half_way` | Rust |
| R32 to R34, R36 | `s018_r32_tiles_and_their_order`, `s018_r33_drop_on_a_tile_runs_at_once`, `s018_r34_pick_with_and_without_waiting_files`, `s018_r36_join_named_after_the_first` | Rust, interface |
| N1, N2 | `s018_n1_still_within_one_second`, `s018_n2_batch_of_20_within_one_second`; overlay: no call to the core between a change and its drawing; measured on the reference machine before release | Rust, interface, measure |
| N3, N4 | `s018_n3_everything_with_keys`, `s018_n4_every_text_in_both_languages`; S002's checks on the new screens | Interface, real app |
| N5 | Every Rust test on the three systems in CI | CI |

Real app, once: open each tool, play a sample through the `sample` scheme,
run a tool, save and pin, run the tile through a test-only command that takes
a place, built only with `test-steps` as S010's is. By
hand, by the owners: a drop from Explorer on a tile and on a tool at 125% and
150%, the reorder by mouse, and Narrator.

## Risks and unknowns

| Risk | Smallest experiment |
|---|---|
| Playing through a custom scheme was not checked in the real app: the check above used a local server | First task: a real-app test that plays and seeks a 20 s video over the scheme. If it fails, Tauri's asset scheme, which is made for this and needs one of its features turned on, replaces it, after asking the owners |
| HEVC depends on the computer's graphics | None needed: the failure gives stills |
| The position of a drop at 125% and 150%, and on a second screen | The owners' manual pass; the mapping is one tested function |
| Moving Quick Drop's state into places could break spec 010 | It goes first and alone, and every S010 test passes before anything else. Only these edits to those tests are allowed: defaults for the new fields in literals, the new commands in the mocked core, and the counts of sidebar entries that S002-R2 changes. Positions travel in an event of their own, so the drag tests stay |
| A still from a long, high-resolution file takes more than 1 s | N1 promises it for 1080p; the old picture stays, marked as loading |

## Open questions

None. Q1, converting a file to its own format with another quality, was
settled with the plan's approval: it runs with High or Small file (R25 as
amended, D-050).

## Changelog

- 2026-12-18: drafted after checking playback, trimming, speeds and joins.
- 2026-12-18: revised after one review (Claude Sonnet 5.5, 15 findings): the
  size as shown, late sound, several pictures, drops never lost, state for
  each place, one rule for kinds, joins that do not fill the disk, the tool of
  a recipe, its storage, and more tests.
- 2026-12-18: approved by the owners in chat, with the change of R25.
