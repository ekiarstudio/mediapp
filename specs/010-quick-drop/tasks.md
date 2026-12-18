# Spec 010 · Tasks

The plan was approved on 2026-12-14 (D-047), which answered Q1, Q5 and
Q6; Q2 to Q4 were answered by the spec amendment of 2026-12-14. Every task
is done in order in one batch, tests first, each ticked when verified, and
the batch is reported once at the end. The batch has one planned pause,
after T1, while the owners run its manual checks on the Windows machine. Test names start with the requirement
they cover. Only the tests of this spec and the tests it changes are run
per task; the real-app tests run once, in T17, before the pull request.

- [x] **T0** Move the pinned FFmpeg from n8.1.4 to BtbN's n9.1 GPL shared
  build (D-047, Q1)
  - Covers: R10 (animated WebP); S005-R1, R2, R3 on the new build
  - Tests first: `s005_r5_animated_webp_is_an_animation` (an animated WebP
    made with `libwebp_anim` probes as container `webp_anim`, is classed as
    an animation, and converts to GIF and MP4), and the pinned names in
    `s005_r3_changed_library_is_unavailable`,
    `s005_r3_version_compared_with_pinned` and `tests/config/ffmpeg.test.ts`.
  - Changes `third_party/binaries.toml` (asset
    `ffmpeg-n9.1-34-g0cad0744d7-win64-gpl-shared-9.1.zip` of the
    `autobuild-2026-12-14-12-45` release, its SHA-256, every file and its
    SHA-256, version, source, build flags), regenerates
    `third_party/inventory.json`, fetches the new build with
    `node scripts/ffmpeg.mjs`, and adds `webp_anim` to the animation
    containers of `crates/ffmpeg/src/probe.rs`. Notes the move in S005's
    `tasks.md`.
  - Done when: every S005 crate test passes on 9.1 (`cargo test -p
    mediapp-engine -p mediapp-ffmpeg -p mediapp-workflow`), clippy, the
    config and script tests, the spec check and `npm run licenses` pass;
    each change S005 needed on 9.1 is reported.
  - Done 2026-12-14 (Windows 11): every listed check passed; no S005
    argument list or progress parsing needed a change on 9.1.
- [x] **T1** Experiments, throwaway and reverted; results written into the
  plan's risks
  - (a) Run by the owners on the Windows machine: Tauri drag events from
    Explorer, with a throwaway handler that logs them (the batch prepares
    it and says how to start it): order of `Enter`, `Over`, `Leave`,
    `Drop`; whether `Leave` follows a `Drop`; nothing arrives while a
    parented dialog is open.
  - (b) Run by the owners on the Windows machine, with a PowerShell script
    the batch prepares: UI Automation fills the system file dialog of a
    test window and presses Open.
  - (c) Run by the agent: 20 generated files read with two ffprobe runs
    each and a pool of `min(8, max(2, logical))`; the time from start to
    the last answer. Done 2026-12-14, recorded in the plan's risks (median
    373 ms with the pool of 8 on the studio machine).
  - The batch pauses here: it prepares (a) and (b), runs (c), reports, and
    waits for the owners' results before T2.
  - Done when: each result is recorded with the date and machine; if (b)
    fails or (c) is near one second, the owners have chosen what to do.
  - Done 2026-12-14, all three on the studio machine (SKYE-TOWER, Windows
    11 Pro 10.0.26300), recorded in the plan's risks. (a) From the
    logger's own log: `Enter`, `Over` many times, then `Drop` or `Leave`;
    no `Leave` after a `Drop`; Escape and leaving without dropping give
    `Leave`; entering again gives a new `Enter`; while a parented file or
    folder dialog was open no drag event arrived, only focus changes. Not
    verified: one drop of several files and a folder together (every
    recorded drop carried one path); left to the manual pass (T18). (b) 0
    of 20 runs: each timed out waiting for the Open dialog. The owners
    chose: the real-app tests add files through a command built only into
    test builds (`quick_drop_test_add`, behind the `test-steps` feature of
    the `mediapp` crate, which no release build turns on), and the real
    "Choose files" button with the system dialog is checked by hand once
    before the pull request (T18). The throwaway logger and script stayed
    outside the repository.
