# Spec 015 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S015-R1 | `s015_r1_mute_card_named_and_batch_heading` | pass |
| S015-R2 | `s015_r2_r3_r5_mute_copies_the_picture` | pass |
| S015-R3 | `s015_r2_r3_r5_mute_copies_the_picture` | pass |
| S015-R4 | `s015_r4_mute_other_formats_to_mp4` | pass |
| S015-R5 | `s015_r2_r3_r5_mute_copies_the_picture` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
