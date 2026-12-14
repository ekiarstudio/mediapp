# Spec 003 · Plan

| | |
|---|---|
| **Status** | Approved (2026-12-14, by the owners; D-043) |
| **Spec** | `specs/003-workflow-engine/spec.md` (Approved 2026-12-14, D-041; amended D-042) |
| **Created** | 2026-12-14 |

HOW the approved spec is built. Every part names the requirements it covers.

## Constitution check

| Article | How this plan respects it |
|---|---|
| II. Originals are never touched | The engine deletes only files it reserved itself with an exclusive create, so a path where anything already existed can never enter the delete set (R24, R28). |
| III. Local first | Nothing uses the network. The log stays in the app's local data folder; secret values are removed from the whole entry before writing. |
| IV. One engine | One queue in the core runs every workflow; the interface gets no way to run work itself. |
| VI. The interface never waits | Submitting only validates and enqueues; steps and file removal run on worker threads; the scheduler never blocks on a step or a disk. |
| VII. Cross-platform | Platform code sits in one module with Windows, Linux and macOS parts; the gaps are fallbacks stated in spec N2 (D-042). |
| VIII. Engines are replaceable | Workflows name capabilities; defaults belong to the capability, not the engine; a test swaps engines and checks the file and result are unchanged. |
| IX. Open formats | The workflow format is JSON, described in `docs/formats/workflow.md` with an example the tests read. |
| XI. One design system | The close question uses spec 002's shared values; the few values it adds go into `src/design/` with contrast pairs. |
| XIII. Smallest thing | No settings, no persistence, no screens beyond the close question, one default engine per capability, no async runtime. |

**Exceptions:** none.

## Approach

Two new crates under `crates/`, used by the app crate. The root
`Cargo.toml` gets `members = ["src-tauri", "crates/*"]`; each crate inherits
`version`, `edition`, `rust-version`, `license` and `publish` from the
workspace (deny.toml's private-crate rule needs `publish = false`).

- `crates/workflow` (`mediapp-workflow`): the format and capability
  descriptions. Types, reading, checking, writing. No threads, no files.
- `crates/engine` (`mediapp-engine`): the engine contract, registry, queue,
  progress, cancel, file reservation, log, and child programs. Depends on
  `mediapp-workflow`.

### The engine contract (R2, R10, R12, R28)

```rust
pub trait Engine: Send + Sync {
    fn capabilities(&self) -> &[CapabilityDescription];
    fn available(&self, capability: &str) -> Result<(), Unavailable>;
    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError>;
}
```

- `CapabilityDescription` (in `mediapp-workflow`): id, step inputs and
  results (kind and one/several), settings (type, accepted values, default,
  secret flag), and the kind of work (`Processor` when not given, R10).
- `StepContext`: `progress(Progress)` (percentage or working),
  `cancelled() -> bool`, `reserve(path) -> Result<File, ReserveError>` (see
  Files), `child(Command) -> ChildProgram`.
- `Value`: `File(PathBuf)`, `Files(Vec<PathBuf>)`, `Text(String)`,
  `Number(f64)`.
- `StepError`: reason code (`FileNotFound`, `CannotRead`, `NoSpace`,
  `CannotWrite`, `EngineStopped`, `Other`), optional file, engine text. A
  panic in `run` is caught by the worker and becomes `Other` (R21).
- The registry holds engines by capability; registering a second engine for
  a capability replaces the default. A capability the registry knows but
  whose engine reports `Unavailable` (for example its program is missing) is
  the "no engine available" case of R5.

### The queue (R8 to R21)

One scheduler thread owns all queue state. Callers talk to it through a
channel (submit, cancel job, cancel batch, cancel all, retry, list, active
count, watch); answers come back on one-shot channels, so a call waits only
for the scheduler to read a message, never for a step or a disk.

- **Submit (R5, R8, R9).** The caller's thread reads and checks the
  workflow against the registry (every case of R5) and checks the
  submission: a value per workflow input id, and at most one one-file input
  given several files (R9). A refusal returns one error; nothing is queued.
  Otherwise the submission becomes jobs (one per file of the batching input,
  other inputs the same; one job otherwise) and one message carries them all
  to the scheduler. Each job owns its copy of the checked workflow and
  values (R8).
- **Ready lines (R10, R11).** A step is ready when every step it reads from
  is done. Each kind of work has its own line ordered by (job arrival
  number, step index). Limits are a constructor argument; the app passes
  `limits_for(logical_processors)` (processor max(1, n/2), graphics 1,
  network 4), a pure function tested on its own.
- **Running.** A worker thread per running step (bounded by the limits)
  calls the engine; when it returns it sends the result to the scheduler,
  which marks further steps ready.
- **Progress (R14).** The context stores the last value; every 250 ms the
  scheduler sends each running job's report (running steps with values,
  steps done of total, job value as the average or "working", clamped never
  to go down) to watchers.
