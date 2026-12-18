# Spec 013 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S013-R1 | `s013_r1_r2_r4_video_to_animation_limits` | pass |
| S013-R2 | `s013_r1_r2_r4_video_to_animation_limits` | pass |
| S013-R3 | `s013_r3_gif_colours_come_from_the_picture` | pass |
| S013-R4 | `s013_r1_r2_r4_video_to_animation_limits` | pass |
| S013-R5 | `s013_r5_animation_keeps_size_frames_and_transparency`, `s013_r5_frame_marks_found_by_the_blocks` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
