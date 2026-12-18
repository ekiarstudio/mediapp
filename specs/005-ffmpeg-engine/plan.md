# Spec 005 · Plan

| | |
|---|---|
| **Status** | Approved (2026-12-14, in advance; D-044). The review's answers in the spec changelog override this text where they differ; the implementation follows them |
| **Spec** | `specs/005-ffmpeg-engine/spec.md` |
| **Created** | 2026-12-14 |

## Constitution check

| Article | How this plan respects it |
|---|---|
| II. Originals are never touched | Outputs only through spec 004; inputs are passed to FFmpeg as `-i` and never as an output. |
| III. Local first | FFmpeg runs locally; the network is used only by the setup to fetch the pinned build. |
| VII. Cross-platform | Windows ships the pinned build; macOS and Linux use the system FFmpeg (spec N2). |
| VIII. Engines are replaceable | Capabilities `media.probe` and `media.convert` say nothing about FFmpeg; the engine maps them to options. |

**Exceptions:** none.

## Approach

### The build (R1, R2, R10)

- Source: BtbN FFmpeg-Builds, a dated autobuild release (not "latest"), the
  `win64-gpl-shared` zip of an FFmpeg release branch. Shared, because it is
  smaller (about 92 MB unpacked) and ffprobe shares the DLLs.
- `third_party/binaries.toml` gets one `[[binary]]` for ffmpeg with version,
  `licence = "GPL-3.0-or-later"`, `upstream`, `source` (the FFmpeg source
  tarball of that exact commit, and BtbN's build scripts at the release
  tag), `build_flags`, the zip's URL and SHA-256, and the SHA-256 of every
  file kept (`ffmpeg.exe`, `ffprobe.exe`, the DLLs).
- `scripts/ffmpeg.mjs`: downloads the zip into `third_party/ffmpeg/`
  (git-ignored), checks the zip's hash, unpacks `bin/`, checks each file's
  hash, and refuses any mismatch. Idempotent; offline when already present.
  `setup.cmd` and `npm run doctor` call it; `scripts/inventory.mjs` already
  reads `binaries.toml`.
- `npm run build` and the test release build copy `third_party/ffmpeg/bin`
  to `target/release/ffmpeg/`.
- `licenses/allowed.json`: GPL-3.0-or-later already covers the app; the
  binary entry is checked by the existing licence check (D-028).

### The engine (R3 to R9)

A new crate `crates/ffmpeg` (`mediapp-ffmpeg`), depending on
`mediapp-engine`:

- **Finding the program (R1, R3, N2).** Windows: `<exe dir>/ffmpeg/`, then,
  in debug builds and tests only, `<repo>/third_party/ffmpeg/bin/`;
  `MEDIAPP_FFMPEG_DIR` overrides for tests. Never `PATH` on Windows. macOS
  and Linux: the same, then `PATH`. `available()` runs `ffmpeg -version`
  once (cached) and returns `Unavailable` if it is missing or fails.
- **Running it.** Through S003's `ChildProgram` helper, extended with a raw
  mode (no line protocol): priority, no window, job object, death signal,
  stdin closed on cancel, killed 300 ms later (R7, R9). FFmpeg is started
  with `-nostdin -hide_banner -loglevel error -progress pipe:1 -nostats`.
- **`media.probe` (R4).** `ffprobe -v error -print_format json -show_format
  -show_streams <file>`; parsed into a `Value::Text` holding JSON with
  duration (seconds or null), container, and streams (kind, codec, width,
  height, frame rate). Kind of work: processor.
- **`media.convert` (R5, R6).** Input: one file (image, video or
  animation). Setting `format` (one of the eight). Probes first for the
  duration, takes its output through `StepContext::output` (S004) with no
  suffix and the new extension, runs `ffmpeg -i <in> -y <part>` with the
  muxer named explicitly (`-f mp4` and so on, since the file ends in
  `.part`), then `finish`. Progress: `out_time_us / duration`; "working"
  without a duration. `-y` is safe because the `.part` file is the job's own
  empty reservation.
- **Errors (R8).** Exit status non-zero: stderr (last 64 KB) is matched:
  "No space left on device" gives `NoSpace`; "Permission denied" on the
  output gives `CannotWrite`; "Invalid data found", "No such file" or
  "moov atom not found" on the input gives `CannotRead`; otherwise `Other`.
  The text goes to the log through `StepError`.
- **Registration.** The app crate registers the FFmpeg engine at start.

## Decisions

| Decision | Why | Alternative rejected |
|---|---|---|
| Shared GPL build | Smaller; ffprobe and ffmpeg share DLLs | Static: about 205 MB |
| Fetched by a script, not committed | The repository refuses binaries over 1 MB | Git LFS: another service |
| Probe as JSON text value | No new value kind in the workflow format yet | A new `Value` variant |
| Muxer named with `-f` | The output path ends in `.part` | Guessing from the name: impossible with `.part` |

## Test strategy

Test media are generated per test with `ffmpeg -f lavfi -i testsrc=...` and
`sine=...` into a temp folder (N3). Tests skip themselves, naming why, when
no FFmpeg is found (N2).

| Requirement | Tests |
|---|---|
| R1, R3 | `s005_r1_uses_bundled_copy_not_path`, `s005_r3_missing_program_is_unavailable` |
| R2, R10 | `s005_r2_binaries_entry_and_hashes` (node test over `binaries.toml` and the fetched files), `s005_r2_hash_mismatch_refused`, `s005_r10_inventory_lists_ffmpeg` |
| R4 | `s005_r4_probe_video_and_audio`, `s005_r4_probe_image` |
| R5 | `s005_r5_convert_to_each_format` (one test per format in a table), `s005_r5_output_named_by_s004` |
| R6 | `s005_r6_progress_rises_to_done`, `s005_r6_working_without_duration` |
| R7 | `s005_r7_cancel_stops_and_cleans_within_one_second` |
| R8 | `s005_r8_not_media_cannot_read`, `s005_r8_unwritable_folder` |
| R9 | `s005_r9_runs_below_normal_priority` (Windows) |
| N1 | `s005_n1_probe_under_one_second` |
| Done when | `s005_r5_one_step_workflow_through_queue` |

## Risks

| Risk | Plan |
|---|---|
| BtbN removes old dated releases | The hash pins the bytes; a missing file stops setup with a clear message. The studio mirror (before the first public release) removes the risk. |
| 90 MB download in CI | Cache `third_party/ffmpeg` in CI keyed by the zip's hash. |
| No FFmpeg on macOS or Linux runners | Install it with the system package manager in CI, or the tests skip. |