- **Records (R13, R16, R17).** Job records (state, values, reserved files,
  final files, failure, times) and batch records (job ids; the summary is
  sent when its last job ends) live in the scheduler until the app ends.
  For N1 the scheduler also records, per step, ready-at and handed-off-at.
- **Retry (R20).** Allowed only for a failed or cancelled job. The job's copy
  is checked again against the registry as it is now (a capability whose
  engine is gone is refused as R5) and added as a new job with no batch.

### Cancel, failure and files (R15, R18, R21, R22, R24, R28)

- **Reserving files.** `reserve(path)` creates the file with an exclusive
  create (`create_new`); it fails if anything already exists there, and for
  folders. Only reserved paths enter the job's delete set, so another job's
  input, an earlier result or any user file can never be deleted. Engines
  write into the reserved file (or a child is given its path after the
  reservation). An engine program asks for a reservation the same way, over
  its protocol, before writing.
- **Ending a job.** Cancel or failure sets the cancel flags of the job's
  running steps and drops its waiting steps. The job's files are removed
  only after every one of its running steps has reported its end (worker
  returned; child exited and its output read to the end), so no late
  reservation is missed. Removal runs on a worker thread, never on the
  scheduler; the job is reported ended when that worker reports back. On
  done, every reserved path that is not a final result is removed (R15).
- **The one second (R18, R21).** In-app engines check the flag at least
  every 100 ms. A child is asked to stop (its input pipe closed) and ended
  by force 300 ms later. If a step still has not ended 800 ms after the
  cancel, the job is reported cancelled (or failed) anyway, its slot stays
  counted until the step returns, and its files are removed again then;
  anything left is logged (R23, R24).
- **Finish and cancel at once.** The scheduler decides by the order its
  messages arrive: a "step done" read before the cancel makes the job done
  with its results; otherwise it is cancelled with none (edge case).
- **Crashed child (R22).** A child that exits with an unexpected status, or
  whose output ends before it reported a result, fails the step with
  `EngineStopped`.

### Child programs (R12, R22, R29)

A `ChildProgram` helper starts every engine program:

- Windows: creation flags `BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW`
  (the app has no console, so a console program would otherwise open a
  window). One job object, created at start with "kill on job close" and a
  handle that is not inheritable, receives each child right after it starts.
  The microseconds between start and assignment are an accepted gap (a crash
  exactly then leaves that child). Quit uses `TerminateJobObject`.
- Linux: in the child before it runs, `setpriority` to 10,
  `prctl(PR_SET_PDEATHSIG, SIGKILL)`, then compare `getppid()` with the
  parent id taken before the fork and exit if they differ. The death signal
  follows the thread that started the child, so the rule is: the worker that
  starts a child waits for it and does not end before it is reaped.
- macOS: `setpriority` to 10. Ending with the app relies on the protocol
  below (fallback in N2).
- Every system: engine programs written for the app speak one JSON line per
  message on standard output (`progress`, `reserve`, `result`, `error`,
  flushed after each line) and stop when standard input closes, which the
  system does when the app ends for any reason. FFmpeg gets its own adapter
  in spec 005 on top of the same helper.

### The log (R23)

One logger behind a mutex writes `<app local data>/logs/engine.log`, one
JSON line per entry: time, capability, step, file paths, engine text, or a
path that could not be removed. Before writing, every secret value of that
step is replaced by `<secret>` anywhere in the entry, text and paths
included. The engine text is cut at 64 KB with a marker. Before a write that
would take the file past 1,000,000 bytes, it is renamed to `engine.log.1`
(replacing the old one), so the two stay under 2 MB. The folder follows the
same rule as spec 002's settings, so `MEDIAPP_CONFIG_DIR` moves it too. One
log per running app; a second copy of the app appends with shared access.

