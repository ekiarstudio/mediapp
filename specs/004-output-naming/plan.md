# Spec 004 · Plan

| | |
|---|---|
| **Status** | Approved (2026-12-14, in advance; D-044). The review's answers in the spec changelog override this text where they differ; the implementation follows them |
| **Spec** | `specs/004-output-naming/spec.md` |
| **Created** | 2026-12-14 |

## Constitution check

| Article | How this plan respects it |
|---|---|
| II. Originals are never touched | Every output name is taken with an exclusive create through `StepContext::reserve` (S003-R28); nothing is ever renamed over a file the job did not reserve itself. |
| VII. Cross-platform | Name comparison is left to the file system: an exclusive create fails on any existing name, in whatever case the system compares. |
| XIII. Smallest thing | One module in `crates/engine`; no settings, no screen. |

**Exceptions:** none.

## Approach

A module `crates/engine/src/output.rs`, exported from the engine crate:

```rust
pub struct OutputRequest<'a> {
    pub source: Option<&'a Path>,   // the job's source file, if any
    pub name: Option<&'a str>,      // a name the user typed (R2)
    pub suffixes: &'a [String],     // in step order
    pub extension: &'a str,         // without the dot
    pub destination: Option<&'a Path>, // the batch's folder (R6)
}
pub struct Output { pub part: PathBuf, file: File, stem: String, ext: String, folder: PathBuf }
impl StepContext {
    pub fn output(&self, request: &OutputRequest) -> Result<Output, StepError>;
    pub fn finish(&self, output: Output) -> Result<PathBuf, StepError>;
}
```

- **Naming (R1, R2, R8).** Folder: the destination, else the source's
  folder. Stem: the typed name, else the source's file name without its last
  extension, then `_suffix` for each suffix. The stem is cut (on a character
  boundary) so that `stem + " (NNNN)" + "." + ext + ".part"` fits 255 bytes.
- **Writing (R3, R4, R9, R10).** For n = 1, 2, ... : candidate final name is
  `stem.ext` or `stem (n).ext`; the candidate is skipped if it exists or
  equals an input path; otherwise reserve `candidate.part` with an exclusive
  create. The first success is the output. Reservation is atomic, so two jobs
  never get the same name (R10). A leftover `.part` of a crash makes that
  number taken.
- **Finishing (R5).** Reserve the final name with an exclusive create (if it
  was taken meanwhile, move on to the next free number and reserve
  `name (n).ext`), then rename the `.part` over the job's own empty reserved
  file. Both paths are the job's own reservations, so a later failure or a
  cancel removes them (S003-R18, R21) and nothing else is replaced.
- **Unwritable folder (R7).** Before reserving, a failed create with
  "permission denied" or "read-only" gives `StepError` with
  `Reason::CannotWrite` naming the folder.
- **Destination per batch (R6).** `Submission` gains an optional
  `destination: Option<PathBuf>` applied to every job; it reaches the step
  as `StepRun::destination`.

## Decisions

| Decision | Why | Alternative rejected |
|---|---|---|
| Exclusive create for every name, `.part` then final | No moment where a file can be replaced; works with the engine's cleanup | Check-then-write: a race window |
| Rename over the job's own reserved final file | `std::fs::rename` replaces only a file the job just created | Hard links: missing on FAT32 and some network drives |
| Comparison by the file system | Matches what the user's system calls "the same name" | Lower-casing in code: wrong on Linux |

## Test strategy

Rust tests in `crates/engine/tests/output.rs`, through a test capability
`test.output` that uses `output` and `finish`:

| Requirement | Tests |
|---|---|
| R1, R6 | `s004_r1_output_beside_source`, `s004_r6_batch_destination_used` |
| R2 | `s004_r2_suffixes_in_step_order`, `s004_r2_typed_name_used` |
| R3 | `s004_r3_clash_gets_next_number`, `s004_r3_existing_file_unchanged`, `s004_r3_case_only_clash` (Windows and macOS) |
| R4, R5 | `s004_r4_part_name_while_writing`, `s004_r5_final_name_taken_during_job` |
| R7 | `s004_r7_unwritable_folder_fails_before_step` (read-only folder; skips where the system cannot make one) |
| R8 | `s004_r8_long_name_shortened` |
| R9 | `s004_r9_same_name_as_input_numbered` |
| R10 | `s004_r10_parallel_jobs_get_different_names` |
| N1 | `s004_n1_name_after_1000_taken_under_50ms` |
| Edge cases | dots, no extension, `clip (2).mp4`, leftover `.part`, cancelled job leaves none |

## Risks

| Risk | Plan |
|---|---|
| Read-only folders are hard to make on Windows | Use a folder with a deny-write ACL set by `icacls` in the test, or skip with the reason. |