- [x] **T2** S005-R4 amendment: frame count in the probe
  - Covers: S005-R4, R10 (part)
  - Tests first: `s005_r4_reports_more_than_one_frame` (one- and
    many-frame GIF, one-frame MP4, MP4 and MKV with sound, PNG, JPG, still
    WebP, APNG, MP3 with a cover), `s005_r4_frame_count_selects_pictures_only`
    (the second run's arguments: `-select_streams V -count_frames
    -read_intervals %+#2`, local-file options), and
    `s005_r4_undecodable_picture_cannot_be_read` (a cut file whose picture
    decodes no frame on 9.1; an animated WebP is an animation, Q1).
  - Writes the plan's wording into S005-R4 and its changelog line; notes
    the change in S005's `tasks.md`.
  - Done when: these tests and every S005 test pass (`cargo test -p
    mediapp-ffmpeg`), `s005_n1_probe_under_one_second` included.
  - Done 2026-12-14 (Windows 11, FFmpeg 9.1): the three tests and every
    S005 test passed. The cut file is a PNG cut after 120 bytes: ffprobe
    names its PNG stream and decodes no frame of it.
- [x] **T3** Reading outside the queue, and reason codes
  - Covers: R11, R12 (part), R14 (part), R20 (part); S003-R28 and S005-R3
    as confirmed (Q5, Q6, D-047)
  - Tests first: `s010_r11_reading_context_reserves_nothing` (reserve,
    output and scratch refuse), `s010_r12_stop_ends_reading_programs_within_one_second`
    (a test program through `StepContext::outside_queue`), and
    `s010_r14_unavailable_reason_has_a_code` (each FFmpeg check failure,
    `checking`, and the registry's `no-engine` give their code).
  - Adds `StepContext::outside_queue() -> (StepContext, Stop)` and the
    `code` of `Unavailable`; writes the confirmed wording and changelog
    lines into S003-R28 and S005-R3.
  - Done when: these and the S003, S004 and S005 tests pass.
  - Done 2026-12-14 (Windows 11): the three tests and every test of
    `mediapp-engine`, `mediapp-ffmpeg` and `mediapp-workflow` passed. The
    first two are in `crates/engine/tests/outside.rs`; the third is a unit
    test of `crates/ffmpeg/src/lib.rs`, which reaches the check's coded
    functions, and skips its other-version and other parts, naming why,
    where no FFmpeg is found. The code is `UnavailableCode` beside
    `Unavailable` in `mediapp-workflow`; `locate` and `check` keep their
    text errors for S005's tests, through coded twins the engine uses.
- [x] **T4** Taking files
  - Covers: R6, R7, R8, R9
  - Tests first: `s010_r6_files_and_first_level_of_folders`,
    `s010_r6_subfolders_not_entered`, `s010_r7_same_file_taken_once`,
    `s010_r7_links_used_as_given`, `s010_r8_hidden_and_system_files_left_out`,
    `s010_r8_hidden_file_dropped_alone_is_taken`,
    `s010_r9_unlistable_folder_is_one_unreadable_file`, and the edge case of
    a folder with only subfolders (`noFileFound`).
  - Puts the hidden-file rule and the comparison key in
    `src-tauri/src/quick_drop/platform.rs`; `taking.rs` has no `cfg`.
  - Done when: they pass on Windows, each declared on every system and
    skipping itself, naming why, where it cannot set up its case.
  - Done 2026-12-14 (Windows 11): all seven passed (the folder-only edge
    case is part of `s010_r6_subfolders_not_entered`). On this machine
    the file-link part of `s010_r7_links_used_as_given` skipped itself,
    naming why (a symbolic link needs a privilege the user lacks); its
    folder-link part ran with a junction. `s010_r9_…` ran with an
    `icacls` deny of listing.
- [x] **T5** Kinds, own format and cards
  - Covers: R10, R16, R17, R18, R20 (cards)
  - Tests first: `s010_r10_kind_from_content` (a one-frame picture with
    sound is a video), `s010_r16_one_card_per_format_with_counts`,
    `s010_r16_mp4_gives_seven_png_gives_two`,
    `s010_r16_cards_never_offer_what_convert_refuses`,
    `s010_r17_no_card_for_own_format` (extension and family: `.m4a`,
    `.m4v`, `.3gp` and no extension keep MP4, `.mka` keeps MKV, a PNG named
    `.jpg` keeps PNG and JPG),
    `s010_r18_files_without_card_listed_with_reason`,
    `s010_r20_unavailable_engine_card_not_started` (the card part).
  - Done when: they pass; the functions are pure and take `MediaInfo` and
    the path.
  - Done 2026-12-14 (Windows 11): all seven passed, in
    `src-tauri/src/quick_drop/cards.rs`.
- [x] **T6** Reading pool
  - Covers: R10 (with FFmpeg), R11, R12, R13, R14, R15, R16 (waiting for
    every file)
  - Tests first: `s010_r10_kinds_of_generated_media`,
    `s010_r11_reading_is_not_a_queue_job`,
    `s010_r11_reading_does_not_count_for_close`,
    `s010_r12_counter_rises_to_total`,
    `s010_r12_stop_drops_unread_files_and_keeps_read_ones`,
    `s010_r13_file_not_read_in_time_cannot_be_read`,
    `s010_r13_timeout_is_ten_seconds`,
    `s010_r13_hung_open_frees_its_place`,
    `s010_r14_unavailable_reading_reported_not_unusable`,
    `s010_r14_reading_waits_for_engine_check`,
    `s010_r14_reading_starts_when_engine_becomes_ready`,
    `s010_r15_clear_while_reading_touches_no_file`,
    `s010_r15_late_answers_after_clear_ignored`,
    `s010_r16_cards_wait_for_every_file`.
  - A test engine registered for `media.probe` answers, waits, hangs or
    reports `checking` as told, and an injected opener blocks for chosen
    paths, so only `s010_r10_kinds_of_generated_media` needs FFmpeg.
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): all fourteen passed, in
    `src-tauri/src/quick_drop/reading.rs`, the core in `mod.rs` and the
    test engines in `test_support.rs`; the FFmpeg test ran with the pinned
    FFmpeg 9.1, animated WebP included. Run four times in a row with no
    failure.
- [x] **T7** Batches, slots, pick, cancel, retry, summaries
  - Covers: R19, R20 (pick), R21, R27, R28, R31, R32, R33, R34, R35
  - Tests first, with the `test-steps` engines and a test engine for
    `media.convert`: `s010_r19_pick_starts_one_batch_and_empties_waiting`,
    `s010_r19_pick_refused_while_reading_or_changed`,
    `s010_r20_pick_checks_the_engine_again`,
    `s010_r21_refused_submission_keeps_waiting_and_cards`,
    `s010_r27_ended_of_total`, `s010_r28_cancel_job_batch_and_everything`
    (a queue batch, a single file and a retried slot),
    `s010_r31_retry_replaces_the_slot`,
    `s010_r31_retry_only_the_current_failed_job`,
    `s010_r32_summary_counts_retry_in_place`,
    `s010_r33_batches_kept_for_the_session`,
    `s010_r34_clear_ended_touches_no_file`,
    `s010_r35_more_batches_while_others_run`.
  - Registers and reconciles new jobs under the Quick Drop lock (plan,
    "Pick" and "Following the queue").
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): all twelve passed, in
    `src-tauri/src/quick_drop/batches.rs`, with a test engine for
    `media.probe` and one for `media.convert` (`test_support.rs`) in place
    of the `test-steps` engines, whose steps do not run `media.convert`.
    The R21 refusal is a `media.convert` engine whose `format` setting
    does not accept WebP, which the queue refuses when it checks the
    workflow.
