# Spec 012 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S012-R1 | `s012_r1_r2_r3_r4_videos_play_everywhere` | pass |
| S012-R2 | `s012_r1_r2_r3_r4_videos_play_everywhere` | pass |
| S012-R3 | `s012_r1_r2_r3_r4_videos_play_everywhere` | pass |
| S012-R4 | `s012_r1_r2_r3_r4_videos_play_everywhere` | pass |
| S012-R5 | `s012_r5_rotated_video_written_upright` | pass |
| S012-R6 | `s012_r6_surround_sound_to_webm` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
