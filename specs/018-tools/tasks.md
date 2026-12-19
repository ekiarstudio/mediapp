# Spec 018 · Tasks

Plan: `plan.md` (Approved 2026-12-18, D-050). In order, tests first. Only the
tests of the task are run; the real-app tests run once, at the end.

- [x] **T1** Probe: start, highest rate, pixel shape and rotation;
  `shown_size()` (R8, R10, R12, R13).
- [x] **T2** `steps.rs`: steps to and from settings, kinds moved from the
  cards, fit, area, suffixes, with the shared table of areas (R3, R4, R12 to
  R18, R22, R24, R25).
- [x] **T3** `media.edit` in one FFmpeg run; the cards' capabilities on the
  same path, with the tests of specs 014 to 016 unchanged (R12 to R19).
- [x] **T4** Qualities, and rate and side of animations (R17, R37).
- [x] **T5** Join: seconds for each image, quality (R20).
- [x] **T6** `media.still` and a child program whose output is bytes (R10, N1).
- [x] **T7** Places: Quick Drop's files and reading for each place (R5 to R7,
  R33), with the tests of spec 010.
- [x] **T8** Tools in the core: check, run, batch titles (R21 to R25).
- [x] **T9** Recipes: store, examples, pins; tiles in the core; drops by
  place (R26 to R36).
- [x] **T10** The `sample` scheme and the stills command (R8 to R10).
- [x] **T11** Interface: the tools, steps, crop area, time line and preview
  (R1 to R20, R37, N1, N3, N4).
- [x] **T12** Interface: Library, tiles, drops by place (R23, R26 to R36).
- [x] **T13** Documents: `docs/formats/recipes.md`, pointers, checks.
- [x] **T14** Review by another model; fixes.
- [ ] **T15** Real-app tests, once, on the second screen. The owners' manual
  pass: drops from Explorer at 125% and 150%, reorder by mouse, Narrator.
  (The real-app test of this spec passed on 2026-12-19; the manual pass is
  still open.)
