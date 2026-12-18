# Spec 010 · Plan

| | |
|---|---|
| **Spec** | `specs/010-quick-drop/spec.md` (Approved 2026-12-14, D-046; amended 2026-12-14: R10, R12, N6) |
| **Status** | Approved (2026-12-14, by the owners; D-047) |
| **Approved by** | The owners, in chat, after one review (D-047) |
| **Created** | 2026-12-14 |

HOW the approved spec is built. Every part names the requirements it covers.
Points the spec cannot meet as written are marked `[NEEDS CLARIFICATION]`
and collected under "Open questions" at the end; the plan cannot be
approved while they are open.

## Constitution check

| Article | How this plan respects it |
|---|---|
| II. Originals are never touched | Reading opens files read-only and runs ffprobe through a context that refuses every reservation, so it can create no file. Conversions write only through spec 004 (`name.<ext>`, `name (2).ext`, never in place). Clearing the waiting files or the batches only forgets them. "Open" and "Show in folder" only hand an existing result to the system. |
| III. Local first | Nothing uses the network. The file and folder pickers are the system's own dialogs. Network drives are read through their paths like any file (S005-R11 still refuses protocols). |
| IV. One engine | Every conversion is a one-step `media.convert` workflow submitted to the queue. Reading is inspection, not processing: it writes nothing and is kept outside the queue because S010-R11 says so; it still goes through the engine registered for `media.probe`, and waits for that engine only through `Engine::available` and its reason code, never through FFmpeg by name, and never from the interface. This is an additive change to the S003 engine contract, confirmed by the owners (Q5, D-047). |
| VI. The interface never waits | The window thread only forwards drag events; listing folders, reading and submitting run on core threads. Reading has a pool, a 10 s timeout that also frees the place of a file whose opening hangs, and a stop. Notices to the interface are coalesced to at most ten a second. |
| VII. Cross-platform | Windows 11 is the supported system, as in S002 and S003; S010-N6 states that macOS and Linux are never blocked and the one fallback ("Show in folder" opens the folder without selecting the file). The two system-specific rules of taking (hidden files, R8; the comparison key, R7) sit behind one small `platform` module, as `child.rs` keeps its process code; the two plugins cover the three systems. |
| VIII. Engines are replaceable | Quick Drop names the capabilities `media.probe` and `media.convert` and takes their engines from the registry. The kinds and the conversion table come from spec 005's capability rules. Reason codes come from the engine's `Unavailable`, not from a concrete engine type. |
| X. Clean licences | Two Tauri plugins, both Apache-2.0 OR MIT, with their crates checked by `npm run licenses` and recorded in the inventory. |
| XI. One design system | The screen and the destination question use spec 002's shared values; the few values they add go into `src/design/` with their contrast pairs. Both languages, both themes and colours, keyboard and visible focus. |
| XIII. Smallest thing | No virtual lists, no history, no settings, no recipe tiles, no pad. One action family. No Unicode normalization crate (an accepted limit, see the risks). Pure functions for every rule, tested without a window. |

**Exceptions:** none.

## Approach

Quick Drop is split along the line the earlier specs drew: the core (Rust,
in `src-tauri`) owns everything that touches files, the queue and the
operating system; the interface (Svelte) draws what the core reports and
sends the user's choices back.

```
OS drag and drop ──► window event (core) ──► taking ──► reading pool ──► cards
"Choose files" ──► dialog plugin (core) ──┘              │
                                                         ▼
card picked ──► submit to the queue ──► batches ◄── queue events
                                          │
                     destination question, retries, summaries
                                          │
                     one Channel ──► interface state ──► screen, announcer
```

All of Quick Drop's state (waiting files, reading, batches, the question
line) is one `QuickDrop` value behind one `Mutex` in the core. Every
command, the reading coordinator and the queue follower take that lock for
each change. The queue's own calls (`submit_workflow_with`, `retry_with`,
`cancel`, `job`) never wait for Quick Drop, and the queue's watch channel
is unbounded, so holding the lock across one of those calls cannot
deadlock.

### Getting files in (R2 to R6)

- **Drag and drop.** Tauri delivers the operating system's drag events for
  the window as `WindowEvent::DragDrop(DragDropEvent::{Enter, Over, Drop,
  Leave})`, the paths included, in the core's `on_window_event`. They are
  handled there and not with the interface's `onDragDropEvent`, because
  listening from the page needs the `core:event` permissions and a
  capability file, which the app does not have (the same reason S003 chose a
  Channel). The window keeps Tauri's default `dragDropEnabled`, so the page
  never sees the file drag itself.
  - `Enter` with at least one path and no question open (R5): the core sends
    `{ drag: "enter" }`. An `Enter` with no path (text or a link dragged from
    another app) is ignored: out of scope.
  - `Leave`: `{ drag: "leave" }`, only if `enter` was sent.
  - `Drop` with no question open: the paths go to taking; the core sends
    `{ drag: "drop" }`. With a question open the drop is ignored, and a
    `leave` is sent if an `enter` was, so the screen returns to what it was
    (R5).
  - "A question is open" is one function of the core: the close state of
    S003 is `Asking` or `Quitting`, or a destination question is open (R22).
- **Choose files (R2).** `tauri-plugin-dialog`, used from Rust only:
  `app.dialog().file().set_parent(&window).pick_files(callback)` inside the
  async command `quick_drop_choose`, so the window thread never waits. Being
  parented, the dialog is modal: the main window takes no drop while it is
  open. The chosen paths go to taking like a drop. A cancelled dialog adds
  nothing.
- **No capability file.** Both plugins are registered with `.plugin(...)`
  and called only from the app's own commands. The page is granted none of
  their permissions, so it cannot open a dialog or a file by itself.

### Taking (R6 to R9) — `src-tauri/src/quick_drop/taking.rs`, `platform.rs`

A pure module over `std::fs`, run on the Quick Drop worker thread, never on
the window thread (a folder on a slow drive may take long to list):

- Each item is looked at with `symlink_metadata`, so a link is never
  followed (R7). A folder (not a link) is listed one level deep with
  `read_dir`; every entry whose `DirEntry::file_type()` is not a folder is
  taken as a file, links included, as given. Subfolders are not entered
  (R6). Any other item, a link to a folder included, is taken as a file as
  given; reading then finds it not usable (R10, edge cases).
- **Platform rules behind one module.** `src-tauri/src/quick_drop/platform.rs`
  offers two functions, `is_hidden(&DirEntry) -> bool` and
  `key(&Path) -> OsString`, with one `cfg` implementation per system;
  `taking.rs` has no `cfg` of its own.
  - Hidden and system files (R8), only inside a dropped folder: on Windows
    the entry's attributes from `MetadataExt::file_attributes()` (which does
    not follow links) with `FILE_ATTRIBUTE_HIDDEN` (0x2) or
    `FILE_ATTRIBUTE_SYSTEM` (0x4); on macOS and Linux a name starting with a
    dot. A hidden file dropped by itself is taken.
  - The comparison key (R7), below.
- A folder `read_dir` refuses is one waiting file, not usable, "file cannot
  be read", named by the folder's path (R9). An entry that fails during the
  listing is the same, named by its path.
- One take that finds no file at all (a folder with only subfolders) says
  so: the notice carries `noFileFound`, shown until the next drop (edge
  case).
