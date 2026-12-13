# FFmpeg integration: separate program or linked library

Research note, 2026-12-13. Evidence for spec 005 (engine and probing) and for
D-036. This note records findings; it decides nothing. Decisions live in
`docs/DECISIONS.md`.

## How it was made

- Research: Claude Opus 5.5. It reported running at low effort, although high
  was planned. It produced 26 claims (C1 to C26) with sources.
- Challenge: Claude Fable 5.2, a different model. It could not see its effort
  setting. It re-fetched most primary sources, re-ran the measurements, and
  gave each claim a verdict.
- Measurements ran on the studio machine (Windows 11 Pro, 24 logical
  processors) with a 2024-07 GPL shared FFmpeg build and a Python reader. They
  were **not** made on a D-019 reference machine. None of the numbers below
  should become a spec target until they are repeated there with a Rust reader.
- Neither agent changed a repository file. Web searches used generic technical
  terms only.

## Result

Nothing found argues against D-036 (a separate FFmpeg program now, a linked
engine later only where a spec shows a measured need). The checker confirmed
the main reasons and found the library's advantages smaller than first
claimed.

One wording problem: D-036 names "timeline scrubbing" as a frame-level
feature, while S000 excludes a timeline video editor. A later decision entry
should use the same words for what is and is not planned (C25).

## Claims and verdicts

