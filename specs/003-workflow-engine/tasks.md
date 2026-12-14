# Spec 003 · Tasks

The plan is Approved (2026-12-14, D-043). All tasks are done in order in
one batch, tests first for each, and each is ticked when verified (AGENTS.md).

Each task names the tests it adds (see the plan's test strategy). "Per
system" means the test runs where the system allows and skips itself at run
time elsewhere.

## Tasks

- [x] **T1** Exit, session end and job object experiment
  - Does: in a throwaway build of the app (not committed), checks that
    `RunEvent::Exit` runs when Windows ends the app through the Restart
    Manager for that program only (never shutting down the computer), how
    long the callback may take, and that a job object with "kill on job
    close" can be created when the app already runs inside a job.
  - Done when: the results are written in the plan's risk table. If the
    exit callback does not run, stop and bring the plan change to the owners.
  - Result 2026-12-14: the exit callback ran when the Restart Manager ended
    the app, which waited for it (a forced end came only after about 35 s);
    the job object worked inside a job; a real Windows shutdown was not run.
    See the plan's risk table.
- [x] **T2** Workspace and the format crate
  - Adds: `crates/*` in the workspace; `crates/workflow` with types, reading
    and writing (fixed layout, sorted free keys, `float_roundtrip`);
    `docs/formats/workflow.md` with its example.
  - Tests: `s003_r1_workflow_inputs_have_name_and_kind`,
    `s003_r3_app_written_file_round_trips_bytes`,
    `s003_r3_hand_written_file_same_meaning`,
    `s003_r3_format_document_example_reads`,
    `s003_r6_newer_version_names_app_version`, `s003_r7_reads_version_1`.
  - Covers: R1, R3, R6, R7 (part), N4
  - Result 2026-12-14: the six tests pass; the document's example is in the
    app's own layout and the test also stores it again byte for byte.
- [x] **T3** Capability descriptions and checking
  - Adds: `CapabilityDescription`, the checker against a set of descriptions
    and availability.
  - Tests: `s003_r5_bad_workflows_refused_whole`,
    `s003_r1_left_out_setting_takes_capability_default`.
  - Covers: R1, R5
  - Result 2026-12-14: both tests pass. The R5 table checks the one refusal
    of the checker; "nothing is queued" is checked once submission exists
    (T5).
- [x] **T4** Engine contract, registry and test engines
  - Adds: `crates/engine` with the `Engine` trait, `StepContext`, `Value`,
    `StepError`, the registry, and the `test-steps` feature with the test
    engines (one capability per kind of work, and a second engine).
  - Tests: `s003_r2_engine_swap_keeps_workflow_file`,
    `s003_r10_undeclared_kind_is_processor`,
    `s003_r30_release_knows_no_test_steps` (the `cargo tree` half).
  - Covers: R2, R10 (part), R28 (part), R30 (part)
  - Result 2026-12-14: the three tests pass. The app crate does not depend
    on the engine yet (T8 adds it), so the `cargo tree` half checks the
    engine's own normal build and any engine in the app's.
- [x] **T5** Scheduler, limits, progress and records
  - Adds: the scheduler thread, submission and batching, ready lines per
    kind, limits, progress ticks, states, job and batch records.
  - Tests: `s003_r4_branch_merge_and_several_results_run`,
    `s003_r8_submit_answers_before_work_starts`,
    `s003_r8_job_keeps_its_copy`, `s003_r9_one_job_per_file_or_one_for_all`,
    `s003_r9_two_batching_inputs_refused`, `s003_r9_no_file_input_one_job`,
    `s003_r10_limits_formula`, `s003_r10_limits_per_kind`,
    `s003_r10_order_within_kind`, `s003_r10_kinds_do_not_block_each_other`,
    `s003_r11_independent_steps_run_together`, `s003_r13_states_in_order`,
    `s003_r14_progress_rate_and_average`,
    `s003_r14_working_when_length_unknown`,
    `s003_r14_never_goes_backwards`, `s003_r16_batch_summary`,
    `s003_r17_session_list`.
  - Covers: R4, R8 to R11, R13, R14, R16, R17
  - Result 2026-12-14: the 17 tests pass, also with the CI bounds.
- [x] **T6** Cancel, failure, file reservation, retry and the log
  - Tests: `s003_r7_bad_input_file_fails_only_its_job`,
    `s003_r15_only_final_results_remain`,
    `s003_r18_cancel_within_one_second` (in-app part),
    `s003_r18_step_ignoring_cancel_still_reported`,
    `s003_r18_late_reservation_removed`,
    `s003_r18_waiting_job_cancelled_stays_listed`,
    `s003_r18_cancel_at_finish_is_done_or_cancelled`,
    `s003_r19_cancel_batch_and_all`, the five `s003_r20_*` tests,
    `s003_r21_failure_stops_job_others_continue`, `s003_r21_reason_codes`,
    `s003_r21_panic_is_other`, `s003_r23_log_entry_and_size_limit`,
    `s003_r23_secret_never_logged`, `s003_r24_never_touches_inputs`,
    `s003_r24_undeletable_file_logged`,
    `s003_r28_reserve_refuses_existing_paths`.
  - Covers: R7, R15, R18 to R21, R23, R24, R28
  - Result 2026-12-14: the 21 tests pass, also with the CI bounds. The
    child part of `s003_r18_cancel_within_one_second` comes with T7.
- [x] **T7** Child programs and the test program
  - Adds: `ChildProgram` (priority, no console window, job object, death
    signal and parent check, closed input), the line protocol, and
    `mediapp-test-step`.
  - Tests: `s003_r12_child_runs_below_normal_priority`,
    `s003_r18_cancel_within_one_second` (child part),
    `s003_r22_crashed_child_is_step_failure`,
    `s003_r29_children_end_with_app`.
  - Covers: R12, R18, R22, R29, N2
  - Result 2026-12-14: the four tests pass on Windows, also with the CI
    bounds and in eight repeated runs. With the job object turned off by
    hand, the R29 test fails on the grandchild, as it should. The Linux and
    macOS parts were not compiled here (no such targets installed); CI
    checks them.
- [x] **T8** The queue in the app, closing and exit
  - Adds: the queue created at start, `Builder::build` plus `run` with the
    exit callback, the close state machine with an injected clock, the
    commands `close_watch`, `close_question_shown`, `close_answer`.
  - Tests: the six core `s003_r25`/`r26`/`r27` tests,
    `s003_r31_exit_cleans_up_without_asking`.
  - Covers: R25 to R27, R29, R31
  - Result 2026-12-14: the seven tests pass, also with the CI bounds. Quit
    cancels every job first, then ends every program through the job
    object, so their steps end as cancelled rather than as failures.
- [x] **T9** The close question and failure text in the interface
  - Adds: `CloseQuestion.svelte`, the wiring in `App.svelte`, texts in both
    languages with one/several forms, `jobFailureText`, the scrim value, the
    dialog's contrast pairs and button styles; `mockCore` gains the commands
    and a fake channel.
  - Tests: the four interface `s003_r25_*` tests,
    `s003_r21_failure_text_follows_language`,
    `s003_r21_failure_without_file`; the S002 contrast and shared-value tests
    still pass.
  - Covers: R21, R25, N3
  - Result 2026-12-14: the six tests pass (R25's text test also in
    Spanish). The dialog uses pairs S002 already declares, so none was
    added.
- [x] **T10** Measurements, release check and validation
  - Tests: `s003_n1_targets`; the executable half of
    `s003_r30_release_knows_no_test_steps`.
  - Done when: `npm test` and `npm run check` pass, `npm run licenses`
    passes, and the validation table below is filled in.
  - Result 2026-12-14: both tests pass; `npm test`, `npm run check` and
    `npm run licenses` pass (inventory unchanged). The executable half is a
    real-app test in `tests/app/release.test.ts`, next to the other tests
    that read the release executable.

## Validation

Filled in after the last task. One row per requirement in the spec.

| Requirement | Test | Result |
|---|---|---|
| R1 | `s003_r1_workflow_inputs_have_name_and_kind`, `s003_r1_left_out_setting_takes_capability_default` | Pass 2026-12-14 |
| R2 | `s003_r2_engine_swap_keeps_workflow_file` | Pass 2026-12-14 |
| R3 | `s003_r3_app_written_file_round_trips_bytes`, `s003_r3_hand_written_file_same_meaning`, `s003_r3_format_document_example_reads` | Pass 2026-12-14 |
| R4 | `s003_r4_branch_merge_and_several_results_run` | Pass 2026-12-14 |
| R5 | `s003_r5_bad_workflows_refused_whole`; nothing queued also in `s003_r9_two_batching_inputs_refused` and `s003_r30_release_knows_no_test_steps` | Pass 2026-12-14 |
| R6 | `s003_r6_newer_version_names_app_version` | Pass 2026-12-14 |
| R7 | `s003_r7_reads_version_1`, `s003_r7_bad_input_file_fails_only_its_job` | Pass 2026-12-14 |
| R8 | `s003_r8_submit_answers_before_work_starts`, `s003_r8_job_keeps_its_copy` | Pass 2026-12-14 |
| R9 | `s003_r9_one_job_per_file_or_one_for_all`, `s003_r9_two_batching_inputs_refused`, `s003_r9_no_file_input_one_job` | Pass 2026-12-14 |
| R10 | `s003_r10_limits_formula`, `s003_r10_limits_per_kind`, `s003_r10_order_within_kind`, `s003_r10_kinds_do_not_block_each_other`, `s003_r10_undeclared_kind_is_processor` | Pass 2026-12-14 |
| R11 | `s003_r11_independent_steps_run_together` | Pass 2026-12-14 |
| R12 | `s003_r12_child_runs_below_normal_priority` | Pass 2026-12-14 on Windows; the Linux and macOS parts run in CI when pushed |
| R13 | `s003_r13_states_in_order` | Pass 2026-12-14 |
| R14 | `s003_r14_progress_rate_and_average`, `s003_r14_working_when_length_unknown`, `s003_r14_never_goes_backwards` | Pass 2026-12-14 |
| R15 | `s003_r15_only_final_results_remain`, `s003_r15_final_result_spelled_differently_stays` | Pass 2026-12-14 |
| R16 | `s003_r16_batch_summary` | Pass 2026-12-14 |
| R17 | `s003_r17_session_list` | Pass 2026-12-14 |
| R18 | `s003_r18_cancel_within_one_second` (in-app and child), `s003_r18_step_ignoring_cancel_still_reported`, `s003_r18_late_reservation_removed`, `s003_r18_waiting_job_cancelled_stays_listed`, `s003_r18_cancel_at_finish_is_done_or_cancelled` | Pass 2026-12-14 |
| R19 | `s003_r19_cancel_batch_and_all` | Pass 2026-12-14 |
| R20 | `s003_r20_retry_goes_to_end_with_current_engines`, `s003_r20_retry_not_in_batch`, `s003_r20_old_job_unchanged_and_retryable`, `s003_r20_retry_missing_input_fails`, `s003_r20_only_failed_or_cancelled` | Pass 2026-12-14 |
| R21 | `s003_r21_failure_stops_job_others_continue`, `s003_r21_reason_codes`, `s003_r21_panic_is_other`; interface `s003_r21_failure_text_follows_language`, `s003_r21_failure_without_file` | Pass 2026-12-14 |
| R22 | `s003_r22_crashed_child_is_step_failure` | Pass 2026-12-14 |
| R23 | `s003_r23_log_entry_and_size_limit`, `s003_r23_secret_never_logged`, `s003_r23_secret_inside_another_is_hidden_whole`, `s003_r23_long_file_list_stays_bounded` | Pass 2026-12-14 |
| R24 | `s003_r24_never_touches_inputs`, `s003_r24_undeletable_file_logged`, `s003_r24_relative_reservation_is_kept_absolute` | Pass 2026-12-14 |
| R25 | Core: `s003_r25_close_with_jobs_asks`, `s003_r25_close_while_shown_only_refocuses`. Interface: `s003_r25_question_text_and_count` (both languages), `s003_r25_escape_keeps_working`, `s003_r25_focus_starts_on_keep_working`, `s003_r25_finished_text_at_zero` | Pass 2026-12-14 with the core imitated; the real app's test comes with S005 or S010; Narrator and the four looks are in the manual pass |
| R26 | `s003_r26_quit_ends_within_3s`, `s003_r26_no_answer_in_5s_keeps_working`, `s003_r26_late_shown_returns_to_asking` | Pass 2026-12-14 |
| R27 | `s003_r27_close_without_jobs` | Pass 2026-12-14 |
| R28 | `s003_r28_reserve_refuses_existing_paths`; the engine contract is used by every engine test | Pass 2026-12-14 |
| R29 | `s003_r29_children_end_with_app` | Pass 2026-12-14 on Windows (child and grandchild); Linux and macOS run in CI when pushed |
| R30 | `s003_r30_release_knows_no_test_steps`: `cargo tree` half in `crates/engine/tests/contract.rs`, executable half in `tests/app/release.test.ts` | Pass 2026-12-14: no `test.` capability id in `target/release/mediapp.exe` (Windows); the `cargo tree` half on every system |
| R31 | `s003_r31_exit_cleans_up_without_asking`; T1 (Restart Manager on the real executable) | Pass 2026-12-14; a real shut down, restart or sign-out of Windows is in the manual pass |
| N1 | `s003_n1_targets` (1,000 jobs, limits of this computer full) | Pass 2026-12-14 as an approximation, debug build, studio machine (12 processor slots): submit 3.6 to 3.9 ms, slowest queue call under 1.1 ms, progress every 250 to 265 ms, slowest cancel 11 ms, slowest hand-off 3.3 ms, cancel of the other 994 jobs 210 ms. The reference-machine measurement is due before a public release |
| N2 | The engine tests in CI on Windows, macOS and Linux; `s003_r12_*` and `s003_r29_*` per system | Windows pass 2026-12-14; macOS and Linux not compiled here (no such targets installed), they run in CI when pushed |
| N3 | `s003_r25_question_text_and_count` (both languages), `s003_r25_escape_keeps_working`, `s003_r25_focus_starts_on_keep_working`; S002's `s002_n1_declared_pairs_meet_aa` covers the dialog's pairs in the four looks | Pass 2026-12-14; keyboard on the real screen, Narrator and the four looks are in the manual pass |
| N4 | `docs/formats/workflow.md`; `s003_r3_format_document_example_reads` | Pass 2026-12-14 |

**Spec met?** The automatic evidence is complete on the studio machine
(Windows 11, Node 26.15.0, 2026-12-14): every requirement R1 to R31 and N1
has a passing test that names its ID, `npm test`, `npm run check` and
`npm run licenses` pass, and the spec check passes with S003 treated as
Implemented (`node scripts/check-specs.mjs --implemented S003`). Still to
come: CI on macOS and Linux, the manual pass below, and the close question
in the real app with S005 or S010. The owners decide when S003 becomes
Implemented.

## Batch review

Adversarial review on 2026-12-14 by Claude Sonnet 5.5 (a different model
from the one that wrote the code; it reported running at low effort). Eight
findings, all fixed:

- Linux and macOS: a statement in the test engine's `process_alive` did
  not compile (found by compiling the same code with rustc here).
- A done job deleted its own final result when the engine reported it
  spelled differently from how it reserved it. Files are now compared by
  identity; the new R15 test fails on the old code.
- A relative reserved path would have been removed relative to the current
  folder at removal time. Reservations are now kept absolute.
- One log entry with a very long list of files could pass 2 MB. Paths are
  now cut at 64 KB with a count of the rest.
- The close question could keep a stale count after a race; the count is
  now read under the machine's lock.
- Two progress timing checks ignored the wider bound used on CI.
- A secret contained in another secret could be left partly visible.
- Known limit, now written in `child.rs`: cancelling a step ends only its
  own program, not programs it started (they end with the app). Spec 005
  needs a job object per step before FFmpeg's helper programs arrive.

After the fixes, `npm run check` and `npm test` pass (165 Vitest tests,
every Rust test, spec check with 246 tests).

## Manual pass for the owners

- Close the app with a job running (once S005 or S010 gives a real job): the
  question in both languages and the four looks, keyboard only and with
  Narrator.
- Shut down or sign out of Windows with the app open.

## Before calling the feature done

- [x] Every requirement has a passing test that names its ID (2026-12-14,
  on the studio machine; the spec check passes with S003 treated as
  Implemented)
- [ ] Works on every platform the spec lists (CI on Windows, macOS, Linux):
  Windows passes on the studio machine; CI has not run yet
- [ ] Light and dark themes, Spanish and English, keyboard access checked:
  automatic checks pass (both languages, contrast pairs in the four looks,
  Escape and first focus); the manual pass is still to do
- [ ] Performance targets measured and met: N1 measured and met as an
  approximation on the studio machine; the reference-machine measurement is
  due before a public release
- [x] New dependencies recorded with their licence: no new package; `libc`
  (MIT or Apache-2.0) was already in the inventory and becomes a direct
  dependency; `npm run licenses` passes and the inventory is unchanged
- [ ] Spec status set to Implemented and its changelog updated