- **Taking once (R7).** Every path is made absolute lexically with
  `std::path::absolute` (on Windows `GetFullPathNameW`, which resolves `.`
  and `..` and never touches a link). Its key for comparison follows the
  system (S004-R3, S004-N2): on Windows the path upper-cased with
  `LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_UPPERCASE)` (invariant, so no
  Turkish-i surprise; close to the table NTFS uses), declared by hand as
  spec 002 did; on macOS lower-cased by Rust (the default APFS is case
  insensitive); on Linux the bytes as they are. A path whose key is already
  waiting is skipped. Keys are kept in a `HashSet`, so thousands of files
  cost nothing. Accepted limits, in the risks: Windows folders switched to
  case-sensitive, a share reached both by a mapped drive and by its UNC
  path, 8.3 short names, and on macOS one name written in composed (NFC)
  and decomposed (NFD) Unicode.

### Reading (R10 to R15) — `src-tauri/src/quick_drop/reading.rs`

Not a job of the queue (R11); it never appears in `Queue::jobs()` or in
`Queue::active()`, which is what the close question counts.

- **Through the engine, outside the queue.** The engine crate gains
  `StepContext::outside_queue() -> (StepContext, Stop)`: a context with its
  own cancel flag that `Stop::stop()` sets, whose `child()` works as in a
  step (below normal priority, no window, tied to the app, stopped within
  300 ms) and whose `reserve`, `output` and `scratch` always refuse. The
  reader takes the engine registered for `media.probe` from
  `queue.registry()` and calls `Engine::run` with a `StepRun` holding the
  file and that context. The answer is S005-R4's JSON, read into
  `mediapp_ffmpeg::MediaInfo`. This is additive to S003-R28, confirmed by
  the owners (Q5, D-047).
- **Pool.** One coordinator thread keeps at most `P = min(8, max(2,
  logical processors))` files being read at once. Reading is mostly waiting
  for a program to start and for the disk, so it does not use the queue's
  processor limit (two on a four-thread reference machine would miss N1).
  Files are read in the order they were taken; a drop during reading adds
  to the same pool.