| ID  | Favours  | Claim, in short                                                                                                    | Verdict      | Checker's note                                                                                                                                                                       |
| --- | -------- | ------------------------------------------------------------------------------------------------------------------ | ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| C1  | Program  | A crash on a bad dropped file kills only the separate program; linked, it takes the whole app down.                 | Holds        | About 29 CVEs fixed in the 8.0 releases, 6 in 8.1, 8 in 9.0. A separate process isolates crashes, not attacks, but only a separate process can be given a restricted token or limits. |
| C2  | Program  | A separate program can always be stopped; a library can only be cancelled cooperatively.                          | Holds        | The Tauri shell plugin's job object does not kill children when the app crashes; the core needs its own kill-on-close job.                                                           |
| C3  | Both     | Cancel or crash leaves a partial file either way; write to a temporary name and rename on success (S004).          | Holds        | A graceful stop (`q`) still leaves an incomplete file. The temporary name must keep the extension or pass `-f`.                                                                      |
| C4  | Program  | Library crates need bindgen, libclang and FFmpeg development files on every build machine.                        | Partly       | True for `ffmpeg-next`, `ffmpeg-sys-next` and `ez-ffmpeg`. `rsmpeg` and `rusty_ffmpeg` (MIT) accept pre-generated bindings, but trail FFmpeg 9.1.                                    |
| C5  | Program  | CI costs more for the library, and each system would test a different FFmpeg.                                      | Partly       | The program side is understated: no single provider ships FFmpeg for all three systems, and third-party builds are replaced daily, so pinning needs the studio's own mirror.          |
| C6  | Program  | The library adds LLVM and FFmpeg development files to every contributor's setup.                                  | Holds        | Pre-generated bindings would drop LLVM, not the FFmpeg files.                                                                                                                        |
| C7  | Program  | `ffmpeg-next` is in maintenance mode; `ez-ffmpeg` is pre-1.0; `ffmpeg-sidecar` is active.                         | Partly       | `ffmpeg-sidecar` does not download FFmpeg by default, but falls back to any `ffmpeg` on PATH: always pass an explicit path. `ffmpeg-the-third` is a maintained fork.                 |
| C8  | Program  | The Rust licence gate would reject `ffmpeg-next` (WTFPL).                                                          | Partly       | WTFPL is not even expressible as an exception today. MIT crates would pass. cargo-deny cannot see a linked FFmpeg at all; it needs its own inventory entry.                          |
| C9  | Both     | Both options are compatible with the app's GPL-3.0-or-later, with LGPL or GPL (x264, x265) builds.                | Holds        | x264 and x265 are GPL-2.0-or-later. Whoever ships the binary must provide the exact source of FFmpeg and every library in it, plus build scripts. Not legal advice.                  |
| C10 | Program  | D-022 (a later licence change) is easier with a separate program.                                                 | Holds        | Weighs less than stated: D-007 already expects other GPL libraries linked into the core.                                                                                             |
| C11 | Both     | FFmpeg needs a D-028 entry either way.                                                                             | Holds        | Open: does a bundled separate program count as "inside the app"?                                                                                                                     |
| C12 | Program  | Security updates are easier: swap the binary and its hashes.                                                       | Partly       | Users get a full installer either way. Open Tauri issue 15134 (stale sidecar bundled silently) calls for a version and hash check at start-up.                                       |
| C13 | Program  | Start-up: nothing FFmpeg-related loads at launch; each run pays a spawn.                                           | Partly       | Spawn measured at a median of 28.4 ms. Loading the DLLs in-process costs at most about the same. `ffprobe` with JSON: 41 ms (1080p), 57 ms (4K).                                    |
| C14 | Program  | Encoder memory is the same in both; a finished process returns everything.                                       | Unverifiable | Parallel jobs each start a full thread pool; the queue must cap threads and jobs in both options.                                                                                    |
| C15 | Library  | The library gives typed errors and exact timestamps.                                                               | Partly       | Overstated: the useful reason is free text in both. The program has `-progress`, `-xerror`, `-abort_on` and exit code 69.                                                            |
| C16 | Library  | Raw frames through a pipe are slow: 1080p RGBA about 130 fps, 4K RGBA about 15 fps.                                | Refuted      | The limit was the test's pipe buffer. With 1 MiB: 4K RGBA 56.6 fps, 1080p RGBA 238 fps (about 1.9 GB/s). 4K yuv420p: 83 fps. Rust's standard pipes already use 64 KiB.              |
| C17 | Hybrid   | AI inference, not the pipe, limits AI video; scrubbing favours the library.                                       | Partly       | One random frame through a fresh spawn: 182 ms (1080p), 529 ms (4K). Decoding dominates, which a library pays too. Smooth scrubbing needs a low-resolution proxy in both options.    |
| C18 | Program  | Tauri 2 supports separate programs directly (`externalBin`, `sidecar()`).                                          | Holds        | The shell plugin is optional; the standard library can start the program. With the plugin, output is split into lines unless `set_raw_out(true)`.                                    |
| C19 | Program  | Tauri does not document signing extra DLLs.                                                                       | Refuted      | It does: "Sign DLLs from resources" (2.4.0), and nested dylibs on macOS. Signing does not separate the options.                                                                      |
| C20 | Both     | Antivirus false positives hit both an exe and DLLs.                                                               | Unverifiable | Anecdotes only.                                                                                                                                                                      |
| C21 | Both     | Installer size depends on the FFmpeg configuration, not on the option.                                            | Holds        | FFmpeg 9.1 win64: GPL shared 92.2 MB, GPL static 205.0 MB, LGPL shared 82.8 MB. A shared build's DLLs ship as resources beside the program.                                         |
| C22 | Program  | On macOS and Linux a separate program is one binary per system.                                                   | Partly       | A GPL app may also link FFmpeg statically. No ready-made macOS build exists, and macOS needs two architectures.                                                                     |
| C23 | Hybrid   | A hybrid fits article VIII: workflows name a capability, the engine is a setting.                                  | Holds        | If the program and a linked engine share one DLL set, the program can no longer move to a new FFmpeg major alone.                                                                   |
| C24 | Hybrid   | A middle path: the studio's own helper program linking FFmpeg, passing frames over shared memory.                  | Unverifiable | After C16, a plain pipe with a larger buffer may be enough.                                                                                                                          |
| C25 | Program  | A timeline editor is out of scope; phase 1 is batch conversion.                                                    | Partly       | S016 free crop needs a source frame to draw on. D-036's "timeline scrubbing" wording conflicts with S000.                                                                           |
| C26 | Both     | Frame previews cross the Rust-to-webview boundary in both options.                                                 | Partly       | Sources are often formats no webview plays, and WebView2, WKWebView and WebKitGTK play different codecs.                                                                            |

## Which features need frames in memory