- [x] **T8** The destination question in the core
  - Covers: R22, R23, R24, R25
  - Tests first: `s010_r22_cannot_write_asks_once_per_batch`,
    `s010_r22_failure_before_pick_returns_is_seen`,
    `s010_r23_destination_retries_failed_jobs`,
    `s010_r23_later_failures_retried_without_asking`,
    `s010_r23_destination_kept_after_a_retry_fails_again`,
    `s010_r23_writable_jobs_stay_beside_source` (an unwritable folder by
    `icacls`, as S004-R7's test), `s010_r24_declined_never_asks_again`,
    `s010_r24_failing_again_with_destination_stays_failed`,
    `s010_r25_one_question_at_a_time`,
    `s010_r25_answer_for_another_batch_ignored`. The folder picker is
    injected.
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): all ten passed, in `batches.rs`; the
    R23 unwritable folder was made with `icacls` and was not skipped.
- [x] **T9** Core wiring: plugins, drag events, commands, Channel, open and
  show
  - Covers: R2, R3, R5, R29, R30, N2, N6 (core parts)
  - Raises the workspace `rust-version` in `Cargo.toml` from 1.92 to 1.94,
    which `tauri-plugin-dialog` 2.9.0 needs (the pinned toolchain is
    1.100.1).
  - Adds `tauri-plugin-dialog` 2.9.0 and `tauri-plugin-opener` 2.7.3,
    registered and used from Rust only, no capability file; the commands
    and notices of the plan; the drag handling in `on_window_event`; the
    "Show in folder" fallback of N6; and, for the real-app tests (T1 (b),
    owners' choice), the command `quick_drop_test_add`, which takes the
    paths it is given as a drop does, compiled only with the `mediapp`
    crate's `test-steps` feature (and in its unit tests), never in a
    release build.
  - Tests first: `s010_r2_choose_files_takes_the_picked_files`,
    `s010_r3_drag_enter_sent_when_no_question`,
    `s010_r5_drop_refused_while_a_question_is_open`,
    `s010_r29_open_and_show_use_the_result`,
    `s010_r30_missing_result_is_file_not_found`,
    `s010_n6_show_falls_back_to_opening_the_folder` (picker and opener
    injected), and
    `s010_n2_taking_answers_at_once_and_notices_are_coalesced`.
  - Runs `npm run licenses`; commits the regenerated
    `third_party/inventory.json` with the batch.
  - Done when: the tests pass, `cargo clippy --workspace --all-targets
    --locked -- -D warnings` passes, and the licence check passes or its
    failure is taken to the owners.
  - Done 2026-12-14 (Windows 11): the seven tests passed, in
    `src-tauri/src/quick_drop/mod.rs`; the wiring is in
    `src-tauri/src/lib.rs`. `cargo clippy --workspace --all-targets
    --locked -- -D warnings` passed, and again for `mediapp` with
    `--features test-steps`. `npm run licenses` passed (421 crates, 151 npm
    packages, 1 binary); the regenerated `third_party/inventory.json` is
    left for the owners to commit with the batch. The real window (drag
    events, the system pickers, the opener) is not exercised here: that is
    T17 and T18.
- [x] **T10** Interface groundwork and the S002 amendments
  - Covers: R1, N3, N5 (part); S002-R2, R3, R16
  - Writes the plan's wording into S002-R2 and R3, marks S002-R16
    `(removed 2026-12-14)`, adds S002's changelog line.
  - Tests first: `s010_r1_quick_drop_entry_in_make`,
    `s010_r1_opens_on_quick_drop`, `s010_n3_quick_drop_watched_before_ready`;
    deletes `s002_r16_opens_on_settings`; updates
    `s002_r2_only_available_entries_show`,
    `s002_r18_focus_starts_on_current_entry`,
    `s002_r29_controls_have_names_and_states`, `s002_r13_…`,
    `s002_r15_…`, `s002_r19_…` and `s002_r27_tab_order_follows_layout` in
    `tests/interface/shell.test.ts` as the plan lists.
  - Adds: `entries.ts` changes, the mocked commands in
    `tests/interface/core.ts`, the text keys in both languages (reason
    codes included), number formatting, the new design values with their
    pairs, the empty `QuickDrop.svelte` and `Announcer.svelte`.
  - Done when: every interface test passes (`npx vitest run --project
    interface`), the design and config tests pass (`npx vitest run
    tests/config`, which holds `s002_r34_…` and `s002_n1_…`), `s002_r11_…`
    passes, and `node scripts/check-specs.mjs` passes.
  - Done 2026-12-14 (Windows 11): `npx vitest run --project interface`
    (71 tests, 6 files), `npx vitest run --project node tests/config`
    (32 tests, `s002_r34_…` and `s002_n1_…` included with the new colour
    pairs), `s002_r11_…`, `svelte-check`, Prettier and the spec check
    passed. S002-R2, R3 and R16 are amended with their changelog line;
    `s002_r16_opens_on_settings` is deleted. `tests/app/shell.test.ts`:
    `s002_r30_…` now checks Quick Drop, then Settings by its entry, then
    Quick Drop again; not run (no window, by order). Its extension with
    cards and a batch, and `s002_r32_r33_…` on Quick Drop, are T17.
- [x] **T11** The screen: drop place, reading, cards, files without a card
  - Covers: R2, R12, R14, R15, R16, R18, R19, R20, R21 (interface parts)
  - Tests first: `s010_r2_whole_screen_is_the_drop_place_with_text_and_button`,
    `s010_r12_counter_and_stop_shown`, `s010_r14_reason_in_place_of_cards`,
    `s010_r15_clear_is_always_there`, `s010_r16_card_says_how_many`,
    `s010_r18_list_with_reasons`, `s010_r19_card_click_picks` (the pick
    sends the cards' revision; a `reading` or `changed` refusal keeps the
    current cards), `s010_r20_unavailable_card_reachable_with_reason`,
    `s010_r21_refusal_shown`, in both languages.
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): all nine passed, in both languages, in
    `tests/interface/quick-drop.test.ts`; the screen is
    `src/screens/QuickDrop.svelte`.
