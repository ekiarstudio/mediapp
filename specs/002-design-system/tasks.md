# Spec 002 · Tasks

The plan is Approved (2026-12-13, D-039). All tasks are done in order in
one batch, tests first for each, and each is ticked when verified (AGENTS.md).

Each task names the tests it adds (see the plan's test strategy). "Windows"
means the test runs on Windows and skips itself at run time elsewhere.

## Tasks

- [x] **T1** Three checks on the studio machine, before any code
  - Does: (a) an owner sets Windows text size to 150%; does the WebView2 page follow it? (b) does `navigator.languages` match the Windows display language? (c) do two animation frames arrive while the window is hidden? (a) needs an owner to change the setting; (b) and (c) use a throwaway page in the current app, not committed.
  - Done when: the results are written in the plan's risk table. If (a) or (b) fails, stop and bring the plan change to the owners before T2.
  - Result 2026-12-13: (a) skipped by the owners; (b) passed; (c) moved to T6. See the plan's risk table.
- [x] **T2** Font packages and the OFL-1.1 licence
  - Adds: OFL-1.1 to the shipped list in `licenses/allowed.json` and
    `deny.toml`; `@fontsource-variable/manrope` and `@fontsource/ibm-plex-mono`
    as dependencies; `@testing-library/user-event` as a dev dependency; the regenerated `third_party/inventory.json`.
  - Covers: D-038 (prepares R35)
  - Done when: `npm run licenses` passes and both fonts are in the inventory
    with OFL-1.1.
- [x] **T3** Shared values, looks and contrast
  - Adds: `src/design/tokens.ts`, `look.ts`, `base.css`, `fonts.ts`.
  - Tests: `s002_n1_declared_pairs_meet_aa`, `s002_r7_two_colours_in_both_themes`,
    `s002_r28_focus_mark_uses_shared_focus_colour`,
    `s002_r32_reduced_motion_removes_animation`,
    `s002_r33_contrast_themes_keep_borders_and_focus`,
    `s002_r34_screens_use_only_shared_values`, `s002_r30_sizes_are_relative`.
  - Covers: R7, R28, R30 (part), R32, R33, R34, N1, N4
  - Done when: the four looks pass the contrast test; any colour changed from
    the mockup is listed for the owners.
- [x] **T4** Words in two languages
  - Adds: `src/i18n/`.
  - Tests: `s002_r11_both_languages_have_the_same_texts`,
    `s002_r12_language_from_system`, `s002_r14_language_names_in_their_own_language`.
  - Covers: R11, R12, R14
  - Done when: the tests pass and type checking rejects a missing Spanish key.
- [x] **T5** Kept choices in the core
  - Adds: `src-tauri/src/settings.rs`, the `shell_state` and `save_choices`
    commands, `MEDIAPP_CONFIG_DIR`.
  - Tests: `s002_r19_each_choice_falls_back_alone`, `s002_r20_save_replaces_file_whole`,
    `s002_r20_choice_and_window_saves_keep_each_other`, `s002_r21_choices_kept_in_local_user_folder`; the real-app start helper sets a temporary `MEDIAPP_CONFIG_DIR` by default, before any real-app test runs again.
  - Covers: R8 (core part), R19, R20, R21
  - Done when: the Rust tests pass on Windows.
- [x] **T6** Window place, hidden start and title bar
  - Adds: `src-tauri/src/window_place.rs`, tracking and saving on close, the
    minimum size, `"visible": false`, `app_ready` showing the window,
    `set_title_bar_theme`, the 10-second safety net.
  - Tests: `s002_r22_first_place_is_centred_960_by_640`,
    `s002_r23_maximised_opens_at_normal_place_then_maximises`,
    `s002_r23_mixed_scale_screens_convert_size`,
    `s002_r24_unreachable_title_bar_centres`, `s002_r25_too_large_shrinks_to_screen`,
    `s002_r26_minimum_size_fits_small_screen`.
  - Covers: R10 (core part), R17 (core part), R22 to R26
  - Done when: the Rust tests pass and S001's real-app tests still pass.
  - Result 2026-12-14: T1 (c) checked here: the window starts hidden and the real-app tests see it shown only after the page is drawn, so the frames arrive (or the 50 ms timer covers them).
- [x] **T7** Sidebar, Settings and the frame
  - Adds: `src/shell/`, `src/screens/Settings.svelte`, the new `App.svelte`.
  - Tests: `s002_r1_entries_follow_s000_order`, `s002_r2_only_available_entries_show`,
    `s002_r3_choosing_an_entry_marks_it_and_keeps_focus`,
    `s002_r4_sidebar_shows_codename_version_and_mark`, `s002_r5_three_theme_choices`,
    `s002_r6_system_follows_colour_scheme`, `s002_r8_defaults_are_system_and_violet`,
    `s002_r9_change_applies_keeps_focus_and_saves`, `s002_r10_title_bar_follows_theme_choice`,
    `s002_r11_no_untranslated_text_on_screen`, `s002_r13_choice_applies_keeps_focus_and_saves`,
    `s002_r15_settings_has_appearance_and_language`, `s002_r16_opens_on_settings`,
    `s002_r17_ready_only_after_first_frame`, `s002_r18_focus_starts_on_current_entry`,
    `s002_r20_failed_save_keeps_choice_for_session`, `s002_r27_tab_order_follows_layout`,
    `s002_r29_controls_have_names_and_states`, `s002_r29_page_language_follows_choice`,
    `s002_r31_sidebar_has_no_resize_or_collapse`; S001's interface tests updated
    where the page changed, still naming S001-R1.
  - Covers: R1 to R6, R8, R9, R10, R11, R13, R15 to R18, R20, R27, R29, R31
  - Done when: `npm run check` and the interface tests pass.
- [x] **T8** Real-app tests and the font build check
  - Adds: `tests/app/shell.test.ts`, window helpers in `tests/app/windows.ts`.
  - Tests: `s002_r17_window_hidden_until_drawn`, `s002_r19_damaged_file_still_starts`,
    `s002_r23_window_restores_size_and_position`, `s002_r17_window_shown_when_ready_never_comes`, `s002_r30_spanish_at_200_percent_fits`
    `s002_r32_r33_motion_and_contrast_rules_apply`
    (Windows); `s002_r35_fonts_are_bundled` (build).
  - Covers: R17, R19, R23, R30, R35
  - Done when: `npm test` passes on the studio machine, three times in a row
    for the real-app tests, with nothing left running.
- [x] **T9** Self-check, screenshots and validation
  - Does: one adversarial review of the batch by a different model;
    screenshots of the four looks in both languages; the validation table;
    the manual pass list for the owners (Narrator, contrast theme, 200% text).
  - Done when: the table is filled in, with the manual pass marked for the
    owners.
  - Result 2026-12-14: one review of the batch by Claude Fable 5.2, 13
    findings; nine fixed with tests that were shown to fail on the old code,
    four brought to the owners, who settled them on 2026-12-14 (D-040 and a plan text correction). Screenshots taken; table and manual pass
    below.

## Validation

Filled in after the last task. One row per requirement in the spec.

| Requirement | Test | Result |
|---|---|---|
| R1 | `s002_r1_entries_follow_s000_order` | Pass 2026-12-14 |
| R2 | `s002_r2_only_available_entries_show` | Pass 2026-12-14 |
| R3 | `s002_r3_choosing_an_entry_marks_it_and_keeps_focus` | Pass 2026-12-14 |
| R4 | `s002_r4_sidebar_shows_codename_version_and_mark`; `s001_r1_*` still pass | Pass 2026-12-14 |
| R5 | `s002_r5_three_theme_choices` | Pass 2026-12-14 |
| R6 | `s002_r6_system_follows_colour_scheme` | Pass 2026-12-14 |
| R7 | `s002_r7_two_colours_in_both_themes` | Pass 2026-12-14 |
| R8 | `s002_r8_defaults_are_system_and_violet` | Pass 2026-12-14 |
| R9 | `s002_r9_change_applies_keeps_focus_and_saves` | Pass 2026-12-14 |
| R10 | `s002_r10_title_bar_follows_theme_choice` | Pass 2026-12-14; the real title bar is in the manual pass |
| R11 | `s002_r11_both_languages_have_the_same_texts`, `s002_r11_no_untranslated_text_on_screen` | Pass 2026-12-14 |
| R12 | `s002_r12_language_from_system`, `s002_r12_language_follows_system_until_chosen` | Pass 2026-12-14 |
| R13 | `s002_r13_choice_applies_keeps_focus_and_saves` | Pass 2026-12-14 |
| R14 | `s002_r14_language_names_in_their_own_language` | Pass 2026-12-14 |
| R15 | `s002_r15_settings_has_appearance_and_language` | Pass 2026-12-14 |
| R16 | `s002_r16_opens_on_settings` | Pass 2026-12-14 |
| R17 | `s002_r17_ready_only_after_first_frame`, `s002_r17_window_hidden_until_drawn`, `s002_r17_window_shown_when_ready_never_comes` | Pass 2026-12-14 |
| R18 | `s002_r18_focus_starts_on_current_entry` | Pass 2026-12-14 |
| R19 | `s002_r19_each_choice_falls_back_alone`, `s002_r19_unreadable_choices_start_with_defaults`, `s002_r19_damaged_file_still_starts` | Pass 2026-12-14 |
| R20 | `s002_r20_save_replaces_file_whole`, `s002_r20_choice_and_window_saves_keep_each_other`, `s002_r20_failed_save_keeps_choice_for_session` | Pass 2026-12-14 |
| R21 | `s002_r21_choices_kept_in_local_user_folder`, `s002_r21_override_replaces_the_folder` | Pass 2026-12-14 |
| R22 | `s002_r22_first_place_is_centred_960_by_640`, `s002_r22_first_window_fits_small_main_screen` | Pass 2026-12-14 |
| R23 | `s002_r23_maximised_opens_at_normal_place_then_maximises`, `s002_r23_mixed_scale_screens_convert_size`, three `s002_r23_restored_rectangle_*` tests, `s002_r23_window_restores_size_and_position` | Pass 2026-12-14; two screens with different scaling are in the manual pass |
| R24 | `s002_r24_unreachable_title_bar_centres` | Pass 2026-12-14 |
| R25 | `s002_r25_too_large_shrinks_to_screen` | Pass 2026-12-14 |
| R26 | `s002_r26_minimum_size_fits_small_screen` | Pass 2026-12-14 |
| R27 | `s002_r27_tab_order_follows_layout` | Pass 2026-12-14; order on the real screen is in the manual pass |
| R28 | `s002_r28_focus_mark_uses_shared_focus_colour`, `s002_r32_r33_motion_and_contrast_rules_apply` | Pass 2026-12-14 |
| R29 | `s002_r29_controls_have_names_and_states`, `s002_r29_page_language_follows_choice` | Pass 2026-12-14; Narrator is in the manual pass |
| R30 | `s002_r30_sizes_are_relative`, `s002_r30_spanish_at_200_percent_fits` | Pass 2026-12-14 with the page at 200%; the Windows text-size setting is unverified (T1 (a) skipped), in the manual pass |
| R31 | `s002_r31_sidebar_has_no_resize_or_collapse` | Pass 2026-12-14 |
| R32 | `s002_r32_reduced_motion_removes_animation`, `s002_r32_r33_motion_and_contrast_rules_apply` | Pass 2026-12-14 |
| R33 | `s002_r33_contrast_themes_keep_borders_and_focus`, `s002_r32_r33_motion_and_contrast_rules_apply` | Pass 2026-12-14 with emulated forced colours; a real contrast theme is in the manual pass |
| R34 | `s002_r34_screens_use_only_shared_values` | Pass 2026-12-14 |
| R35 | `s002_r35_fonts_are_bundled` | Pass 2026-12-14 |
| N1 | `s002_n1_declared_pairs_meet_aa`, `s002_n1_colour_samples_meet_aa` | Pass 2026-12-14 (tightest pair 3.12 to 1) |
| N2 | `s002_n2_look_and_language_change_is_quick` (rough, jsdom) | Pass 2026-12-14 as a rough check; the reference-machine measurement is due before a public release |
| N3 | Real-app tests on Windows 11; CI builds and tests on macOS and Linux | Windows pass 2026-12-14; macOS and Linux run in CI when pushed |
| N4 | Screenshots of the four looks in both languages | Manual: owners look at the screenshots |

## Manual pass for the owners

Not covered by the automatic checks; each needs a person at a Windows 11
machine.

- [ ] Narrator: the sidebar, the entry "Settings" as current, each radio
  group with its name, the version read as "Version 0.1.0", in both
  languages (R29).
- [ ] A contrast theme on: borders, the current entry and the focus mark
  visible (R33).
- [ ] Windows text size at 200% (Settings, Accessibility, Text size), app at
  its smallest window, in both languages: nothing cut or overlapping (R30;
  T1 (a) was skipped, so this setting has not been tried).
- [ ] The title bar follows Light, Dark and System, also when the system
  mode changes while the app is open (R10).
- [ ] Tab order on the real screen matches the layout (R27).
- [ ] Two screens with different scaling: move the window to the other
  screen, close, start again; same place and size (R23). Not available on
  the studio machine.

## Colours changed from the mockup

Part 2 of `docs/plan/combined.html` was the starting point (N1):

- Control borders, all four looks: the mockup's outlines had 1.1 to 1.6 to
  1; now violet-light #857f9f, violet-dark #7d78a6, orange-light #967d6b,
  orange-dark #8f7969.
- Orange accent and focus in the light theme: #ff6718 had 2.4 to 2.9 to 1
  on the light surfaces; now #c94c0c, with white text on it.
- The colour samples in Settings: the mockup's fixed #6246ea and #ff6718
  became each colour's accent in the theme in effect (D-040), checked by
  `s002_n1_colour_samples_meet_aa`.
