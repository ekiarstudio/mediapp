# Spec 004 · Tasks

The spec and plan are approved in advance (2026-12-14, D-044). Tasks are
done in order in one batch, tests first, each ticked when verified.

- [x] **T1** Output module and its tests
  - Adds: `crates/engine/src/output.rs`, `StepContext::output` and
    `finish`, the batch destination, the test capability `test.output`.
  - Tests: every test of the plan's test strategy.
  - Covers: R1 to R11, N1, N2
  - Done as the spec's changelog (2026-12-14, review) and its answers say:
    `StepRun` carries the source, the destination and whether the step is
    final; the suffix chain is kept per job and each step sees only the
    steps upstream of it; a step that only feeds another writes a scratch
    file (`StepContext::scratch`, named `name.ext.scratch.part`); `finish`
    renames with `MoveFileExW` (Windows), `renameat2` `RENAME_NOREPLACE`
    (Linux) or `renamex_np` `RENAME_EXCL` (macOS), and reserves the final
    name first only where the system has none; `StepContext::release` drops
    the unfinished name from the job's removal list after the rename;
    `Queue::submit_with`, `submit_workflow_with` and `retry_with` take the
    destination, and `submit`, `submit_workflow` and `retry` are unchanged.

## Validation

| Requirement | Test | Result |
|---|---|---|
| R1 | `s004_r1_output_beside_source` | Pass 2026-12-14 (Windows 11) |
| R2 | `s004_r2_suffixes_in_step_order`, `s004_r2_chained_steps_name_has_no_intermediate_number`, `s004_r2_scratch_without_suffix_does_not_number_the_final_name`, `s004_r2_sibling_branches_do_not_share_suffixes`, `s004_r2_step_without_suffix_adds_nothing`, `s004_r2_typed_name_used`, `s004_r2_scratch_step_cannot_write_a_named_output`, `s004_r2_step_that_only_feeds_another_cannot_write_a_named_output`, `s004_r2_suffix_chain_follows_the_steps_upstream_only`, `s004_r2_source_is_the_input_that_made_the_batch`, `s004_r2_source_is_the_first_file_input_in_workflow_order`, `s004_r2_retry_keeps_the_batch_source`, `s004_r2_edge_names_from_the_source` | Pass 2026-12-14 (Windows 11) |
| R3 | `s004_r3_clash_gets_next_number`, `s004_r3_existing_file_unchanged`, `s004_r3_folder_with_the_name_counts_as_taken`, `s004_r3_case_only_clash` | Pass 2026-12-14 (Windows 11) |
| R4 | `s004_r4_part_name_while_writing`, `s004_r4_part_is_reserved_through_the_engine`, `s004_r4_leftover_part_makes_the_number_taken`, `s004_r4_cancelled_job_leaves_no_part`, `s004_r4_reservations_only_through_the_engine` | Pass 2026-12-14 (Windows 11) |
| R5 | `s004_r5_final_name_taken_during_job`, `s004_r5_final_name_taken_during_job_gets_next_number`, `s004_r5_part_not_in_removal_list_after_finish`, `s004_r5_release_removes_from_the_list_without_deleting`, `s004_r5_rename_never_replaces`, `s004_r5_reservation_fallback_never_replaces`, `s004_r5_hard_link_fallback_never_replaces`, `s004_r5_part_stays_owned_when_the_move_fails`, `s004_r5_finish_refuses_a_file_the_job_did_not_reserve`, `s004_r5_finished_job_does_not_remove_files_it_no_longer_owns`, `s004_r5_output_removed_when_its_job_is_cancelled_later` | Pass 2026-12-14 (Windows 11) |
| R6 | `s004_r6_batch_destination_used`, `s004_r6_destination_applies_to_every_job_of_the_batch`, `s004_r6_destination_without_source_uses_the_name_output` | Pass 2026-12-14 (Windows 11) |
| R7 | `s004_r7_missing_destination_fails_naming_folder`, `s004_r7_destination_that_is_a_file_fails_naming_it`, `s004_r7_no_source_and_no_destination_fails`, `s004_r7_unwritable_folder_fails_before_any_file` (ran for real, with a deny rule from `icacls`), `s004_r7_retry_with_destination_succeeds` | Pass 2026-12-14 (Windows 11) |
| R8 | `s004_r8_long_name_shortened`, `s004_r8_name_that_cannot_fit_fails_the_job`, `s004_r8_cut_on_character_boundary`, `s004_r8_suffixes_number_and_extension_kept_whole`, `s004_r8_path_length_limit`, `s004_r8_cannot_fit_fails_the_job_naming_the_folder`, `s004_r8_number_search_stops_at_the_limit` | Pass 2026-12-14 (Windows 11) |
| R9 | `s004_r9_same_name_as_input_numbered` | Pass 2026-12-14 (Windows 11) |
| R10 | `s004_r10_parallel_jobs_get_different_names` | Pass 2026-12-14 (Windows 11) |
| R11 | `s004_r11_typed_name_cannot_escape_folder`, `s004_r11_reserved_windows_name`, `s004_r11_characters_replaced_and_trailing_removed` | Pass 2026-12-14 (Windows 11) |
| N1 | `s004_n1_name_after_1000_taken_under_100ms` (median of five) | Pass 2026-12-14 (Windows 11) |
| N2 | `s004_n2_name_limits_follow_the_system`, `s004_n2_case_comparison_follows_the_file_system` | Pass 2026-12-14 (Windows 11) |

Run with `cargo test -p mediapp-engine` (every S003 test unchanged and
passing), `node scripts/check-specs.mjs`, `cargo fmt --all` and
`cargo clippy --workspace --all-targets --locked -- -D warnings`. Not
verified: the Linux (`renameat2`) and macOS (`renamex_np`) rename calls and
the Linux and macOS runs of the tests, because those targets cannot be built
here; the first run of CI on those systems is the check. Not done: detecting
that long paths are on (S004-R8); on Windows the 259-character path limit is
always applied.

## Batch review

Reviewed 2026-12-14 by Claude Sonnet 5.5, which reported low reasoning
effort (AGENTS.md assigns high to an adversarial review; this one was not
raised). Findings that touch this spec, and what was done. The fixes were
made by Claude Sonnet 5.5, tests first, and the tests above were rerun on
Windows 11 (`cargo test -p mediapp-engine -p mediapp-ffmpeg -p
mediapp-workflow --locked`, passing).

- **F3** (should fix): `Output.part` was a public, mutable field and
  `finish` renamed whatever it held, so an engine could have a file of the
  user's renamed into the folder and then removed on a cancel. Fixed:
  `part` is private with a read-only `Output::part()`, and `finish`
  refuses, with a `StepError`, a path the job did not reserve (absolute
  compare against the job's list). Test:
  `s004_r5_finish_refuses_a_file_the_job_did_not_reserve`.
- **F5** (nit): (a) the fallback for a system with no no-replace rename
  reserved the final name then renamed over it, a gap in which another
  process's file could be replaced. Now a hard link is made and the
  unfinished name removed (an existing name fails atomically); only where
  hard links are unsupported is the name reserved first. (b) The unfinished
  name is released before the move and the job owns it again if the move
  fails or the name is taken. (c) The `Unsupported` branch is now tested
  by passing the system's rename and link calls as parameters
  (`place_with`): `s004_r5_hard_link_fallback_never_replaces`,
  `s004_r5_reservation_fallback_never_replaces`,
  `s004_r5_part_stays_owned_when_the_move_fails`.
- Still not verified, as before: the Linux and macOS rename calls and runs.