- [x] **T12** Drag over the window, in the interface
  - Covers: R3, R4, R5 (interface parts)
  - Tests first: `s010_r3_drag_brings_quick_drop_and_keeps_focus`,
    `s010_r4_leave_without_drop_restores_screen`,
    `s010_r5_drag_ignored_while_a_dialog_is_open`.
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): the three passed, plus
    `s010_r3_drag_over_quick_drop_only_marks_it_ready` and
    `s010_r5_drop_that_arrives_after_a_question_opened_is_refused`. The
    drag layer is derived from the state (a drag is on and the screen is not
    Quick Drop), so a leave removes it without any other bookkeeping.
- [x] **T13** The batch list
  - Covers: R26 to R35, R37 (interface parts)
  - Tests first: `s010_r26_folder_shown_when_names_clash`,
    `s010_r26_job_shows_state_and_progress`, `s010_r27_ended_of_total`,
    `s010_r28_cancel_job_batch_and_everything`,
    `s010_r29_open_and_show_use_the_result`,
    `s010_r30_missing_result_is_file_not_found`,
    `s010_r31_failure_reason_in_language_and_retry`,
    `s010_r32_summary_counts_retry_in_place`,
    `s010_r33_batches_kept_for_the_session`,
    `s010_r34_clear_ended_touches_no_file`,
    `s010_r35_more_batches_while_others_run`,
    `s010_r37_focus_moves_to_new_batch` (interface versions, in
    `tests/interface/quick-drop.test.ts`).
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): all twelve passed, in both languages
    where they show a text; the batch is `src/quickdrop/BatchSection.svelte`
    and the state mirror `src/quickdrop/state.svelte.ts`.
- [x] **T14** The destination question in the interface
  - Covers: R22, R24, R25 (interface parts), R5 (with the dialog open)
  - Tests first: `s010_r22_question_names_the_folder`,
    `s010_r24_escape_declines`, `s010_r25_next_question_after_answer`;
    focus starts on "Choose a folder…" and returns where it was.
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): the three passed, in both languages;
    `src/quickdrop/DestinationQuestion.svelte`.
- [x] **T15** Announcements and keyboard
  - Covers: R36, N4
  - Tests first: `s010_r36_announces_without_moving_focus`,
    `s010_n4_every_control_named_in_both_languages`,
    `s010_n4_tab_order_follows_layout`.
  - Done when: they pass.
  - Done 2026-12-14 (Windows 11): the three passed, in both languages;
    `src/shell/Announcer.svelte`. Failure announcements are timed with fake
    timers; the real Narrator pass is T18.