### Closing the app (R25 to R27, R29, R31)

The app crate switches from `Builder::run(context)` to
`Builder::build(context)?.run(|app, event| ...)`.

- **Close request with no active job (R27):** the window closes.
- **The question channel.** At start the interface calls the app's own
  command `close_watch(channel)` with a `tauri::ipc::Channel`; the core
  sends `{ open: n }` and `{ count: n }` on it. App commands need no
  capability file; events would (listen is a plugin command).
- **State machine** (plain Rust, clock injected, tested without a window):

| State | Event | Next and action |
|---|---|---|
| Idle | close, no active job | Exit |
| Idle | close, jobs active | Asking (not shown): restore, show and focus the window, send `open` |
| Asking (not shown) | `close_question_shown` | Asking (shown) |
| Asking (not shown) | 5 s pass | Timed out: keep working |
| Asking (shown) | close request | Bring the question forward; nothing else |
| Asking (any) | count changes | Send `count` (zero shows the finished text) |
| Asking (any) | answer keep | Idle |
| Asking (any) | answer quit | Quitting |
| Timed out | `close_question_shown` arrives late | Asking (shown) |
| Timed out | close request | Quitting, without asking |
| Timed out | active jobs reach zero | Idle |
| Quitting | (none) | End every child at once (`TerminateJobObject`), cancel every job, wait at most 2 s for in-app steps and file removal, then exit the process; under 3 s in all (R26) |

- **Session end and every exit (R29, R31).** tao handles `WM_ENDSESSION` on
  its own hidden window and then calls `process::exit`; Tauri reports it as
  `RunEvent::Exit`. The `run` callback does, synchronously on that thread
  and within 2 s: end every child, cancel every job, remove their files. A
  normal exit passes through the same callback with nothing left to do.
  `WM_QUERYENDSESSION` needs nothing (Windows allows the shutdown). T1
  confirms this on the real executable.

### The close question (interface)

- `src/shell/CloseQuestion.svelte`: a `<dialog>` opened with `showModal()`.
  The component handles Escape and the `cancel` event itself (both mean keep
  working) and puts focus on "Keep working" when it opens, so jsdom tests can
  check them with `showModal` stubbed. `App.svelte` calls `close_watch`,
  opens the dialog on `open`, updates on `count`, and calls
  `close_question_shown` once it is on screen.
- Text: separate keys for one job and several (`closeQuestion.one`,
  `closeQuestion.other`), the finished text, and a small helper that puts
  the number in; both dictionaries keep the same keys (S002-R11).
- Design: a scrim colour (`--scrim`) per look in `src/design/`, the dialog's
  pairs added to `pairs` (text on raised surface, accent text on accent,
  focus on raised surface), and button styles in `base.css`: additive
  changes to spec 002's files, made under this spec.
- `jobFailureText(failure, language)` turns a job's reason code, step and
  file into text from the dictionaries, so it follows the language in effect
  (R21); with no file it names none.

## Modules

| Part | Where | Requirements |
|---|---|---|
| Format types, read, check, write; capability descriptions | `crates/workflow` | R1, R3 to R7, N4 |
| Engine contract, registry | `crates/engine` | R2, R10, R12, R28 |
| Scheduler, job and batch records | `crates/engine` | R8 to R11, R13 to R21 |
| File reservation and removal | `crates/engine` | R15, R18, R21, R24, R28 |
| Child program helper and platform code | `crates/engine` | R12, R22, R29, N2 |
| Log | `crates/engine` | R23 |
| Test engines, test program (feature `test-steps`) | `crates/engine` | R30 and every test |
| Queue in the app, close state machine, exit callback, commands | `src-tauri` | R25 to R27, R29, R31 |
| Close question, failure text, design values | `src/shell`, `src/App.svelte`, `src/i18n`, `src/design` | R21, R25, N3 |
| Format document | `docs/formats/workflow.md` | N4 |

## Data model

### Workflow file (format version 1)

