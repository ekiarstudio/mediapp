# Spec 011 · Tasks

The shared plan is `specs/011-convert-image/plan.md`.

- [x] **T1** The engine's part, tests first
  - Done when: the requirements about the result pass with real FFmpeg
- [x] **T2** The cards and their texts, tests first
  - Done when: the cards pass in the core and in the interface
- [ ] **T3** The owners try it by hand and accept it

## Validation

| Requirement | Test | Result |
|---|---|---|
| S011-R1 | `s011_r1_r5_image_quality_and_size` | pass |
| S011-R2 | `s011_r2_transparent_parts_become_white` | pass |
| S011-R3 | `s011_r3_webp_keeps_transparency` | pass |
| S011-R4 | `s011_r4_marked_photo_written_upright` | pass |
| S011-R5 | `s011_r1_r5_image_quality_and_size` | pass |

**Spec met?** By its automatic tests on Windows, yes (2026-12-15). The owners
have not tried it yet, and macOS and Linux run only in CI.