- [x] **T16** Performance
  - Covers: N1, N3
  - Tests: `s010_n1_cards_for_20_files_within_one_second` (FFmpeg; the
    spec's value locally, a wider CI bound in one place),
    `s010_n3_ffmpeg_check_time_recorded`.
  - Done when: N1 passes on this machine and the times are recorded below;
    the reference-machine measurement stays for before a public release.
  - Done 2026-12-14 (Windows 11, the studio machine: AMD Ryzen 9 5900X,
    24 logical processors, NVMe SSD; a debug build of the app's tests, the
    pinned FFmpeg 9.1, below normal priority). Both tests are in
    `src-tauri/src/quick_drop/reading.rs`; the limit is the constant
    `N1_LIMIT_MS` (1000), widened by `bound` on CI as the other tests are.
    - N1: 20 generated files (7 MP4 1280x720 5 s with sound, 7 PNG
      1920x1080, 6 GIF 480x270 2 s), the default pool (8 here), from the
      drop to the notice that carries the cards: 552, 529 and 555 ms in
      three runs (8 cards each). It passed.
    - A first set of runs failed (1.2 to 3.2 s) while a game
      (SilverPalaceClient) kept the processor at 97 to 100%: a bare
      ffprobe run took 450 to 750 ms instead of about 50 ms. Those times
      measure the load, not the code. The test needs a machine that is not
      busy; do not read a failure under load as a break in N1.
    - N3: the FFmpeg check (S005-R3), from `FfmpegEngine::start` to the
      end of the check, took 4.7, 4.7 and 4.4 s in the test build. It runs
      in the background and does not hold the screen: the screen is ready
      for a drop at once and a drop waits for the check (R14), which is
      what the 2 s of N3 does not cover. The time to the first window and
      to Quick Drop being ready (S001-N3's job, with the `app_ready`
      mark) is T17's; not measured here because it needs the app's
      window.
    - Not measured: the reference machine (S001-N2), the release build,
      N2 with a 5,000-file folder, N3 in the real app. They stay for T17
      and before a public release.
- [x] **T17** Real app, once before the pull request (Windows)
  - Covers: S003-R25, R26 with a real conversion; R16, R19 and the "Done
    when"; N5 at 200%; N6 on Windows
  - Adds `tests/app/quick-drop.test.ts`. Files are added through the
    test-only command `quick_drop_test_add`, called over the browser's
    debugging protocol, not through the system's file dialog (T1 (b): UI
    Automation never found the dialog, 0 of 20; the owners' choice). The
    tests that need it run a test build made by the test itself in its own
    target folder (`cargo build --release --locked -p mediapp --features
    test-steps,tauri/custom-protocol --target-dir <own folder>`, as
    `s002_r17_…` builds its own), with FFmpeg copied beside it; the
    shipped `npm run build` never turns the feature on. The build, the
    FFmpeg copy (`node scripts/ffmpeg.mjs --copy`, skipped when the copy is
    already whole) and the generated media (the pinned FFmpeg, in a
    temporary folder per test) are in `tests/app/test-build.ts`; the
    debugging-protocol helpers, now shared with `shell.test.ts`, in
    `tests/app/page.ts`. Every app starts through `startWithOwnData`, so it
    opens on the test screen. Tests:
    `s003_r26_quit_cancels_a_real_conversion` (a 60-second 1080p video to
    WebM: the question names one job, "Cancel and quit" exits within 3 s,
    no FFmpeg process of the app is left, nothing but the source is in the
    folder and its hash is unchanged) and its "Keep working" run
    `s003_r26_keep_working_lets_a_real_conversion_finish` (an 8-second 720p
    video, so it ends within the test: the app stays, the progress goes on,
    the WebM appears next to the source, and the window then closes without
    asking), and `s010_r16_real_app_mp4_and_png_cards_and_results` (an MP4
    shows seven cards, a PNG JPG and WebP; MOV and JPG results next to the
    sources). `s002_r30_spanish_at_200_percent_fits` and
    `s002_r32_r33_motion_and_contrast_rules_apply` are extended to Quick
    Drop with seven cards beside a batch with a running WebM job (the cards'
    counts, the cards' and the batch's borders in a contrast theme, nothing
    moving with reduced motion, the focus mark on a card). The release
    takes files only from a drop or the system's dialog, which a test
    cannot give, so these two tests now run the test build, whose interface
    is the release's own. `s003_r30_release_knows_no_test_steps` in
    `tests/app/release.test.ts` now also checks that the release executable
    holds `quick_drop_pick` and not `quick_drop_test_add`; the test build is
    checked to hold that name.
  - Runs `npm test` once (release build with FFmpeg beside it), then
    `npm run check`.
  - Done when: they pass, or each failure is reported with its output.
  - Done 2026-12-14 (Windows 11, windows on the secondary screen): npm test
    gave 217 passed, 2 failed, 1 skipped (s002_r19 runs on CI only while a
    second screen is in use). The two failures were fixed: the Quick Drop
    job row and card grid had a minimum wider than the column at 200% text
    (product), and showCardsAndBatch waited on the first drop's cards
    (test). Both then passed three runs of their own. The copy of FFmpeg
    beside the release build now replaces an earlier pinned build's files
    (test s005_r2_copy_deletes_only_what_it_writes).
- [ ] **T18** Manual pass and validation
  - The plan's manual pass, run by the owners on the Windows machine and
    recorded below with date, machine and result. It includes, from T1:
    the real "Choose files" button with the system's file dialog, once
    (several files chosen, then a cancelled dialog that adds nothing); one
    drop of several files and a folder together from Explorer (T1 (a)
    recorded only single-path drops).
  - Fills the validation table; sets the status of S010 to Implemented only
    after the owners accept it.

## Deviations

Recorded 2026-12-14, while implementing T6 to T9.

- T7 and T8 test with their own test engines for `media.probe` and
  `media.convert` (`src-tauri/src/quick_drop/test_support.rs`), not the
  `test-steps` engines, which have no `media.convert`. The convert test
  engine gets its output through the engine's own output rules
  (`StepContext::output` and `finish`), so S004 naming and its
  unwritable-folder failure are the real ones.
- A refusal of the queue at pick (R21) answers the code `refused` with the
  queue's English text for the log; when the queue's refusal is that no
  engine is available, the code is the engine's reason code, asked again
  from the registry. The plan said "the queue's code"; the queue has no
  codes of its own.
- `quick_drop_retry` answers the slot as it is after the call (as the plan
  says for ignored calls), and `quick_drop_clear_ended` answers the ids of
  the batches it forgot. A batch as the interface gets it also carries
  `ended` and `total` (R27), so the interface need not count.
- Stop (R12) also raises the generation, as Clear does: the listing of a
  folder still being taken when Stop is pressed is then dropped too, so no
  file starts being read after Stop.
- A refusal that is not the queue's carries the codes `reading`,
  `changed` (also for a format no card offers, or a card that applies to
  no waiting file), the engine's reason code, `noResult` (open or show of
  a job that is not a done job of Quick Drop) and `notFound` (R30).
