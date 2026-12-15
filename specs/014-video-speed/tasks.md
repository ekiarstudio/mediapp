# Spec 014 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S014-R1 | `s014_r1_cards_of_a_video`, `s014_r1_settings_of_each_action`, `s014_r1_speed_cards_named_and_picked` | pass |
| S014-R2 | `s014_r2_r3_r5_r6_speed_changes_picture_and_sound` | pass |
| S014-R3 | `s014_r2_r3_r5_r6_speed_changes_picture_and_sound` | pass |
| S014-R4 | `s014_r4_own_format_kept_else_mp4` | pass |
| S014-R5 | `s014_r2_r3_r5_r6_speed_changes_picture_and_sound` | pass |
| S014-R6 | `s014_r2_r3_r5_r6_speed_changes_picture_and_sound` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
