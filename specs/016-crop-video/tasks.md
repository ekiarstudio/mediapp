# Spec 016 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S016-R1 | `s016_r1_crop_cards_named_and_picked` | pass |
| S016-R2 | `s016_r2_r3_r6_largest_centred_area` | pass |
| S016-R3 | `s016_r2_r3_r6_largest_centred_area` | pass |
| S016-R4 | `s016_r4_crops_the_picture_as_shown` | pass |
| S016-R5 | `s016_r5_own_format_kept_else_mp4` | pass |
| S016-R6 | `s016_r2_r3_r6_largest_centred_area` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