- Interface (T10 to T15): a drop that arrives after a question opened is
  refused (the page resets the drag and does not show the screen), and the
  start-up focus on the current entry is skipped when a dialog is already
  open, because the page behind a modal dialog is inert. The tests of T11
  to T15 are all in `tests/interface/quick-drop.test.ts`, not one file per
  task. The core mock in `tests/interface/core.ts` answers the Quick Drop
  commands with defaults and lets a test give its own answer or refusal.
- Interface review (F3): the plan placed one live region outside both
  dialogs. A modal dialog makes the page behind it inert, and WebView2 may
  leave inert nodes out of the accessibility tree, so the interface now has
  that region (two, taking turns) on the page and a copy inside each open
  question (`CloseQuestion`, `DestinationQuestion`). A region starts silent,
  so a question does not repeat what was said before it opened. What was said
  while a question was open is said again, in one announcement, when it
  closes. Narrator in T18 decides whether this is enough.

## Validation

Filled in after the last task. One row per requirement in the spec; the
tests are the ones the plan names.

| Requirement | Test | Result |
|---|---|---|
| S010-R1 | `s010_r1_quick_drop_entry_in_make`, `s010_r1_opens_on_quick_drop` | not run |
| S010-R2 | `s010_r2_whole_screen_is_the_drop_place_with_text_and_button`, `s010_r2_choose_files_takes_the_picked_files` | not run |
| S010-R3 | `s010_r3_drag_enter_sent_when_no_question`, `s010_r3_drag_brings_quick_drop_and_keeps_focus`; manual drag from Explorer | not run |
| S010-R4 | `s010_r4_leave_without_drop_restores_screen`; manual | not run |
| S010-R5 | `s010_r5_drop_refused_while_a_question_is_open`, `s010_r5_drag_ignored_while_a_dialog_is_open`; manual | not run |
| S010-R6 | `s010_r6_files_and_first_level_of_folders`, `s010_r6_subfolders_not_entered` | not run |
| S010-R7 | `s010_r7_same_file_taken_once`, `s010_r7_links_used_as_given` | not run |
| S010-R8 | `s010_r8_hidden_and_system_files_left_out`, `s010_r8_hidden_file_dropped_alone_is_taken` | not run |
| S010-R9 | `s010_r9_unlistable_folder_is_one_unreadable_file` | not run |
| S010-R10 | `s010_r10_kind_from_content`, `s010_r10_kinds_of_generated_media`; `s005_r4_reports_more_than_one_frame`, `s005_r5_animated_webp_is_an_animation` | not run |
| S010-R11 | `s010_r11_reading_is_not_a_queue_job`, `s010_r11_reading_does_not_count_for_close`, `s010_r11_reading_context_reserves_nothing` | not run |
| S010-R12 | `s010_r12_counter_rises_to_total`, `s010_r12_stop_ends_reading_programs_within_one_second`, `s010_r12_stop_drops_unread_files_and_keeps_read_ones`, `s010_r12_counter_and_stop_shown` | not run |
| S010-R13 | `s010_r13_file_not_read_in_time_cannot_be_read`, `s010_r13_timeout_is_ten_seconds`, `s010_r13_hung_open_frees_its_place`; manual with cloud files not on the disk | not run |
| S010-R14 | `s010_r14_unavailable_reason_has_a_code`, `s010_r14_unavailable_reading_reported_not_unusable`, `s010_r14_reading_waits_for_engine_check`, `s010_r14_reading_starts_when_engine_becomes_ready`, `s010_r14_reason_in_place_of_cards` | not run |
| S010-R15 | `s010_r15_clear_while_reading_touches_no_file`, `s010_r15_late_answers_after_clear_ignored`, `s010_r15_clear_is_always_there` | not run |
| S010-R16 | `s010_r16_one_card_per_format_with_counts`, `s010_r16_mp4_gives_seven_png_gives_two`, `s010_r16_cards_never_offer_what_convert_refuses`, `s010_r16_cards_wait_for_every_file`, `s010_r16_card_says_how_many`, `s010_r16_real_app_mp4_and_png_cards_and_results` | not run |
| S010-R17 | `s010_r17_no_card_for_own_format` | not run |
| S010-R18 | `s010_r18_files_without_card_listed_with_reason`, `s010_r18_list_with_reasons` | not run |
| S010-R19 | `s010_r19_pick_starts_one_batch_and_empties_waiting`, `s010_r19_pick_refused_while_reading_or_changed`, `s010_r19_card_click_picks` | not run |
| S010-R20 | `s010_r20_unavailable_engine_card_not_started`, `s010_r20_pick_checks_the_engine_again`, `s010_r20_unavailable_card_reachable_with_reason` | not run |
| S010-R21 | `s010_r21_refused_submission_keeps_waiting_and_cards`, `s010_r21_refusal_shown` | not run |
| S010-R22 | `s010_r22_cannot_write_asks_once_per_batch`, `s010_r22_failure_before_pick_returns_is_seen`, `s010_r22_question_names_the_folder` | not run |
| S010-R23 | `s010_r23_destination_retries_failed_jobs`, `s010_r23_later_failures_retried_without_asking`, `s010_r23_destination_kept_after_a_retry_fails_again`, `s010_r23_writable_jobs_stay_beside_source` | not run |
| S010-R24 | `s010_r24_declined_never_asks_again`, `s010_r24_failing_again_with_destination_stays_failed`, `s010_r24_escape_declines` | not run |
| S010-R25 | `s010_r25_one_question_at_a_time`, `s010_r25_answer_for_another_batch_ignored`, `s010_r25_next_question_after_answer` | not run |
| S010-R26 | `s010_r26_folder_shown_when_names_clash`, `s010_r26_job_shows_state_and_progress` | not run |
| S010-R27 | `s010_r27_ended_of_total` (core and interface) | not run |
| S010-R28 | `s010_r28_cancel_job_batch_and_everything` (core and interface) | not run |
| S010-R29 | `s010_r29_open_and_show_use_the_result`; manual with real apps | not run |
| S010-R30 | `s010_r30_missing_result_is_file_not_found` | not run |
| S010-R31 | `s010_r31_failure_reason_in_language_and_retry`, `s010_r31_retry_replaces_the_slot`, `s010_r31_retry_only_the_current_failed_job` | not run |
| S010-R32 | `s010_r32_summary_counts_retry_in_place` | not run |
| S010-R33 | `s010_r33_batches_kept_for_the_session` | not run |
| S010-R34 | `s010_r34_clear_ended_touches_no_file` | not run |
| S010-R35 | `s010_r35_more_batches_while_others_run` | not run |
| S010-R36 | `s010_r36_announces_without_moving_focus`; manual with Narrator | not run |
| S010-R37 | `s010_r37_focus_moves_to_new_batch` | not run |
| S010-N1 | `s010_n1_cards_for_20_files_within_one_second`; reference machine before release | not run |
| S010-N2 | `s010_n2_taking_answers_at_once_and_notices_are_coalesced`; manual, 5,000-file folder | not run |
| S010-N3 | `s010_n3_quick_drop_watched_before_ready`, `s010_n3_ffmpeg_check_time_recorded`; startup-time job (S001-N3) | not run |
| S010-N4 | `s010_n4_every_control_named_in_both_languages`, `s010_n4_tab_order_follows_layout`; manual with Narrator | not run |
| S010-N5 | `s002_r11_…`, `s002_r34_…`, `s002_n1_…`, real app `s002_r30_…` and `s002_r32_r33_…` on Quick Drop; manual four looks and contrast | not run |
| S010-N6 | `s010_n6_show_falls_back_to_opening_the_folder`; S010 Rust tests pass or skip with their reason in the macOS and Linux CI runs; Windows real-app tests and manual pass | not run |
| S002-R2, R3 (amended) | `s002_r2_only_available_entries_show`, `s002_r3_choosing_an_entry_marks_it_and_keeps_focus`, `s010_r3_drag_brings_quick_drop_and_keeps_focus` | not run |
| S002-R16 (removed) | none; `s002_r16_opens_on_settings` deleted | not run |
| S003-R28 (amended, Q5 confirmed) | `s010_r11_reading_context_reserves_nothing`, `s010_r12_stop_ends_reading_programs_within_one_second` | not run |
| S005-R3 (amended, Q6 confirmed) | `s010_r14_unavailable_reason_has_a_code` | not run |
| S005-R4 (amended) | `s005_r4_reports_more_than_one_frame`, `s005_r4_frame_count_selects_pictures_only` | not run |
| S003-R25, R26 (real app) | `s003_r26_quit_cancels_a_real_conversion` | not run |

