# Spec 005 · Tasks

The spec and plan are approved in advance (2026-12-14, D-044). Tasks are
done in order in one batch, tests first, each ticked when verified.

- [x] **T1** The pinned build: `binaries.toml`, `scripts/ffmpeg.mjs`,
  setup, build copy, inventory, CI
  - Covers: R1 (part), R2, R10
  - Done before T2 and T3, in the same batch: the build is fetched into
    `third_party/ffmpeg/bin` (`ffmpeg.exe`, `ffprobe.exe` and the DLLs),
    `npm run build` copies it to `target/release/ffmpeg`, and its node
    tests are `s005_r2_binaries_entry_and_hashes`,
    `s005_r2_hash_mismatch_refused` and `s005_r10_inventory_lists_ffmpeg`.
    T2 and T3 did not rerun those node tests.
- [x] **T2** The engine crate: finding the program, raw child mode,
  `media.probe`
  - Covers: R1, R3, R4, R9, N1, N2
  - Adds `crates/ffmpeg` (`mediapp-ffmpeg`) and
    `ChildProgram::run_raw` in `crates/engine/src/child.rs`: each output
    line goes to a callback, and the exit status and the last 64 KB of
    error output are returned; a cancel uses the existing stop (input
    closed, killed 300 ms later, reaped before the step returns). The
    S003 child tests are unchanged; the raw mode is tested through a new
    test capability `test.child-raw` of `ChildEngine`.
  - Finding the program, as the review's answers say: `<exe dir>/ffmpeg`,
    then in debug builds and tests the repository's copy;
    `MEDIAPP_FFMPEG_DIR` is honoured only in debug builds and tests, and
    then alone; never `PATH` or the current folder on Windows; `PATH`
    last on macOS and Linux.
  - The check runs on a thread of its own when the engine is made; until
    it ends both capabilities are unavailable ("FFmpeg is still being
    checked"). On Windows it checks the SHA-256 of every file listed for
    FFmpeg (the two programs and the DLLs, after the batch review) against `binaries.toml` before running them, then that
    both report the pinned version; on macOS and Linux that the encoders
    `libx264` and `libwebp` are listed.
  - `media.probe` runs `ffprobe` with `-protocol_whitelist file`,
    `-pattern_type none` and an absolute `file:` input, and gives a JSON
    text: `duration` (seconds or null), `container`, and `streams` with
    `kind`, `codec`, and for video `width`, `height`, `frame_rate`.
- [x] **T3** `media.convert`, progress, cancel, errors, registration in
  the app
  - Covers: R5 to R8, N3
  - The conversion table of R5 is checked after the probe and before any
    file is made. Options: `-map 0:V? -map 0:a?`, an even-size scale and
    `-f mp4|webm|mov|matroska` for the four containers; `-map 0:V:0 -an`
    and `-f gif` or `-f webp` for GIF and WebP (WebP keeps every frame);
    `-frames:v 1 -update 1` with `-c:v png` or `-c:v mjpeg` and
    `-f image2` for PNG and JPG. Inputs are absolute `file:` paths under
    `-protocol_whitelist file`; `-pattern_type none` is added only when
    the probe found the image sequence reader, because FFmpeg refuses the
    option for any other. `-threads` and `-filter_threads` are the
    processors divided by the queue's processor limit.
  - A final step writes through `StepContext::output` and `finish`; a step
    that only feeds another writes a scratch file. Progress comes from
    `-progress pipe:1` with `-stats_period 0.1`.
  - Errors: the input is opened in Rust first (`file not found`, `file
    cannot be read`); a failed probe or a file with no stream is `file
    cannot be read`; after a failed run, FFmpeg's text is matched for a
    full disk, or a failed write with under 16 MB free in the folder, or
    unreadable input; anything else is `other`. FFmpeg's last messages
    are in the failure's text, which goes to the log.
  - `src-tauri` registers the engine at start (`engines()`).

## Validation

| Requirement | Test | Result |
|---|---|---|
| R1 | `s005_r1_uses_bundled_copy_not_path`, `s005_r1_env_override_ignored_in_release`, `s005_r1_this_app_finds_ffmpeg_beside_the_executable`, `s005_r1_bundled_build_is_pinned`, `s005_r1_encoders_include_libx264_libx265_libwebp`, `s005_r1_not_nonfree`, `s005_r1_encoders_read_by_name` | Pass 2026-12-14 (Windows 11) |
| R2 | `s005_r2_binaries_entry_and_hashes`, `s005_r2_hash_mismatch_refused`, `s005_r2_copy_deletes_only_what_it_writes` (T1) | Pass 2026-12-14 (Windows 11), node tests rerun after the batch review |
| R3 | `s005_r3_missing_program_is_unavailable`, `s005_r3_changed_program_is_unavailable`, `s005_r3_every_pinned_file_is_hashed`, `s005_r3_changed_library_is_unavailable`, `s005_r3_other_version_is_unavailable`, `s005_r3_check_runs_in_background`, `s005_r3_failed_check_gives_its_reason`, `s005_r3_pinned_values_read_from_binaries_toml`, `s005_r3_version_compared_with_pinned` | Pass 2026-12-14 (Windows 11) |
| R4 | `s005_r4_probe_video_and_audio`, `s005_r4_probe_image`, `s005_r4_probe_video_only_and_audio_only`, `s005_r4_unicode_path_probe_and_convert`, `s005_r4_probe_answer_read`, `s005_r4_input_kinds`; after the amendment for spec 010: `s005_r4_reports_more_than_one_frame`, `s005_r4_frame_count_selects_pictures_only`, `s005_r4_undecodable_picture_cannot_be_read` | Pass 2026-12-14 (Windows 11) |
| R5 | `s005_r5_convert_to_each_format`, `s005_r5_image_conversions`, `s005_r5_audio_only_conversions`, `s005_r5_video_without_audio_and_gif_input`, `s005_r5_odd_size_made_even`, `s005_r5_other_streams_left_out`, `s005_r5_output_named_by_s004`, `s005_r5_convert_feeds_next_step`, `s005_r5_conversion_table`, `s005_r5_options_per_format`, `s005_r5_app_registers_ffmpeg_engine`, `s005_r5_one_step_workflow_through_queue` (done when), `s005_r5_animated_webp_is_an_animation` (D-047) | Pass 2026-12-14 (Windows 11) |
| R6 | `s005_r6_progress_rises_to_done`, `s005_r6_working_without_duration`, `s005_r6_progress_from_ffmpeg_lines`, `s005_r6_raw_mode_hands_over_every_line` | Pass 2026-12-14 (Windows 11) |
| R7 | `s005_r7_cancel_stops_and_cleans_within_one_second`, `s005_r7_raw_mode_cancel_within_one_second` | Pass 2026-12-14 (Windows 11) |
| R8 | `s005_r8_missing_input_is_file_not_found`, `s005_r8_not_media_cannot_read`, `s005_r8_unwritable_folder`, `s005_r8_ffmpeg_failure_is_other_with_its_messages`, `s005_r8_messages_classified`, `s005_r8_failure_names_file_and_keeps_messages`, `s005_r8_free_space_read`, `s005_r8_raw_mode_gives_status_and_error_tail` | Pass 2026-12-14 (Windows 11) |
| R9 | `s005_r9_runs_below_normal_priority`, `s005_r9_ffmpeg_ends_with_app`, `s005_r9_threads_capped_by_processor_limit`, `s005_r9_threads_given_to_ffmpeg` | Pass 2026-12-14 (Windows 11) |
| R10 | `s005_r10_inventory_lists_ffmpeg` (T1; now asserts `build_scripts`) | Pass 2026-12-14 (Windows 11), node tests rerun after the batch review |
| R11 | `s005_r11_network_protocol_refused`, `s005_r11_names_read_literally`, `s005_r11_probe_reads_local_file_only`, `s005_r11_convert_reads_local_files_only`, `s005_r11_file_url_is_absolute` | Pass 2026-12-14 (Windows 11) |
| N1 | `s005_n1_probe_under_one_second` | Pass 2026-12-14 (Windows 11) |
| N2 | `s005_n2_path_used_outside_windows_only` | Pass 2026-12-14 (Windows 11) |
| N3 | `s005_n3_no_media_files_in_repository`; every test makes its media with FFmpeg in a temporary folder | Pass 2026-12-14 (Windows 11) |

Run with `cargo test -p mediapp-engine -p mediapp-ffmpeg -p
mediapp-workflow -p mediapp --locked` (every S003 and S004 test unchanged
and passing; the FFmpeg tests ran five times in a row without a failure),
`node scripts/check-specs.mjs`, `node scripts/inventory.mjs --check`,
`cargo fmt --all` and
`cargo clippy --workspace --all-targets --locked -- -D warnings`.

Not verified: the macOS and Linux code (`statvfs` for free space, `PATH`
search, the encoder check) and the runs of these tests there, which cannot
be built here; the first CI run on those systems is the check. "No window"
(R9) has no test of its own: FFmpeg is started through the S003 helper,
which sets the no-window flag in the same call as the priority that
`s005_r9_runs_below_normal_priority` reads, and a window cannot be told
apart from a test run in a console. The real-app tests (`tests/app/`) and
`npm test` were not run.

Windows only, by design: the pinned build (R1, R2, R3 hashes, R9 priority
and the "reaped" evidence of R7, which relies on Windows refusing to delete
an open file) is checked on Windows 11 only. On macOS and Linux the FFmpeg
found on the computer is used (N2); CI sets `MEDIAPP_REQUIRE_FFMPEG=1` there,
so a missing FFmpeg fails the FFmpeg tests instead of skipping them, but
those runs have not happened yet.

## Batch review

Reviewed 2026-12-14 by Claude Sonnet 5.5, which reported low reasoning
effort (AGENTS.md assigns high to an adversarial review; this one was not
raised). Fixes made by Claude Sonnet 5.5, tests first. Rerun on Windows 11:
`cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D
warnings`, `cargo test -p mediapp-engine -p mediapp-ffmpeg -p
mediapp-workflow --locked`, `npx vitest run --project node tests/config
tests/scripts`, `node scripts/check-specs.mjs`. `npm test` and `tests/app`
were not run.

- **F1** (should fix): `scripts/ffmpeg.mjs --copy DIR` deleted the whole
  target folder. Fixed: it removes only the listed files it is about to
  write, and refuses an empty target, a drive root, the repository or a
  folder that holds it, a target that is not a folder, and a folder that
  holds any other file. Test: `s005_r2_copy_deletes_only_what_it_writes`.
- **F2** (should fix, needed the owners' reading of R10): the inventory
  lacked the address of the build scripts that R10 asks for. Fixed:
  `build_scripts` is an optional binary field of the inventory (listed when
  `binaries.toml` records it), `third_party/inventory.json` is regenerated,
  and `s005_r10_inventory_lists_ffmpeg` asserts it; the S001 inventory
  tests pass unchanged.
- **F4** (should fix): only `ffmpeg.exe` and `ffprobe.exe` were hashed at
  start; the DLLs, which hold the code that runs, were not. Fixed: every
  file listed for ffmpeg in `binaries.toml` is hashed on the background
  check (about 90 MB). Tests: `s005_r3_every_pinned_file_is_hashed`,
  `s005_r3_changed_library_is_unavailable`.
- **F6** (nit): `s005_r1_this_app_finds_ffmpeg_beside_the_executable` now
  builds the release layout (a copy of the test program with an `ffmpeg`
  folder beside it) and runs the copy, which searches with
  `Search::this_app()`. CI sets `MEDIAPP_REQUIRE_FFMPEG=1` on Linux and
  macOS (the test job and the offline job), and `engine()` in the tests
  fails instead of skipping when it is set. Windows-only status is kept
  explicit above. Not done: a real-app test of a release build (needs
  `npm run build`).
- **F3** and **F5** concern spec 004 and are in its tasks.md; the FFmpeg
  engine now reads `Output::part()`.

## After D-045

- Every output format names its encoders (libx264, aac, libvorbis,
  libvpx-vp9, libopus, gif, libwebp_anim, png, mjpeg), the ones FFmpeg
  picks by default, so an encoder no spec needs is never used. Test:
  `s005_r5_every_format_names_its_encoders`. A system FFmpeg on macOS and
  Linux must offer each of them, or the engine is unavailable.

## After D-047 (FFmpeg 9.1, done as spec 010's T0)

- The pinned build moved from BtbN's `n8.1.4-24-ge1b5b997de` to
  `n9.1-34-g0cad0744d7` (`ffmpeg-n9.1-34-g0cad0744d7-win64-gpl-shared-9.1.zip`
  of the same `autobuild-2026-12-14-12-45` release, same build scripts),
  the first line that decodes animated WebP. Every library's major version
  changed (avcodec, avformat and avdevice 63, avutil 61, avfilter 12,
  swscale 10, swresample 7); `binaries.toml`, the inventory and the names
  in the tests changed with them. The build flags add `--enable-libcurl`
  and drop `--enable-libshaderc`; the licence stays GPL-3.0-or-later.
- `MediaInfo::kind()` reads the container `webp_anim` (FFmpeg 9's reader
  of animated WebP) as an animation. Tests: `s005_r4_input_kinds` (now
  with `webp_anim` and `webp_pipe`) and
  `s005_r5_animated_webp_is_an_animation` (an animated WebP made with
  `libwebp_anim` probes as `webp_anim`, ten frames decoded, and converts
  to GIF and MP4 with all ten frames; skipped, naming why, where a system
  FFmpeg on macOS or Linux has no `webp_anim` decoder).
- No argument list or progress parsing needed a change: every S005 test
  passed on 9.1 unchanged, on 2026-12-14 (Windows 11), with `cargo test
  -p mediapp-engine -p mediapp-ffmpeg -p mediapp-workflow --locked`.

## After the R4 amendment (spec 010's T2)

- S005-R4 now also says whether a picture stream has more than one frame
  (D-046). `media.probe` runs ffprobe a second time when the file has a
  picture stream that is not an attached cover: `-select_streams V
  -count_frames -read_intervals %+#2 -show_entries
  stream=index,nb_read_frames`, with the same local-file options as the
  first run. Each such stream's `StreamInfo` gains `several_frames`
  (written to the JSON only when true). A picture stream that decodes no
  frame fails the probe with "file cannot be read" (R8).
  `MediaInfo::kind()` and the conversion table are unchanged.
- Tests: `s005_r4_reports_more_than_one_frame` (one- and ten-frame GIF,
  one-frame MP4, MP4 and MKV with sound, PNG, JPG, still WebP, APNG, MP3
  with a cover), `s005_r4_frame_count_selects_pictures_only` (the second
  run's arguments and answer) and `s005_r4_undecodable_picture_cannot_be_read`
  (a PNG cut after its header). Every S005 test passed with the second run
  on 2026-12-14 (Windows 11, FFmpeg 9.1), `s005_n1_probe_under_one_second`
  included.
