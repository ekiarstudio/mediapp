# Spec 017 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S017-R1 | `s017_r1_join_cards_named`, `s017_r1_join_cards_need_two_images` | pass |
| S017-R2 | `s017_r2_join_card_asks_for_the_name_then_starts`, `s017_r2_main_button_starts_and_keyboard_reaches_everything`, `s017_r2_real_app_edits_a_video_and_joins_images` | pass |
| S017-R3 | `s017_r3_escape_and_cancel_keep_files_and_cards`, `s017_r3_form_closes_when_the_waiting_files_change` | pass |
| S017-R4 | `s017_r4_images_in_the_order_of_their_names` | pass |
| S017-R5 | `s017_r5_r6_r7_images_joined_into_one` | pass |
| S017-R6 | `s017_r5_r6_r7_images_joined_into_one`, `s017_r6_large_and_turned_first_image` | pass |
| S017-R7 | `s017_r5_r6_r7_images_joined_into_one`, `s017_r7_r9_join_is_one_job_named_by_the_user` | pass |
| S017-R8 | `s017_r8_unreadable_image_fails_the_run` | pass |
| S017-R9 | `s017_r7_r9_join_is_one_job_named_by_the_user`, `s017_r9_join_shows_progress_and_cancels` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