**Spec met?** Not yet: nothing is built.

## Before calling the feature done

- [ ] Every requirement has a passing test that names its ID
- [ ] Works on Windows 11; the macOS and Linux runs of CI pass or skip
  with their reason (N6)
- [ ] Light and dark themes, both colours, Spanish and English, keyboard
  access and Narrator checked
- [ ] N1 and N3 measured and met; N2 checked with a 5,000-file folder
- [ ] `tauri-plugin-dialog` and `tauri-plugin-opener` recorded with their
  licences; `npm run licenses` passes; workspace `rust-version` is 1.94
- [ ] S002, S003 and S005 amendments written with their tests; spec status
  set to Implemented and its changelog updated

### Batch review: interface (F1 to F8)

Review by Claude Opus 5.5 (low effort, as it reported). Fixes by Claude
Sonnet 5.5 (effort not visible to the agent). Each fix has a test first or
with it, in `tests/interface/quick-drop.test.ts`.

- F1 (S010-R3, S002-R3): a drop moves the focus to the entry only when the
  screen that has the focus goes away; on Quick Drop it stays.
  `s010_r3_drop_on_quick_drop_keeps_focus`.
- F2 (R36): the live region is two regions that take turns, each
  announcement carries a serial, so the same text twice in a row still
  changes a region. `s010_r36_repeated_announcement_changes_the_region_again`.