| Feature                                          | Spec                     | Frames in memory                    | Note                                                                                                     |
| ------------------------------------------------ | ------------------------ | ----------------------------------- | -------------------------------------------------------------------------------------------------------- |
| Convert video, speed, mute, GIF or animated WebP | S012 to S015             | No                                  | Whole-file jobs. S013 becomes "yes" if quality beyond FFmpeg's palette filters is wanted (a decision).   |
| Images to animation or video                     | S017                     | Maybe, into the encoder             | When images differ in size or format, or FFmpeg cannot read them.                                        |
| Probing, result card, thumbnails                 | S005, S010, S051         | No                                  | Many short jobs for a grid of videos (40 to 60 ms of probing each); needs a cache.                       |
| Which actions apply to dropped files             | S000-R1                  | No                                  | Telling an animated image from a still, or finding a video with no audio, needs real probing.            |
| Free crop on a preview                           | S016                     | A few stills                        | About 180 ms per frame at 1080p and 530 ms at 4K. Account for rotation and non-square pixels.            |
| Cuts                                             | S070                     | Batch part no; picking cuts partly  | Scene detection and thumbnail strips are batch jobs. Frame-exact picking has the same limits as S016.    |
| Image conversion and image lab                   | S011, S030 to S033       | Images, not video                   | Undecided whether FFmpeg or Rust image codecs handle stills (HEIC, AVIF included).                       |
| AI on images                                     | S041, S042               | Single images                       | ONNX Runtime in the core.                                                                                |
| Upscale video                                    | S043                     | Yes, at video rate                  | The pipe is not the limit (C16). The hard part is keeping timestamps, frame rate, colour data and audio sync. |
| AI video workflows                               | S071                     | Mostly files                        | ComfyUI and cloud engines take files. Video-rate frames only on a local ONNX path no spec asks for yet.  |
| Hardware and codec detection                     | S012, S022               | No                                  | Short probing runs.                                                                                      |

## Points neither option covers by itself

- **Network and file access (article III).** FFmpeg can open network addresses
  and other files named inside playlists and reference files (HLS, concat
  lists, some MOV files). The build should leave out network protocols, and
  each run should restrict the allowed protocols.
- **File names.** Names with `%d` patterns, a leading dash, or a prefix that
  looks like a protocol change meaning on the command line. Windows limits a
  command line to about 32,767 characters, which matters for S017.
- **Raw frame pipes carry no metadata.** Timestamps, variable frame rate, HDR
  and 10-bit, colour range and matrix, rotation and alpha must be probed and
  re-applied, or carried in a container format on the pipe.
- **Process care on Windows.** No console window flash; a kill-on-close job
  owned by the core; wait for the process to exit before deleting a partial
  file.
- **Stale copy.** Check FFmpeg's version and hash at start-up against
  `third_party/binaries.toml` (Tauri issue 15134).
- **A user-chosen FFmpeg (S022)** varies in output by version; only the
  `progress` key is guaranteed.
- **Codec needs decide the build**: animated WebP needs libwebp; H.264
  without x264 means OpenH264 or hardware encoders.
- **Codec patents** (H.264, HEVC) apply to both options and were not
  researched.

## Points for a linked engine later

- Probing many files in one process avoids a 40 to 60 ms spawn per file.
- One long-lived decoder makes frame stepping and nearby seeks cheap.
- Frames decoded on the GPU could, in principle, go to ONNX Runtime without
  passing through main memory. A pipe never can. Hard to build; not checked.
- Against it: FFmpeg's log callback is global to the process, FFmpeg can call
  `abort()`, and a decoder hang cannot be stopped. A linked engine needs its
  own worker and watchdog design to keep article VI.

## Open questions for the owners

1. Which FFmpeg build ships first: LGPL only, or GPL with x264 and x265 (as
   D-007 expected)? This decides H.264 encoding and how much of D-022 stays
   open.
2. Who builds FFmpeg: the studio's own reproducible build in CI, or a pinned
   third-party build kept in the studio's own mirror together with its exact
   source?
3. Does D-028 ("inside the app") cover a bundled separate program?
4. Do S016 (free crop) and S070 (cuts) need real scrubbing, or are a few still
   frames enough? This is the first point where a linked engine could be
   justified.
5. May interactive previews use the webview's own player and low-resolution
   proxies, given article IV (the interface never processes media)?
6. Should codec patent licensing be researched before S012?
7. Repeat the spawn, probe, seek and pipe measurements on a D-019 reference
   machine with a Rust reader before any becomes a target.

## Main sources

- FFmpeg security page, legal page, `ffmpeg` documentation, `AVIOInterruptCB`
  documentation: ffmpeg.org.
- `ffmpeg-sys-next` and `ffmpeg-next` sources and README (github.com/zmwangx);
  `ez-ffmpeg`, `ffmpeg-sidecar`, `rusty_ffmpeg`, `rsmpeg`, `ffmpeg-the-third`
  on crates.io and GitHub.
- Tauri sidecar documentation, the shell plugin's process and job object
  source, Tauri issue 15134.
- GitHub Actions runner images, Ubuntu packages, Homebrew formula, vcpkg port,
  FFmpeg-Builds README.
- GPL FAQ (GNU mirror), x264.h and x265.h licence headers, SPDX licence data.
- The repository: S000, CONSTITUTION.md, DECISIONS.md (D-002, D-007, D-019,
  D-022, D-028, D-036), ROADMAP.md, ci.yml, binaries.toml.