JSON, UTF-8, LF line ends, two-space indent, a final newline. The top keys
are written in the order below; every object with free keys (`settings`, a
step's `inputs`) is written with its keys sorted. Unknown keys are refused.

```json
{
  "format": "mediapp-workflow",
  "version": 1,
  "readableBy": "0.1.0",
  "name": "Half speed",
  "inputs": [
    { "id": "source", "name": "Video", "kind": "video", "files": "one" },
    { "id": "factor", "name": "Speed", "kind": "number", "default": 0.5 }
  ],
  "steps": [
    {
      "id": "speed",
      "capability": "video.speed",
      "inputs": { "video": { "input": "source" } },
      "settings": { "factor": { "input": "factor" } }
    }
  ],
  "results": [{ "id": "video", "from": { "step": "speed", "result": "video" } }]
}
```

- `format`, `version` and `readableBy` are frozen for every later version:
  a newer file is refused from them alone, naming `readableBy` (R6).
- Ids are unique within `inputs`, `steps` and `results`; a duplicate is
  refused naming the id (R5).
- A setting is `{"value": v}` or `{"input": id}`; a setting left out takes
  the capability's default (R1). A step input is `{"input": id}` or
  `{"step": id, "result": name}`. A workflow input's `default` only fills a
  form; an input with no default and no value is a missing required input
  (R5).
- Kinds: `image`, `video`, `animation`, `audio`, `text`, `number`; a file
  kind has `"files": "one" | "several"`, also on the capability's inputs and
  results, and connections check both kind and one/several (R5).
- Numbers: `serde_json` with its `float_roundtrip` feature (a feature, not a
  new package; through feature unification it applies to the whole app).
  Integers are written without a fraction, other numbers in the shortest
  form that reads back exactly; NaN and infinity are refused. Writing uses
  typed structures and sorted maps, never `serde_json::Value`'s map order
  (R3).
- Later versions: version 1 stays readable through the in-memory upgrade.
  Bumps are expected at S018 (form labels), S061 (ComfyUI) and S064
  (positions); refusing unknown keys makes each addition a new version
  (spec, "Rule for later format versions").

### Job record (memory only)

Job id, batch id, arrival number, workflow copy, values, state, steps done
of total, reserved paths, final results, failure (step, file, reason, engine
text), start and end times, per-step ready-at and handed-off-at (R17, N1).

## Commands (core to interface)

| Name | Does | Requirements |
|---|---|---|
| `close_watch` | Registers the channel the core uses to open and update the question | R25 |
| `close_question_shown` | The interface reports the question is on screen | R26 |
| `close_answer` | `quit` or `keep` | R25, R26 |

No command submits work yet: the first front door is spec 010. All are the
app's own commands, so no capability file is needed. `tests/interface/core.ts`
gains the three commands and a fake channel.

## Decisions

| Decision | Why | Alternative rejected |
|---|---|---|
| JSON for the workflow format, `float_roundtrip` on | Text, documented, already a dependency; exact numbers give stable bytes | YAML or TOML: another dependency and more ways to write the same thing |
| Refuse unknown keys | An older app never drops data it does not know; any addition raises the version | Keep unknown keys: harder to give the same bytes, hides typos |
| Settings as `{"value"}` or `{"input"}` | A structured setting (a crop box, an embedded ComfyUI graph) never needs a new spelling | Bare literals: an object literal could not be told from a reference |
| Threads and channels, no async runtime | Work is processes and blocking file I/O; easy to test with fixed timing | Tokio: heavier, shares Tauri's runtime |
| One scheduler thread owning all state | Order and limits decided in one place; no locks around the queue | Shared state behind a mutex |
| Progress tick every 250 ms | Inside 2 to 10 a second with margin; repeats values for silent steps | Forward every engine report: no upper bound |
| Exclusive-create reservation of every file | The app alone can clean up after a crash, and can never delete a file it did not create | Announce by path: a mistaken path could delete a user's file |
| Job object on Windows, death signal plus parent check on Linux, closed input on every system | Children end even if the app crashes | A watchdog program: one more process, still racy |
| Session end in `RunEvent::Exit` | That is where tao and Tauri deliver it, just before exiting | Subclassing the window: can lose the race to tao's own exit |
| Channel for the close question | App commands need no capability; events need `core:event` permissions | Events plus a capability file |
| Test engines behind the `test-steps` feature, on only through dev-dependencies | The shipped build cannot contain them (R30) | A run-time switch: the code would ship |

## New dependencies

None. `serde` and `serde_json` are already used (`float_roundtrip` is a
feature of `serde_json`). `libc` is already in the lockfile through Tauri and
becomes a direct dependency of `mediapp-engine` on Linux and macOS (MIT or
Apache-2.0). Windows calls are declared by hand, as spec 002 did.
`npm run licenses` is run and `third_party/inventory.json` committed if it
changes.

## Test strategy

Test engines (feature `test-steps`, enabled for tests through the
dev-dependencies of `mediapp-engine` and `src-tauri`; test functions carry
no cfg other than `cfg(test)`, so the spec check counts them):
`test.wait` (set time, percentage or working), `test.write` (reserves and
writes files), `test.fail` (chosen reason, optional secret echo),
`test.hang` (honours cancel, or ignores it when told), `test.join` (merges
inputs), one capability of each kind of work, and `mediapp-test-step`, a
program (`required-features = ["test-steps"]`) that runs the same steps as a
separate process, can crash, start a grandchild, and report its own
priority. A second test engine registers the same capabilities (R2). The
R29 test uses a `mediapp-test-step` mode that starts another copy through
the engine and is then killed.

Timing tests use the scheduler's own timestamps. The spec's values are
asserted locally; CI uses a wider bound, set in one place. There is no
automatic rerun.

| Requirement | Tests | Level |
|---|---|---|
| R1, R4 | `s003_r1_workflow_inputs_have_name_and_kind`, `s003_r1_left_out_setting_takes_capability_default`, `s003_r4_branch_merge_and_several_results_run` | Rust |
| R2 | `s003_r2_engine_swap_keeps_workflow_file` | Rust |
| R3 | `s003_r3_app_written_file_round_trips_bytes` (many generated numbers), `s003_r3_hand_written_file_same_meaning`, `s003_r3_format_document_example_reads` (N4) | Rust |
| R5 | `s003_r5_bad_workflows_refused_whole` (table: every case of R5, duplicate ids, unknown key, object literal setting, kind and one/several mismatch, unavailable engine; no job queued, one message naming the place) | Rust |
| R6, R7 | `s003_r6_newer_version_names_app_version`, `s003_r7_reads_version_1`, `s003_r7_bad_input_file_fails_only_its_job` | Rust |
| R8, R9 | `s003_r8_submit_answers_before_work_starts`, `s003_r8_job_keeps_its_copy`, `s003_r9_one_job_per_file_or_one_for_all`, `s003_r9_two_batching_inputs_refused`, `s003_r9_no_file_input_one_job` | Rust |
| R10, R11 | `s003_r10_limits_formula`, `s003_r10_limits_per_kind`, `s003_r10_order_within_kind`, `s003_r10_kinds_do_not_block_each_other`, `s003_r10_undeclared_kind_is_processor`, `s003_r11_independent_steps_run_together` | Rust |
| R12 | `s003_r12_child_runs_below_normal_priority` (skips itself where unsupported) | Rust |
| R13, R14 | `s003_r13_states_in_order`, `s003_r14_progress_rate_and_average`, `s003_r14_working_when_length_unknown`, `s003_r14_never_goes_backwards` | Rust |
| R15 to R17 | `s003_r15_only_final_results_remain`, `s003_r16_batch_summary`, `s003_r17_session_list` | Rust |
| R18, R19 | `s003_r18_cancel_within_one_second` (in-app and child), `s003_r18_step_ignoring_cancel_still_reported`, `s003_r18_late_reservation_removed`, `s003_r18_waiting_job_cancelled_stays_listed`, `s003_r18_cancel_at_finish_is_done_or_cancelled`, `s003_r19_cancel_batch_and_all` | Rust |
| R20 | `s003_r20_retry_goes_to_end_with_current_engines`, `s003_r20_retry_not_in_batch`, `s003_r20_old_job_unchanged_and_retryable`, `s003_r20_retry_missing_input_fails`, `s003_r20_only_failed_or_cancelled` | Rust |
| R21 | `s003_r21_failure_stops_job_others_continue`, `s003_r21_reason_codes`, `s003_r21_panic_is_other`; interface `s003_r21_failure_text_follows_language`, `s003_r21_failure_without_file` | Rust, interface |
| R22 | `s003_r22_crashed_child_is_step_failure` | Rust |
| R23 | `s003_r23_log_entry_and_size_limit`, `s003_r23_secret_never_logged` (secret in settings and in error text) | Rust |
| R24, R28 | `s003_r24_never_touches_inputs`, `s003_r28_reserve_refuses_existing_paths` (another job's input, an earlier result, any existing file, the same file spelled differently, a folder), `s003_r24_undeletable_file_logged` | Rust |
| R25 to R27 | Core state machine: `s003_r25_close_with_jobs_asks`, `s003_r25_close_while_shown_only_refocuses`, `s003_r26_quit_ends_within_3s` (with a step ignoring cancel), `s003_r26_no_answer_in_5s_keeps_working`, `s003_r26_late_shown_returns_to_asking`, `s003_r27_close_without_jobs`. Interface: `s003_r25_question_text_and_count`, `s003_r25_escape_keeps_working`, `s003_r25_focus_starts_on_keep_working`, `s003_r25_finished_text_at_zero` | Rust, interface |
| R29 | `s003_r29_children_end_with_app` (child and grandchild on Windows; child on Linux and macOS through the closed input) | Rust, per system |
| R30 | `s003_r30_release_knows_no_test_steps`: `cargo tree` for the app's normal build does not enable `test-steps`, and the release executable from `npm test` holds no `test.` capability id | Rust |
| R31 | `s003_r31_exit_cleans_up_without_asking` (the exit callback's work, called directly); the real shutdown in T1 and the manual pass | Rust |
| N1 | `s003_n1_targets` (1,000 jobs: submit under 100 ms, hand-off under 50 ms, cancel under 1 s, a queue call answered under 100 ms while full) | Rust |
| N3 | Interface tests in both languages, contrast pairs in the four looks (S002-N1 test), keyboard and Narrator in the manual pass | Interface, manual |

## Risks and unknowns

| Risk | Plan |
|---|---|
| `RunEvent::Exit` at session end does not give enough time | T1: run the release build, trigger a shutdown through the Restart Manager, check the log and files. If short, end children first (already the order) and log what was left. **T1 result (2026-12-14, Windows 11 Pro 10.0.26300, tauri 2.13.1, tao 0.38.0, throwaway release build, reverted):** the Restart Manager was pointed at the app's process only (`RmStartSession`, `RmRegisterResources` with the process, `RmShutdown`). `RunEvent::Exit` ran every time, 23 to 25 ms after `RmShutdown` was called, and the process exited with code 0 right after the callback returned. The Restart Manager waits for the callback: with `RmForceShutdown` a 30 s callback ran to its end, and a 120 s callback was ended by force after about 35 s; without the flag a 3 s callback ran to its end. A normal window close also went through the same callback (3 s callback, exit code 0). The 2 s budget fits. Not verified: a real shut down, restart or sign-out of Windows (not run, by rule); it stays in the manual pass. |
| Nested job objects (some terminals, CI) | Allowed since Windows 8; T1 checks on CI. **T1 result (2026-12-14, this machine):** the app, started from a shell that runs inside a job, reported itself in a job (`IsProcessInJob`); `CreateJobObjectW`, "kill on job close" through `SetInformationJobObject` and `AssignProcessToJobObject` on a child all succeeded. The child (`cmd`) and its grandchild (`ping`, with its `conhost`) ended when the app ended through the Restart Manager, through a normal close, and when killed by force (`Stop-Process -Force`). Not verified on CI: the R29 test (T7) runs there. |
| Timing tests on slow CI runners | Wider CI bound in one place; reference values asserted locally and measured before release. |

## Tasks (outline; `tasks.md` follows approval)

T1 exit and session-end experiment, job object check; T2 workspace and
format crate with the format document; T3 capability descriptions and
checking (R5); T4 engine contract, registry, test engines; T5 scheduler,
limits, progress, records; T6 cancel, failure, reservation, retry, log; T7
child program helper and test program; T8 queue in the app, close state
machine, exit callback; T9 close question, failure text, design values; T10
N1 measurements, self-check, validation.

## Rollout

One pull request from `s003/engine` after the spec and plan commits. Nothing
reaches users: no front door submits work until spec 010.