- F3 (R36): see Deviations. `s010_r36_open_question_has_its_own_live_region_and_repeats_on_close`,
  `s010_r36_close_question_has_its_own_live_region`.
- F4 (N4): `src/quickdrop/focus.ts` watches the screen; when the pressed
  Cancel, Retry, Stop reading, Clear files or Clear ended goes away and the
  focus fell to the page, it moves to the job's next action, the batch,
  Clear files or Choose files. A focus the user moved is left alone.
  `s010_n4_focus_stays_on_the_screen_when_cancel_and_retry_swap`, `..._when_stop_and_clear_go`,
  `..._when_clear_ended_goes`, `s010_n4_focus_the_user_moved_is_not_taken_back`.
- F5 (R21): the refusal is reset when the waiting revision changes and when
  Clear files is pressed. `s010_r21_refusal_goes_when_the_files_change_or_are_cleared`.
- F6 (R37, S002-R3): a pending batch to focus is dropped when Quick Drop
  unmounts. `s010_r37_pending_focus_is_dropped_when_the_screen_goes_away`.
- F7 (R36): reading end is also said when the first notice already has
  reading false, with files or with no file found (it says the no-file
  text). `s010_r36_reading_end_is_said_when_the_first_notice_already_ended`.
- F8 (R31): the answer of `quick_drop_retry` is no longer applied; the
  core sends the slot on the channel. `s010_r31_retry_answer_does_not_undo_a_newer_notice`;
  `s010_r31_failure_reason_in_language_and_retry` now takes the new job
  from a notice.
- Not verified: WebView2 inert behaviour and Narrator (T18); the tests
  were not run red against the old code except F1 and F4, which fail
  without their fix.

### Batch review: core (F1 to F9)

Review by Claude Sonnet 5.5 (low effort, as it reported). Fixes by Claude
Opus 5.5 (low effort). Each fix has its test, named below.

- F1 (S005-R4, S010-R10): the frame count reads only the first packets,
  so in a video container (one `MediaInfo::kind` calls a video) a count of
  zero is unknown, not unreadable: the stream is taken as moving and the
  file is a video. A still picture or an animation reader (one whole frame
  per packet) that decodes no frame still cannot be read.
  `s005_r4_no_frame_from_the_start_of_a_video_is_unknown`,
  `s005_r4_video_cut_mid_gop_is_a_video` (a TS cut mid-GOP; fails without
  the fix, as the review showed).
- F2 (N6, R26): every path sent to the page (`SlotView` source, folder and
  result, `WithoutCard.path`, `Question.folder`) is written as lossy text.
  `s010_n6_paths_that_are_not_unicode_reach_the_page`,
  `s010_n6_snapshot_with_a_name_not_unicode_is_sent`.
- F3 (R14): a read that fails with "engine stopped" or "other" (the
  program did not start, or the engine has none; the probe calls every
  file problem "cannot read" or "not found") puts the file back to waiting
  and shows `readingUnavailable: "cannot-run"`; it stays shown until a file
  is read, and reading is tried again every `engine_retry`.
  `s010_r14_program_that_stops_or_does_not_start_is_not_unusable`.
- F4 (R12, R15): each take is listed on a thread of its own; the taker
  waits for it in turn (takes keep their order) and abandons it on Stop or
  Clear, so a listing that never ends blocks no later drop.
  `s010_r15_clear_frees_a_listing_that_hangs`.
- F5: a queued file adds a wake-up time only while the pool has a place
  (the engine's next ask) or when it is held past the cap of F6.
  `s010_r12_queued_files_wait_without_spinning` (fails without the fix:
  5 ms).
- F6 (R13): at most `MAX_ABANDONED` (32) reading threads abandoned at
  their timeout are kept. Past it no reader starts; each file left waits
  for one to return, and counts as "file cannot be read" once it has
  waited the 10 s timeout. Chosen over waiting without limit, which would
  never end the reading when the abandoned threads never return, and R13
  would not hold. `s010_r13_abandoned_readers_are_capped`,
  `s010_r13_held_file_starts_when_a_reader_returns`.
- F7 (R32, R36): a batch whose destination question is open or waiting
  its turn has no summary (neither in its view nor as `batchEnded`) and is
  not cleared as ended; the one summary comes once the question is
  answered and its retries end. `s010_r32_summary_waits_for_the_destination_question`;
  four older tests now wait for the jobs to end rather than the summary.
- F8 (R16, R19): `listings` counts takes not yet listed; `reading` stays
  true and a pick is refused with `reading` until they are.
  `s010_r16_cards_and_pick_wait_for_listing`.
- F9 (S003-R30, S010-R29): `tests/config/quick-drop.test.ts` checks that
  `npm run build` passes no feature and `test-steps` is not on by default,
  and that `src-tauri/capabilities` and inline capabilities do not exist.
  `s003_r30_release_build_has_no_test_steps`,
  `s010_r29_no_capability_opens_plugins_to_the_page`. The check of the
  built executable itself stays with T17.
- Not verified: the red run of the tests against the old code, except F1
  (by the review) and F5; macOS and Linux (the not-Unicode test uses a byte
  that is not UTF-8 there).