- **One thread per file being read, which can be abandoned (R13).** The
  coordinator reads each file on its own short-lived thread (named, with a
  256 KiB stack). That thread opens the file and calls `Engine::run`, and
  sends its answer, tagged with the file's id and the waiting set's
  generation (below), to the coordinator. A system call that never returns
  (a cloud file not on the disk blocks `File::open`, here and in the
  engine's `input_file`) can then hold only that thread: at the timeout the
  coordinator stops the file's context (ending any ffprobe within 300 ms),
  counts the file as not usable with "file cannot be read", frees its place
  in the pool and forgets the thread. An abandoned thread does not count
  against `P`; if it ever returns, its answer is dropped because its file is
  no longer being read.
- **Opening first.** Before the probe, the file's thread opens the file
  with `File::open` and checks it is a file. Failing that (missing, no
  access, path too long, a locked file) gives "file cannot be read". A file
  that opens but that the probe refuses, or that holds no picture and no
  sound, or whose picture cannot be decoded, is "not usable". This is how
  R10's "otherwise not usable", R13 and the edge cases ("a shortcut file is
  not usable", "a path longer than the system allows: file cannot be read")
  fit together.
- **Timeout (R13).** Ten seconds from the moment a file's thread starts
  (not while it waits in the pool). The value is one constant; tests pass a
  shorter one, and an opener that blocks for chosen paths, through the
  reader's config.
- **Generations.** The waiting set has a generation number, raised by
  Clear. Each waiting file has an id. An answer whose generation is not the
  current one, or whose file is no longer being read (stopped, cleared,
  timed out), is dropped without touching the files or the `read` and
  `total` counters.
- **Stop (R12, as amended).** Stop sets the flag of every running context
  and takes every file not yet read out of the waiting files: those queued
  in the pool, those being read, and those waiting for the engine (R14).
  Their keys leave the taken set, so a later drop can add them again. The
  files already read stay, and the cards are made for them (R16).
- **Clear (R15).** Stops the same way, raises the generation, then forgets
  every waiting file; nothing on disk is touched.
- **Waiting for the engine's check (R14, N3).** The FFmpeg engine checks its
  programs in the background at start (S005-R3), hashing about 90 MB. A drop
  in those first moments must not be told "unavailable". Before the first
  probe of a drop, the coordinator asks `registry.available("media.probe")`
  every 100 ms while its reason code is `checking`, for at most 10 s. If it
  is then available, reading starts. If not, the notice carries
  `readingUnavailable` with the reason code in place of the cards; the
  files stay waiting, unread, and none is called not usable (R14). While
  files wait like this the coordinator asks again every second and at every
  new drop; as soon as the engine is available, reading starts by itself
  and the notice is refreshed. No concrete engine type is kept by the app
  for this.
- **Reason codes.** `Unavailable` (in `mediapp-workflow`) gains a `code`:
  `checking`, `missing`, `cannot-run`, `other-version`, `changed` and
  `other`, set by the FFmpeg engine, and `no-engine`, set by the registry
  when no engine runs the capability. The interface shows the reason in the
  user's language (S002-R11); the English text goes to standard error as
  now. This is a run-time type, not part of the workflow file format. It
  adds to S005-R3, confirmed by the owners (Q6, D-047).
- **Counter (R12).** The notice carries `read` and `total`; `total` grows
  while folders are still being listed.

### Kinds and cards (R10, R16 to R18, R20) — `src-tauri/src/quick_drop/cards.rs`

Pure functions over `MediaInfo` and the file's path, tested with tables.

- **S005-R4 amendment: more than one frame.** `media.probe` runs a second,
  short ffprobe when the file has a picture stream that is not an attached
  cover: `-select_streams V -count_frames -read_intervals %+#2 -show_entries
  stream=index,nb_read_frames`, with the same local-file options as the
  first run (S005-R11). It decodes at most two frames of each picture
  stream, and each `StreamInfo` of a picture gains `several_frames: bool`.
  A picture stream that decodes no frame makes the probe fail with "file
  cannot be read" (S005-R8), which Quick Drop shows as not usable.
  - Why a second run: counting in the first run with `%+#2` counts packets
    of every stream together, so in a Matroska file with sound the video
    got one of the two packets and a video was read as one frame. Selecting
    `V` (pictures, attached covers excluded) counts per picture stream.
    Measured on this machine on 2026-12-14 with the then pinned FFmpeg
    8.1.4: one-frame GIF 1, ten-frame GIF 2, MP4 and MKV with sound 2,
    one-frame MP4 1, PNG, JPG and still WebP 1, APNG 2, an MP3 with a cover
    no picture stream; a 4K HEVC file took 0.11 s. Confirmed by the review.
    On 9.1 (T0) `ffprobe` gives no frame count for animated WebP in the
    first run (`N/A`), so this second run is also what counts its frames;
    T2's tests run on 9.1.
  - The wording to add to S005-R4 at implementation time: "THE APP SHALL
    offer a capability that reads a media file and gives its duration, its
    container, and for each stream its kind (video, audio, other), codec,
    and for video its width, height, frame rate and whether it has more
    than one frame." Its changelog line: "2026-12-14: R4 reports whether a
    picture stream has more than one frame, for spec 010 (D-046)."
  - Spec 005's own conversion rules do not change: `MediaInfo::kind()` and
    `allowed()` stay as they are.
- **Kind (R10, as amended).** Picture streams are the video streams that
  are not attached covers (as S005 already treats them). Sound streams are
  the audio streams.
  - Exactly one picture stream without `several_frames`, and no sound:
    image.
  - A container `gif`, `webp_anim` or `webp_pipe` whose one picture
    stream has `several_frames`: animation. With the pinned FFmpeg 9.1
    (T0, D-047) an animated WebP reads as container and codec `webp_anim`;
    a still WebP stays `webp_pipe` with codec `webp` (Q1).
  - Any other picture stream, a one-frame picture with sound included (a
    cover track in an MP4 or M4A): video. S005's own `kind()` also calls
    these video, so their cards are the container formats too.
  - No picture and at least one sound stream: audio.
  - Otherwise not usable.
- **The file's own format (R17).** A file is already in a format only when
  both hold: its extension (compared without case) is that format's own
  (`mp4`; `mov`; `webm`; `mkv`; `gif`; `png`; `jpg` or `jpeg`; `webp`), and
  its content is of that format's family:
  - MP4 and MOV: container `mov,mp4,m4a,3gp,3g2,mj2`;
  - WebM and MKV: container `matroska,webm`;
  - GIF: container `gif`, or an image reader with codec `gif`;
  - PNG: container `apng`, or an image reader (`image2`, `*_pipe`) with
    codec `png` or `apng`;
  - JPG: an image reader with codec `mjpeg`;
  - WebP: container `webp` or `webp_anim`, or an image reader with codec
    `webp`.
  So `.m4a`, `.m4v`, `.3gp` and an MP4 without an extension keep the
  "Convert to MP4" card, `.mka` keeps "Convert to MKV", and a PNG named
  `.jpg` keeps both the PNG and the JPG cards (S004-R10 then names a clash
  `name (2).jpg`). Any other container has no format of the eight, so no
  card is removed for it.
- **Cards (R16).** For each format of `mediapp_ffmpeg::FORMATS`, in that
  order (MP4, WebM, MOV, MKV, GIF, WebP, PNG, JPG): the usable files it
  applies to are those whose kind allows it by S005-R5's table, that are not
  already in it (R17), and for which spec 005's own `allowed(info.kind(),
  format)` is true too. The last test guarantees that no card ever offers a
  conversion the engine would refuse. A card is sent with `applies` and
  `usable`; the interface shows "n of m files" when they differ. Each set of
  cards carries the waiting set's `revision`, raised whenever the waiting
  files change.
- **Files without a card (R18).** Each with one reason: `cannot-read`,
  `not-usable` or `no-action` (usable, but every card is ruled out, for
  example by R17).
- **Unavailable card (R20).** When `registry.available("media.convert")`
  answers unavailable at the moment the cards are made, every card carries
  `unavailable` with the reason code; the interface shows it and a click
  only says why. The core checks again when a card is picked (below).

### Batches (R19, R21 to R35) — `src-tauri/src/quick_drop/batches.rs`

Quick Drop keeps its own list of batches for the session (R33), because a
batch here is not the same as a batch of the queue: a single-file submission
makes no queue batch (S003-R9), and a retry is a job outside its old batch
(S003-R20) that R32 counts in place of the one it retried.

- **Pick (R19 to R21).** `quick_drop_pick(format, revision)`, under the
  Quick Drop lock:
  - Refused with the code `reading` while any waiting file is not read
    (being read, queued, or waiting for the engine), and with the code
    `changed` when `revision` is not the current one; the waiting files
    and the cards stay, and the interface shows the current ones. So a pick
    can never silently drop files that are still being read.
  - Refused with the engine's reason code when
    `registry.available("media.convert")` answers unavailable now (R20),
    even if the cards were made when it was available.
  - Otherwise it builds the one-step workflow in memory (one
    `media.convert` step with the setting `format`, one workflow input
    `source` of kind video that takes one file, which is how spec 005
    describes any media file) and calls `Queue::submit_workflow_with` with
    `Value::Files` of the files the card applies to and no destination, so
    the queue makes one job per file (S003-R9).
  - On success, still under the lock, it adds the Quick Drop batch with one
    slot per job, keeps the queue batch id when there is one, then
    **reconciles**: it reads `queue.job(id)` for every new job and applies
    its state. Then it empties the waiting files and answers the batch id.
  - On a refusal of the queue (S003-R5) it answers the reason code and
    keeps the waiting files and the cards (R21).
- **Slots.** A Quick Drop batch is a list of slots, one per source file;
  each slot points at its current job and keeps its earlier jobs. A retry,
  by the user (R31) or by the destination rule (R23), points the slot at
  the new job. Counts (R27) and the summary (R32) are made from the slots'
  current jobs, so a retried job is counted in place of the job it retried.
- **Following the queue.** One thread reads `queue.watch()` and takes the
  Quick Drop lock for each event. A `State` event of a job that is a slot's
  current job updates that slot; on `failed` the core reads `queue.job(id)`
  for the failure, on `done` for the result path. `Progress` events are kept
  per job. `BatchEnded` of the queue is not used. Because a pick and a retry
  register their jobs under the same lock before the follower can handle
  any of their events, and reconcile with `queue.job` right after, no event
  of a Quick Drop job is lost, even when a job fails before `submit` or
  `retry` has returned. A slot's state only moves forward (waiting, running,
  ended), so an older event handled after the reconcile changes nothing.
- **Destination question (R22 to R25).** Per batch, two separate things:
  `destination: Option<PathBuf>`, the folder the user gave, and `asking:
  None | Queued | Open | Answered`, whether the question was asked. A
  failure of a retry never changes `destination`.
  - A slot's current job fails with `CannotWrite`, the batch has no
    destination and `asking` is `None`: the batch joins the question line,
    once (`Queued`) (R22).
  - The line opens one question at a time (R25): `{ question: { batch,
    folder } }`. The folder is the first such job's source folder, where
    its output was meant to go (S004-R1); `Failure.file` is not used for
    it, because a clash at reservation (`ReserveError::Exists`) names a
    file there, not a folder.
  - `destination_choose(batch)`: ignored unless `batch` is the open
    question. The core opens the system's folder picker (`pick_folder`,
    parented, modal). A folder given: `destination` is set, `asking`
    becomes `Answered`, every slot whose current job failed with
    `CannotWrite` is retried with `Queue::retry_with(job, Some(folder))`,
    the question closes and the next opens (R23). No folder (the picker was
    closed): the question stays open.
  - `destination_decline(batch)`, or Escape: ignored unless `batch` is the
    open question. `asking` becomes `Answered` with no destination; the
    jobs stay failed and the batch is never asked again (R24).
  - A later `CannotWrite` failure of a slot's current job in a batch with a
    destination: when that job ran without the destination
    (`JobRecord.destination` is not the batch's), it is retried with it,
    without asking (R23); when it ran with it, it stays failed (R24). The
    destination stays set for the batch either way, so other slots still
    get the silent retry.
  - Jobs whose folder can be written are never touched: they keep their
    source folder (R23, S004-R1).
- **Cancel (R28).** One job: `Queue::cancel` on the slot's current job. A
  batch: `Queue::cancel_batch` on its queue batch when it has one, then
  `cancel` on every slot's current job that is waiting or running and is
  not in that queue batch (a retry, or a single-file batch). "Everything":
  the same for every Quick Drop batch, not `cancel_all`, so later front
  doors (the pad, S019) are not cancelled from this screen.
- **Retry (R31).** `quick_drop_retry(job)` acts only when `job` is a slot's
  current job and is failed or cancelled; anything else (an earlier job of
  the slot, a job already retried, a second click) is ignored and answers
  the slot as it is. It calls `Queue::retry_with(job, destination)`, where
  `destination` is the batch's when the job failed with `CannotWrite` and
  the batch has one, and otherwise none, which keeps the job's own
  (S003-R20). The new job is registered on the slot and reconciled under
  the lock, as for a pick. The destination rule uses the same function, so
  a slot never gets two new jobs for one failure.
- **Clear ended (R34)** forgets the batches whose slots have all ended. The
  queue's own session list (S003-R17) is unchanged; no file is touched.
- **Open and Show in folder (R29, R30, N6).** `tauri-plugin-opener`, from
  Rust: `open_path(result, None)` and `reveal_item_in_dir(result)`. The
  commands take a job id, never a path, so the page can only open results
  of its own jobs. Before handing over, the core checks the result with
  `symlink_metadata`; missing, it answers `notFound` and the interface says
  "file not found" (R30). If `reveal_item_in_dir` answers an error on macOS
  or Linux (a file manager that cannot select a file), the core opens the
  result's folder with `open_path(folder, None)` instead (N6); on Windows
  an error is reported as it is.

### Notices to the interface — one `Channel`

`quick_drop_watch(channel)` is called by the interface at start, before
`app_ready` (N3), like `close_watch`. The answer is a snapshot of the whole
Quick Drop state, so a reloaded page in development starts complete. After
that, the core sends:

| Notice | When | Requirements |
|---|---|---|
| `drag` (`enter`, `leave`, `drop`) | Window drag events, no question open | R3 to R5 |
| `waiting` (`revision`, `read`, `total`, `reading`, `noFileFound`, `readingUnavailable`, `cards`, `withoutCard`) | Waiting files changed; at most every 100 ms while reading | R6 to R18, R20 |
| `batchAdded` (id, format, slots with source path, name and folder) | A card was picked | R19, R26, R35 |
| `jobs` (slot updates: job id, state, progress or working, result name, failure reason) | Coalesced, at most every 100 ms | R26 to R31 |
| `batchEnded` (done, failed, cancelled) | All slots of a batch ended, again after a later retry ends | R32 |
| `question`, `questionClosed` | Destination question line | R22 to R25 |

Every count the interface shows comes from these. Messages carry reason
codes, never English text, so the language of the moment is used when they
are shown (S003-R21).

### Commands

| Command | Does | Requirements |
|---|---|---|
| `quick_drop_watch` | Registers the channel, answers the snapshot | all, N3 |
| `quick_drop_choose` | Opens the multi-file picker, takes what is chosen | R2, R6 |
| `quick_drop_stop_reading` | Stops reading; unread files leave the waiting files | R12 |
| `quick_drop_clear_waiting` | Stops reading and forgets the waiting files | R15 |
| `quick_drop_pick` | Starts a card's action as one batch, or answers the refusal (`reading`, `changed`, the engine's code, the queue's code) | R19 to R21 |
| `quick_drop_cancel` | One job, one batch, or every Quick Drop job | R28 |
| `quick_drop_retry` | Retries a slot's current failed or cancelled job | R31 |
| `quick_drop_open`, `quick_drop_show` | Open a result, or show it in its folder; `notFound` | R29, R30, N6 |
| `quick_drop_clear_ended` | Forgets the ended batches | R34 |
| `destination_choose`, `destination_decline` | Answer the open destination question; any other batch id is ignored | R22 to R25 |

All are the app's own commands, so no capability file is needed.
`tests/interface/core.ts` gains them with a fake channel.

### The interface

- **Entries and opening screen (R1).** `entries.ts`: Quick Drop
  `available: true`; `OPENING_ENTRY = 'quick-drop'`.
- **Drag over another screen (R3, R4).** On `drag: enter` while another
  screen is shown, `App.svelte` draws Quick Drop over the content area as a
  layer and marks its entry current; the screen underneath stays mounted
  and is only covered, so the control that has the focus keeps it (an
  unmounted or hidden control would lose it). On `leave` the layer goes and
  the earlier entry is marked current again (R4). On `drop` Quick Drop
  becomes the screen; if the focus was inside the screen that closes, it
  goes to the Quick Drop entry, as choosing an entry would leave it
  (S002-R3). On Quick Drop itself, `enter` only marks the drop area ready.
- **The screen** (`src/screens/QuickDrop.svelte` and parts in
  `src/quickdrop/`), following the mockup's part 2: the whole content area
  is the drop place; at the top, the short text and "Choose files" (R2);
  while reading, "n of m files read", Stop and Clear (R12, R15); then the
  cards as a grid of buttons, "Convert to WebP" with "3 of 5 files" when not
  all (R16); the reason in place of the cards when reading is unavailable
  (R14); the refusal of a pick (R21); the files without a card with their
  reasons (R18); then the batches, with Cancel all and Clear ended. Recipe
  tiles, chips and the pad button of the mockup are out of scope.
- **A batch** is a `section` with a heading ("Convert to MP4 · 3 of 5
  ended"), Cancel batch, its summary once ended (R32), and its jobs. A job
  shows its source name, and its folder when another source in the list has
  the same name (R26, `src/quickdrop/names.ts`), its state, a `<progress>`
  (no value and the text "Working" when the length is unknown), and the
  actions of its state: Cancel; Open and Show in folder with the result's
  name (R29); the reason and Retry (R31). Every action's name includes the
  file name ("Cancel clip.mp4").
- **Unavailable card (R20)** is a button with `aria-disabled="true"` and the
  reason as its description, not a disabled button, so it stays reachable
  and its reason is read.
- **Destination question** (`src/quickdrop/DestinationQuestion.svelte`): a
  `<dialog>` opened with `showModal()`, built like the close question. It
  names the folder that cannot be written, and offers "Choose a folder…"
  and "Leave them failed"; Escape and the dialog's cancel decline (R24).
  Focus starts on "Choose a folder…" and returns, when it closes, to the
  control that had it.
- **Announcements (R36).** One `role="status"` live region (`aria-live`
  polite) in `App.svelte`, `src/shell/Announcer.svelte`, outside the
  screens, whose text is replaced. It says when reading ends ("12 files
  read; 3 actions"), when a batch ends (its summary), and when a job fails
  ("clip.mp4 failed: the folder cannot be written to"); failures in the
  same second are said together ("3 jobs failed"), so a thousand failures
  are not a thousand announcements. Focus never moves for it.
- **Focus to the new batch (R37).** When `quick_drop_pick` answers, the new
  batch's `section` (`tabindex="-1"`, labelled by its heading) gets the
  focus.
- **Texts.** Keys under `quickDrop.*` and `destination.*` in `en.ts` and
  `es.ts`, with `.one` and `.other` forms where a number is shown, as the
  close question does. The eight format labels are keys too (`format.mp4`
  is "MP4" in both). Every reason code above (`reading`, `changed`, the
  `Unavailable` codes) has a text in both languages. Numbers and
  percentages go through `Intl.NumberFormat` for `es-ES` or `en-US` (new
  `formatNumber` in `src/i18n/index.ts`). File names and paths are the
  user's data, not text of the app; `s002_r11_no_untranslated_text_on_screen`
  treats them so.
- **Design values.** Added to `src/design/` as S003 did: the drop area's
  ready border, the progress track and bar, and the text colours of done
  and failed, each with its pairs in `pairs` for the four looks (S002-N1).
  Motion: the ready state and the progress bar change without animation
  under reduced motion; contrast themes keep borders (S002-R32, R33).

### Spec 002 amendments (D-046), applied in T10

- **S002-R2**, its last sentence becomes: "With this spec and spec 010, the
  entries are Quick Drop and Settings."
- **S002-R3** gains: "A drag of files over the window brings Quick Drop
  without moving the focus (S010-R3)."
- **S002-R16** becomes "**S002-R16** (removed 2026-12-14) WHILE Settings is
  the only screen available in the build, THE APP SHALL open on Settings.
  Replaced by S010-R1." and its "Out of scope" line on Quick Drop stays.
- S002's changelog: "2026-12-14: spec 010 adds Quick Drop: R2 and R3
  amended, R16 removed (D-046)."
- Test changes, in the same task: `s002_r16_opens_on_settings` is deleted
  (the spec check fails on a test that names a removed requirement) and
  replaced by `s010_r1_opens_on_quick_drop`; in
  `tests/interface/shell.test.ts`, `s002_r2_only_available_entries_show`
  expects Quick Drop and Settings and the Make heading only;
  `s002_r18_focus_starts_on_current_entry` and
  `s002_r29_controls_have_names_and_states` expect Quick Drop as current;
  `s002_r13_…`, `s002_r15_…`, `s002_r19_…` and `s002_r27_tab_order_follows_layout`
  choose Settings first where they read its controls; in
  `tests/app/shell.test.ts`, `s002_r30_spanish_at_200_percent_fits` and
  `s002_r32_r33_motion_and_contrast_rules_apply` check Quick Drop too and
  open Settings by its entry.

### Spec 003 and 005 amendments, applied in T2 and T3 (Q5, Q6 confirmed, D-047)

- **S003-R28** gains, as the owners confirmed (Q5): "An engine can also be run
  by the app outside the queue, for reading that writes nothing (S010-R11);
  it then gets a context that refuses every file it would create, and stops
  when asked within the time of R18." Changelog: "2026-12-14: R28 lets the
  app run an engine outside the queue for reading, for spec 010
  (additive)."
- **S005-R3** gains, as the owners confirmed (Q6): "The reason is given as a
  code (checking, missing, cannot run, other version, changed, other), so
  that it is shown in the user's language." Changelog: "2026-12-14: R3
  gives its reason as a code, for spec 010 (additive)."
- **S005-R4**: the wording under "Kinds and cards", approved with D-046.
- Both additions only add; no existing test of S003 or S005 changes
  meaning. The owners' confirmation is recorded in `docs/DECISIONS.md`
  (D-047).

## Modules

| Part | Where | Requirements covered |
|---|---|---|
| FFmpeg pin moved to 9.1 (T0, D-047) | `third_party/binaries.toml`, `third_party/inventory.json`, `crates/ffmpeg/src/{locate,probe}.rs`, `tests/config/ffmpeg.test.ts` | R10 (animated WebP) |
| Frame count in the probe (S005-R4 amendment) | `crates/ffmpeg/src/probe.rs` | R10 |
| Context outside the queue; reason codes of `Unavailable` | `crates/engine/src/{contract,registry}.rs`, `crates/workflow/src/capability.rs`, `crates/ffmpeg/src/{lib,locate}.rs` | R11, R12, R14, R20 |
| Taking files: folders, links, keys | `src-tauri/src/quick_drop/taking.rs` | R6 to R9 |
| Platform rules: hidden files, comparison key | `src-tauri/src/quick_drop/platform.rs` | R7, R8 |
| Reading pool, per-file threads, timeout, stop, generations, counter | `src-tauri/src/quick_drop/reading.rs` | R10 to R15, N1, N2 |
| Kinds, own format, cards, files without a card | `src-tauri/src/quick_drop/cards.rs` | R10, R16 to R18, R20 |
| Batches, slots, destination line, summaries | `src-tauri/src/quick_drop/batches.rs` | R19 to R28, R31 to R35 |
| Drag events, question-open rule, commands, Channel, plugins, Show fallback | `src-tauri/src/quick_drop/mod.rs`, `src-tauri/src/lib.rs` | R2 to R5, R29, R30, N6 |
| Entries, opening screen, drag layer, announcer, focus | `src/shell/entries.ts`, `src/App.svelte`, `src/shell/Announcer.svelte` | R1, R3 to R5, R36, R37 |
| Screen and its parts, state mirror, names | `src/screens/QuickDrop.svelte`, `src/quickdrop/*` | R2, R12 to R37, N4 |
| Destination question | `src/quickdrop/DestinationQuestion.svelte` | R22 to R25 |
| Texts and numbers | `src/i18n/{en,es,index}.ts` | N5 |
| Design values and pairs | `src/design/tokens.ts`, `src/design/base.css` | N5 |
| Spec amendments | `specs/002-design-system/spec.md`, `specs/003-workflow-engine/spec.md`, `specs/005-ffmpeg-engine/spec.md` | S002-R2, R3, R16; S003-R28; S005-R3, R4 |
| Rust version | `Cargo.toml` (`rust-version` 1.92 to 1.94) | dependencies |
| Real-app tests | `tests/app/quick-drop.test.ts`, helpers in `tests/app/windows.ts` | S003-R25, R26, N5 |

## Data model

Nothing is stored. Quick Drop's state lives in the core's memory for the
session (R33) and is lost when the app ends; no file, setting or format is
added. The in-memory shapes:

- Waiting set: generation, revision, files.
- Waiting file: id, path as given, key, state (`queued`, `reading`, `read`,
  `cannot-read`, `not-usable`), `MediaInfo` when read, kind, own format.
- Batch: id, format, queue batch id when there is one, `destination`,
  `asking`, slots (source, current job, earlier jobs), ended flag.
- `MediaInfo` (S005-R4) gains `several_frames` on picture streams, in the
  JSON `media.probe` gives; older readers of that JSON ignore it.
- `Unavailable` gains `code`; a run-time type only.

## Decisions

| Decision | Why | Alternative rejected |
|---|---|---|
| Drag events handled in the core and sent on a Channel | App commands need no capability file; the core must also check that no question is open, and it already holds the close state | `onDragDropEvent` in the page: needs `core:event` permissions in a capability file, and the page would then send paths back to the core |
| Pickers with `tauri-plugin-dialog`, from Rust | Native multi-file and folder pickers on the three systems, modal to the window | Own Windows calls to `IFileOpenDialog`: COM by hand, and macOS and Linux would need their own code |
| Open and Show with `tauri-plugin-opener`, from Rust, with a fallback to opening the folder | Opens with the default app and selects the file in its folder on the three systems; N6's fallback where selecting fails | `ShellExecuteW` and `SHOpenFolderAndSelectItems` by hand: smaller on Windows, but three platform implementations to write and test |
| Reading through `Engine::run` with a context outside the queue | Respects R11 and article VIII: no FFmpeg name in Quick Drop, the engine's own cancel and child rules | Calling ffprobe from the app: a second way to run FFmpeg; a `media.probe` job in the queue: forbidden by R11 |
| Waiting for the engine by polling `available` and its code | Article VIII: no concrete engine type in the app; the same path serves R14 and R20 | Keeping `Arc<FfmpegEngine>` and calling `wait_checked`: names FFmpeg in the app |
| Reading pool of `min(8, max(2, logical processors))` | ffprobe runs are short and mostly wait; the queue's processor limit gives two readers on the reference machine | The processor limit of S003-R10 |
| One abandonable thread per file being read | A blocked `File::open` cannot be interrupted; abandoning its thread keeps R13's 10 s and frees the pool | Fixed reader threads: eight hung cloud files would stop all reading |
| One lock for all Quick Drop state; register and reconcile before releasing it | No queue event of a Quick Drop job is lost, even a failure before `submit` returns | Registering after `submit` returns: a fast failure is ignored and the slot waits forever |
| Pick refused while reading, and on an older revision | R19 empties the waiting files; unread files must never be dropped silently | Taking only the read files: drops the rest without the user knowing |
| Retry only a slot's current failed or cancelled job | One slot, one live job: no orphan job and no extra `(2)` result | Retrying any failed job id |
| `destination` kept apart from `asking` | R23's silent retry must go on after one retry fails again; R24 only stops the asking | One `Settled` state for both |
| Frame count in a second, selective ffprobe run | Counting in the first run mixes streams (measured, see Kinds) | `nb_frames` from the header: absent for Matroska, WebM, PNG, WebP and APNG |
| Cards also checked against spec 005's `allowed` | A card can never start a conversion the engine refuses | Trusting R10's kinds alone: a multi-frame picture read by an image reader would get cards S005 refuses |
| Own format by the format's own extension and the content's family | FFmpeg cannot tell MP4 from MOV or MKV from WebM by container name; `.m4a`, `.3gp`, `.m4v` and `.mka` are not MP4 or MKV files by name | Adding the brand to S005-R4: a spec 005 change D-046 did not approve; "anything else is MP4": removes cards wrongly |
| "Not usable" for files the probe refuses, "cannot be read" for files the system will not open or that time out | Matches R9, R10, R13 and the edge cases (a shortcut is not usable; a too-long path cannot be read) | One reason for both: R18 names three reasons |
| Quick Drop's own batches with slots | Single files make no queue batch; retries leave the queue batch; R32 counts them in place | Using the queue's batches and `BatchEnded` |
| Cancel a batch with `cancel_batch` where a queue batch exists | One message for thousands of jobs | One `cancel` per slot |
| Drag layer over the current screen | Keeps the focused control mounted and visible, so R3's focus rule holds | Switching screens: the focused control would be removed and focus lost |
| Unavailable cards with `aria-disabled` | Reachable by keyboard, reason read (N4) | `disabled`: skipped by Tab, reason never read |
| Coalesced failure announcements, one per second | R36 without flooding a screen reader | One announcement per job |
| No virtual list | Smallest thing (XIII); N2 is checked in the manual pass with a 5,000-file folder | A virtual list library |

## New dependencies

| Name | Purpose | Licence | Compatible with the project licence? |
|---|---|---|---|
| `tauri-plugin-dialog` 2.9.0 (Rust, shipped) | File and folder pickers (R2, R23) | Apache-2.0 OR MIT | Yes |
| `rfd` 0.18, through the plugin | The pickers on each system (Windows common item dialog; GTK or the XDG portal on Linux, as the plugin's features choose) | MIT | Yes |
| `tauri-plugin-fs` 2.x, through the dialog plugin | Required by it; its commands are not granted to the page | Apache-2.0 OR MIT | Yes |
| `tauri-plugin-opener` 2.7.3 (Rust, shipped) | Open a result, show it in its folder (R29) | Apache-2.0 OR MIT | Yes |
| `open` 5, `zbus` 5 (Linux), `objc2-app-kit` and `objc2-foundation` 0.3 (macOS), through the opener | The same, per system | MIT, or MIT OR Apache-2.0 | Yes |

Versions are the current releases on 2026-12-14, pinned in `Cargo.toml`
the way the project pins Tauri, and every crate they bring is checked by
`cargo deny` in `npm run licenses`; `third_party/inventory.json` is
regenerated and committed. A crate outside the allowed list stops the task
and goes to the owners. The plugins' npm packages are not added: the page
never calls them. Windows' `LCMapStringEx` is declared by hand. No npm
dependency is added.

**Rust version.** `tauri-plugin-dialog` 2.9.0 needs Rust 1.94 (`cargo
info`); `tauri-plugin-opener` 2.7.3 needs 1.90. The workspace declares
`rust-version = "1.92"` and the pinned toolchain (`rust-toolchain.toml`) is
1.100.1, so T9 raises the workspace `rust-version` to `"1.94"`. Nothing
else changes: the compiler used to build is already newer.

## Test strategy

Every test's name starts with the requirement it covers. Core tests are Rust
unit and integration tests in `src-tauri` (with the `test-steps` engines of
S003, and a test engine registered for `media.probe` that answers, waits,
hangs or reports `checking` as told, and an opener injected into the
reader's config that blocks for chosen paths); the few that need FFmpeg make
their media with it in a temporary folder (S005-N3) and skip, naming why,
when it is missing. Interface tests run in Vitest with jsdom and the mocked
core of `tests/interface/core.ts`, in both languages. Real-app tests run on
Windows against the release executable, once before the pull request.

| Requirement | Tests | Kind |
|---|---|---|
| R1 | `s010_r1_quick_drop_entry_in_make`, `s010_r1_opens_on_quick_drop` | Interface |
| R2 | `s010_r2_whole_screen_is_the_drop_place_with_text_and_button`, `s010_r2_choose_files_takes_the_picked_files` (picker injected) | Interface, Rust |
| R3 | `s010_r3_drag_enter_sent_when_no_question` (Rust); `s010_r3_drag_brings_quick_drop_and_keeps_focus` (from Settings, focus on a radio button) | Rust, interface |
| R4 | `s010_r4_leave_without_drop_restores_screen` | Interface |
| R5 | `s010_r5_drop_refused_while_a_question_is_open` (close question asking, destination question open; a leave follows an enter); `s010_r5_drag_ignored_while_a_dialog_is_open` (interface, defence in depth) | Rust, interface |
| R6 | `s010_r6_files_and_first_level_of_folders`, `s010_r6_subfolders_not_entered` | Rust |
| R7 | `s010_r7_same_file_taken_once` (twice, file and its folder, `..`, case on Windows and macOS), `s010_r7_links_used_as_given` (skips where a link cannot be made) | Rust |
| R8 | `s010_r8_hidden_and_system_files_left_out` (attributes set with `SetFileAttributesW` on Windows; dot names elsewhere), `s010_r8_hidden_file_dropped_alone_is_taken` | Rust |
| R9 | `s010_r9_unlistable_folder_is_one_unreadable_file` (deny rule from `icacls`, as S004-R7's test; skips where it cannot be made) | Rust |
| R10 | `s010_r10_kind_from_content` (table, a one-frame picture with sound is a video); `s010_r10_kinds_of_generated_media` (FFmpeg: GIF of one and many frames, PNG, JPG, still and animated WebP, APNG, MP4 with sound, one-frame MP4 with sound, MP3 with a cover, a text file); `s005_r4_reports_more_than_one_frame`, `s005_r4_frame_count_selects_pictures_only` | Rust |
| R11 | `s010_r11_reading_is_not_a_queue_job`, `s010_r11_reading_does_not_count_for_close`, `s010_r11_reading_context_reserves_nothing` | Rust |
| R12 | `s010_r12_counter_rises_to_total`, `s010_r12_stop_ends_reading_programs_within_one_second`, `s010_r12_stop_drops_unread_files_and_keeps_read_ones`; interface `s010_r12_counter_and_stop_shown` | Rust, interface |
| R13 | `s010_r13_file_not_read_in_time_cannot_be_read` (short timeout injected), `s010_r13_timeout_is_ten_seconds`, `s010_r13_hung_open_frees_its_place` (opens that never return for more files than the pool has places; the other files are still read) | Rust |
| R14 | `s010_r14_unavailable_reason_has_a_code`, `s010_r14_unavailable_reading_reported_not_unusable`, `s010_r14_reading_waits_for_engine_check`, `s010_r14_reading_starts_when_engine_becomes_ready`; interface `s010_r14_reason_in_place_of_cards` | Rust, interface |
| R15 | `s010_r15_clear_while_reading_touches_no_file`, `s010_r15_late_answers_after_clear_ignored`; interface `s010_r15_clear_is_always_there` | Rust, interface |
| R16 | `s010_r16_one_card_per_format_with_counts`, `s010_r16_mp4_gives_seven_png_gives_two`, `s010_r16_cards_never_offer_what_convert_refuses`, `s010_r16_cards_wait_for_every_file`; interface `s010_r16_card_says_how_many` | Rust, interface |
| R17 | `s010_r17_no_card_for_own_format` (MP4 and MOV, MKV and WebM by extension and family; `.m4a`, `.m4v`, `.3gp` and no extension keep MP4; `.mka` keeps MKV; a PNG named `.jpg` keeps PNG and JPG) | Rust |
| R18 | `s010_r18_files_without_card_listed_with_reason`; interface `s010_r18_list_with_reasons` | Rust, interface |
| R19 | `s010_r19_pick_starts_one_batch_and_empties_waiting` (with `test-steps`), `s010_r19_pick_refused_while_reading_or_changed`; interface `s010_r19_card_click_picks` | Rust, interface |
| R20 | `s010_r20_unavailable_engine_card_not_started` (cards), `s010_r20_pick_checks_the_engine_again`; interface `s010_r20_unavailable_card_reachable_with_reason` | Rust, interface |
| R21 | `s010_r21_refused_submission_keeps_waiting_and_cards`; interface `s010_r21_refusal_shown` | Rust, interface |
| R22 | `s010_r22_cannot_write_asks_once_per_batch`, `s010_r22_failure_before_pick_returns_is_seen` (a test engine that fails at once); interface `s010_r22_question_names_the_folder` | Rust, interface |
| R23 | `s010_r23_destination_retries_failed_jobs`, `s010_r23_later_failures_retried_without_asking`, `s010_r23_destination_kept_after_a_retry_fails_again`, `s010_r23_writable_jobs_stay_beside_source` | Rust |
| R24 | `s010_r24_declined_never_asks_again`, `s010_r24_failing_again_with_destination_stays_failed`; interface `s010_r24_escape_declines` | Rust, interface |
| R25 | `s010_r25_one_question_at_a_time`, `s010_r25_answer_for_another_batch_ignored`; interface `s010_r25_next_question_after_answer` | Rust, interface |
| R26 | `s010_r26_folder_shown_when_names_clash` (pure); `s010_r26_job_shows_state_and_progress` | Interface |
| R27 | `s010_r27_ended_of_total` | Rust, interface |
| R28 | `s010_r28_cancel_job_batch_and_everything` (a queue batch, a single file and a retried slot) | Rust, interface |
| R29 | `s010_r29_open_and_show_use_the_result` (opener injected) | Rust, interface |
| R30 | `s010_r30_missing_result_is_file_not_found` | Rust, interface |
| R31 | `s010_r31_failure_reason_in_language_and_retry` (interface), `s010_r31_retry_replaces_the_slot`, `s010_r31_retry_only_the_current_failed_job` (a double retry makes one job; an earlier job is ignored) (Rust) | Rust, interface |
| R32 | `s010_r32_summary_counts_retry_in_place` | Rust, interface |
| R33 | `s010_r33_batches_kept_for_the_session` (snapshot after a reload of the page) | Rust, interface |
| R34 | `s010_r34_clear_ended_touches_no_file` | Rust, interface |
| R35 | `s010_r35_more_batches_while_others_run` | Rust, interface |
| R36 | `s010_r36_announces_without_moving_focus` (reading end, batch end, one failure, failures together) | Interface |
| R37 | `s010_r37_focus_moves_to_new_batch` | Interface |
| N1 | `s010_n1_cards_for_20_files_within_one_second` (FFmpeg, 20 generated files: MP4, PNG, GIF; from the drop to the cards notice; the spec's value locally, a wider CI bound set in one place, as S003-N1) and a measurement on a reference machine before release | Rust, measure |
| N2 | `s010_n2_taking_answers_at_once_and_notices_are_coalesced` (10,000 files: the drop handler returns within 50 ms; at most ten notices a second); manual pass with a 5,000-file folder | Rust, manual |
| N3 | `s010_n3_quick_drop_watched_before_ready` (interface); the startup-time job of S001-N3; `s010_n3_ffmpeg_check_time_recorded` (the check's duration printed, not asserted) | Interface, measure |
| N4 | `s010_n4_every_control_named_in_both_languages`, `s010_n4_tab_order_follows_layout`; manual pass with Narrator | Interface, manual |
| N5 | S002's checks extended to the screen: `s002_r11_…`, `s002_r34_…`, `s002_n1_…` (new pairs), real app `s002_r30_spanish_at_200_percent_fits` and `s002_r32_r33_…` on Quick Drop with cards and a batch | Interface, config, real app |
| N6 | `s010_n6_show_falls_back_to_opening_the_folder` (opener injected: a failed reveal on macOS and Linux opens the folder; on Windows the error is reported); every S010 Rust test declared on every system and passing or skipping with its reason in the macOS and Linux CI runs; the Windows real-app tests and manual pass | Rust, CI, real app |

**Real-app tests** (`tests/app/quick-drop.test.ts`, Windows, release
executable with FFmpeg beside it, `MEDIAPP_CONFIG_DIR` and the WebView2
data in a temporary folder, run once before the pull request). After T1 (b)
the tests that add files run a release build of their own made with the
`test-steps` feature, and add the files through its test-only command
`quick_drop_test_add` over the browser's debugging protocol, not through
the system's file dialog:

- `s003_r26_quit_cancels_a_real_conversion`, the test S003 left to the
  first spec with a real operation: FFmpeg makes a 60-second 1080p video in
  a temporary folder; the test adds it with `quick_drop_test_add` over the
  browser's debugging protocol (as `s002_r30_…` drives the page), clicks
  "Convert to WebM", waits for the job to run, closes the window, checks the
  close question names one job, answers "Cancel and quit", and checks: the
  process exits within 3 seconds, no FFmpeg process of it is left, no
  `.part` or output is in the folder, and the source's hash is unchanged.
  A second run answers "Keep working" and checks the conversion carries on
  and the result appears next to the source.
- `s010_r16_real_app_mp4_and_png_cards_and_results` (the "Done when"): an
  MP4 shows seven cards, a PNG shows JPG and WebP; picking one writes the
  results next to the sources.

**Manual pass**, run by the owners on the Windows machine and recorded in
the validation table: "Choose files" with the system's file dialog (R2;
T1 (b)), a real drag from Explorer onto each screen (R3, R4), one drop of
several files and a folder together (R6; T1 (a)),
a drop during the close question and during the destination question (R5),
Open and Show in folder with real apps (R29), Narrator and keyboard only,
both languages, the four looks and a contrast theme, text at 200%, a
5,000-file folder (N2), a folder of cloud files not on the disk (R13), and
the N1 and N3 times on a machine matching S001-N2.

## Risks and unknowns

| Risk | Smallest experiment |
|---|---|
| Animated WebP cannot be read by the pinned FFmpeg 8.1.4 | Done 2026-12-14: an animated WebP made by `libwebp_anim` probes as `webp_pipe` with one packet, decodes no frame ("image data not found"), and converting it fails. Confirmed by the review. Settled (Q1, D-047): the pin moves to BtbN's n9.1 build in T0, which decodes it (research note `docs/research/2026-12-14-animated-webp.md`). |
| FFmpeg 9.1 is a new major line: S005's argument lists and progress parsing may behave differently | T0 runs every S005 crate test on 9.1 before any other task; each change it needs is reported. |
| Tauri's drag events on Windows: order of `Enter`, `Over`, `Leave` and `Drop`, whether `Leave` also follows a `Drop`, and drops while a parented dialog is open | T1 (a), run by the owners: a throwaway handler logs events while they drag from Explorer; reverted. Done 2026-12-14 on the studio machine (Windows 11 Pro 10.0.26300), from the logger's log: a drag gives `Enter` (with its paths), `Over` many times, then `Drop` (with its paths) or `Leave`; no `Leave` follows a `Drop`; Escape and leaving the window without dropping give `Leave`; entering again gives a new `Enter`. While a parented file or folder dialog of `tauri-plugin-dialog` 2.9.0 was open (four times), no drag event arrived, only focus changes. Built as planned under "Drag and drop". Not verified: one drop of several files and a folder together (every recorded drop carried one path); left to the manual pass. |
| UI Automation cannot fill the system file dialog reliably from a test | T1 (b), run by the owners on the Windows machine with a script the batch prepares: it opens the dialog of a small test window and sets the file name box. If it is unreliable, the owners choose between a test-only command (compiled only with `test-steps`, so not in the release, which then needs its own build as the S002 safety-net test does) and a manual check. Done 2026-12-14 on the studio machine: 0 of 20 runs passed, each timed out waiting for the Open dialog. The owners chose both: the real-app tests add files through the test-only command `quick_drop_test_add`, compiled only with the `mediapp` crate's `test-steps` feature, in a build the tests make themselves; the real "Choose files" button with the system dialog is checked by hand once before the pull request (T18). |
| N1 with two ffprobe runs per file on four logical processors | T1 (c): 20 generated files read with the pool on this machine; record the time. If it is close to 1 s, skip the second run when the header gives `nb_frames` (MP4, MOV, GIF). Measured 2026-12-14 on the studio machine (AMD Ryzen 9 5900X, 12 cores, 24 logical processors, 32 GB, NVMe SSD, Windows 11 Pro) with the pinned FFmpeg 9.1-34-g0cad0744d7: 20 files (7 MP4 1280x720 5 s with sound, 7 PNG 1920x1080, 6 GIF 480x270 2 s, in the temporary folder on the system SSD), each opened, then the S005-R4 run and the frame-count run, below normal priority, no window, one short-lived thread per file. From start to the last answer, six rounds each, the first after making the files: pool 8 (the plan's value here) 394 ms first, median 373 ms, slowest 383 ms; pool 4 (what a four-thread machine gets) 560 ms first, median 554 ms; pool 2 median 955 ms, slowest 971 ms. Each ffprobe run took 42 to 65 ms on average, almost all of it starting the program, and the second run cost about as much as the first. Not measured: a real four-thread machine (the reference machine, before release) and the app's own overhead. Not near 1 s at the plan's pool; on a slower four-thread machine it may be, so the `nb_frames` shortcut stays the fallback. |
| The FFmpeg check at start (hashing about 90 MB) delays the first cards | Its time is printed by `s010_n3_ffmpeg_check_time_recorded`; reading waits for it instead of failing, and starts by itself when it ends (R14). |
| Abandoned reading threads pile up with many hung files | At most `P` new ones every 10 s, each with a 256 KiB stack reserved, not used; accepted. Checked in the manual pass with cloud files not on the disk. |
| Paths compared lexically miss a mapped drive and its UNC path, 8.3 names, Windows folders made case-sensitive, or (macOS) one name in NFC and NFD | Accepted: Explorer and Finder give one form of a path per drop; such a file is at worst taken twice, and S004 gives its second result `name (2).ext`. No normalization crate is added. |
| The dialog plugin brings `tauri-plugin-fs` and, on Linux, GTK or portal crates | `npm run licenses` in T9 decides; any crate outside the allowed list goes to the owners. |
| `tauri-plugin-dialog` 2.9.0 needs Rust 1.94 | T9 raises the workspace `rust-version` to 1.94; the pinned toolchain is 1.100.1. |
| Long lists of files without a card or of jobs (thousands) slow the page | Manual pass with a 5,000-file folder. If it is slow, a plan change to show the list in pages goes to the owners. |

## Open questions

None.

Answered by the owners with the plan's approval (D-047):

- **Q1** Animated WebP: the pinned FFmpeg moves from n8.1.4 to BtbN's
  n9.1 GPL shared build, the first line that decodes it (research note
  `docs/research/2026-12-14-animated-webp.md`); this is T0, before every
  other task. An animated WebP is then an animation (R10): container and
  codec `webp_anim`, its frames counted by the second probe run. T2's
  `s005_r4_undecodable_picture_cannot_be_read` uses a picture that decodes
  no frame on 9.1 (a cut file), not an animated WebP.
- **Q5** Confirmed: an engine can be run outside the queue, with a context
  that refuses every file it would create (`StepContext::outside_queue`),
  for Quick Drop's reading (R11). Wording and changelog line under "Spec
  003 and 005 amendments", written into S003-R28 in T3.
- **Q6** Confirmed: the reason a capability is unavailable is given as a
  code, so it is shown in the user's language (R14, R20). Wording and
  changelog line under "Spec 003 and 005 amendments", written into S005-R3
  in T3.

Answered by the spec amendment of 2026-12-14 (owners, in chat):

- **Q2** Stopping the reading takes the files not yet read out of the
  waiting files; cards are shown for the files already read (R12). Built as
  "Stop (R12, as amended)" under Reading.
- **Q3** A one-frame picture with sound is a video (R10). Built as "Kind
  (R10, as amended)".
- **Q4** Platforms and the "Show in folder" fallback are S010-N6. Built
  under "Open and Show in folder" and tested by
  `s010_n6_show_falls_back_to_opening_the_folder`.

## Rollout

One pull request from a branch `s010/quick-drop`, after the spec and plan
commits, with screenshots of the screen in the four looks and both
languages. The real-app tests run once before it. Nothing reaches users
before the owners accept the validation table.
