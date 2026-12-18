# Animated WebP: how to decode it

Research note, 2026-12-14. Evidence for spec 010 (Quick Drop), which lists
animated WebP as open "until a decoder is researched", and for the FFmpeg pin
in `third_party/binaries.toml` (D-036, D-044). This note records findings; it
decides nothing. Decisions live in `docs/DECISIONS.md`.

## How it was made

- Research: Claude Sonnet 5.5, one agent, at low effort (the setting it was
  given), no sub-agents. **No challenge step**: no different model has checked
  these claims. AGENTS.md puts licences and data formats among the topics that
  call for a review before an owner decision.
- Primary sources read: FFmpeg's `Changelog` files and git history through the
  GitHub API (commits, tag comparisons, releases), the FFmpeg-devel mailing
  list, BtbN's release list and build script, crates.io metadata, the libwebp
  `COPYING` and `NEWS` files. Not read: FFmpeg trac ticket #4907 (the site
  returned an "Access Denied" bot-protection page), and the docs pages for
  libwebp's `anim_dump` (HTTP 404) and `WebPAnimDecoder` (not on the page
  fetched). Those gaps are marked below.
- Local measurement: test files were made with the pinned FFmpeg
  (`libwebp_anim` encoder). The pinned build and one BtbN release asset were
  then compared. The asset
  `ffmpeg-n9.1-34-g0cad0744d7-win64-gpl-shared-9.1.zip` (92 MB, from the
  `autobuild-2026-12-14-12-45` release of github.com/BtbN/FFmpeg-Builds) was
  put in its own scratch folder, never in the repository, and only
  `ffmpeg.exe` and `ffprobe.exe` from it were run, on the studio machine
  (Windows 11 Pro). Nothing else was downloaded. `img2webp` and the libwebp
  tools are not in the pinned build and were not fetched, so they were not
  run.
- Only this note was written in the repository. Web searches used generic
  technical terms only.

## Result

1. **Yes, FFmpeg decodes animated WebP natively, but only from version 9.0.**
   The pinned `n8.1.4` branch does not have it and will not get it (it is a
   feature, and the commit sits only on master and the 9.x branches).
2. **BtbN already builds a 9.1 release with it.** In the same autobuild that
   is pinned today (2026-12-14 12:45) there is `n9.1-34-g0cad0744d7` for
   `win64-gpl-shared`. Measured here: it decodes every animated test file,
   frame for frame, and a lossless file came back bit-exact.
3. **There is no libwebp-based decoder in FFmpeg.** A 2025 patch for one was
   posted but is not in the tree (C7).
4. Moving the pin to 9.1 is the smallest change. It costs a soname bump of
   every DLL, one probe fix (the container is now called `webp_anim`), and a
   re-run of the S005 tests (C9 to C11).

## Claims and sources

Confidence: High = read in a primary source or measured here. Medium = read in
a primary source but not independently checked. Low = inferred.

| ID  | Claim                                                                                                                                                                                                                                                      | Source                                                                                                                                                                                                                      | Confidence |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| C1  | The pinned build cannot decode animated WebP: `ffprobe` and `ffmpeg` print "image data not found", report no size, and no frame is decoded. Static WebP works. The build has the encoders `libwebp` and `libwebp_anim` and only the still-image decoder `webp`. | Measured: `anim.webp` (10 frames), `lossy.webp`, `lossless_alpha.webp` (20 frames each), all made by the pinned `libwebp_anim` encoder, each with RIFF chunks `VP8X`, `ANIM`, `ANMF` x N. Pinned `ffmpeg -decoders` and `-demuxers`. | High       |
| C2  | The native decoder (`webp_anim`) was added to `libavcodec/webp.c` by commit `a3d8ba6613` ("avcodec/webp: add support for Animated WebP decoding", "Fixes: 4907", authors Josef Zlomek and Thilo Borgmann, committed by Ramiro Polla) on 2026-04-22. The demuxer `libavformat/webp_anim_dec.c` came in the same day (`20b009e301`). | GitHub API commit history of both files in FFmpeg/FFmpeg.                                                                                                                                                                   | High       |
| C3  | The first release with both is **9.0** (tagged 2026-08-03). Both commits are ancestors of `n9.0` and `n9.1` (`n9.0.x` tags were not compared) and are not ancestors of `n8.1.4` (tag comparison: "ahead" for n9.x, "diverged" for n8.1.4). The Changelog of master, `release/9.0` and `release/9.1` lists "Animated WebP decoder" and "Animated WebP demuxer" under "version 9.0". `release/8.1` has neither entry. | GitHub API `compare`; raw `Changelog` of each branch; tag commit dates.                                                                                                                                                     | High       |
| C4  | Years of earlier patch sets (v1 in 2023 to v13 in June 2024, and a June 2025 status thread) did not land; the merged version is a new 2026 change. Anyone reading older web pages will see "not supported".                                           | FFmpeg-devel archive, "[PATCH v13 4/8] libavcodec/webp: add support for animated WebP" (2024-06) and "Status of animated WebP decoding support (ticket #4907...)" (2025-06), found by search, only the titles read.        | Medium     |
| C5  | BtbN publishes, in every autobuild, `win64-gpl-shared` zips for master, `n8.1` and `n9.1` (also non-shared). The 2026-12-14 12:45 set has `ffmpeg-n9.1-34-g0cad0744d7-win64-gpl-shared-9.1.zip` (92,170,234 bytes). BtbN does not build `n9.0`. The pin is by dated release tag, so a 9.1 pin is as reproducible as the 8.1 one. | `gh release list` and `gh release view` for BtbN/FFmpeg-Builds.                                                                                                                                                             | High       |
| C6  | The 9.1 BtbN build keeps what S005 needs: same GPL configure line apart from small differences (it adds `--enable-libcurl`, drops `--enable-libshaderc`), `libx264`, `libx264rgb`, `libx265`, `libwebp`, `libwebp_anim`. Licence stays GPL-3.0-or-later (`--enable-gpl --enable-version3`). | `ffmpeg -version` and `-encoders` of the 9.1 asset, compared with the `build_flags` in `third_party/binaries.toml`.                                                                                                         | High       |
| C7  | No libwebp-based decoder is wired into FFmpeg. A patch "avcodec/libwebpdec: Add libwebp WebP decoder" (Peter Xia, 2025-04-01) used `WebPAnimDecoder`, needed `libwebpdemux >= 1.5.0` and a new `libwebp_decoder` configure option; no reply is visible on the archive page. `libavcodec/allcodecs.c` on master lists only `ff_webp_anim_decoder` and `ff_webp_decoder` for WebP decoding plus the two libwebp encoders. | FFmpeg-devel archive page `2025-April/341757.html`; GitHub contents of `allcodecs.c` on master; 9.1 asset `-decoders` shows `webp` and `webp_anim` only.                                                                       | High       |
| C8  | How the 9.1 decoder behaves (measured): reports the stream as `webp_anim`, 160x120, pixel format `argb` for every animated file (lossy and lossless alike), correct frame rates (10 fps), every frame decoded (`count_frames` gave 10, 20, 20), per-frame durations and the loop count are read from the file (packets of 0.12, 0.48 and 1.533 s were reported for frames written with those durations; loop 3 was in the file). Lossless input with alpha decoded **bit-exact** (PSNR infinite against the regenerated source; ffmpeg warned the two timebases differ, so this is strong but not a formal proof). Conversion to H.264 MP4 (2.0 s, 20 frames) worked; the first frame to PNG kept `rgba`. | Measured with the 9.1 asset's `ffprobe` and `ffmpeg`.                                                                                                                                                                       | High       |
| C9  | Two behaviours of 9.1 the app code must handle. (a) `ffprobe` reports the container as `webp_anim` for animated files and `webp_pipe` for still ones. `crates/ffmpeg/src/probe.rs` (`MediaInfo::kind`) treats `gif`, `apng` and `webp` as animations and any other name that does not end in `_pipe` as video, so an animated WebP would be classed as **video** until `webp_anim` is added. (With the pinned build an animated WebP is `webp_pipe`, classed as an image.) (b) Total duration and frame count are `N/A` in `ffprobe` for animated WebP, at stream and container level; they need `-count_frames` or a decode pass. | Measured; `probe.rs` lines 68 to 85.                                                                                                                                                                                        | High       |
| C10 | 9.1 changes every library version: avcodec 62 to 63, avformat 62 to 63, avutil 60 to 61, avfilter 11 to 12, swscale 9 to 10, swresample 6 to 7, avdevice 62 to 63. The `files` list and hashes in `third_party/binaries.toml`, the archive URL and folder, `build_flags`, `version`, `source` and `build_scripts` all change; `scripts/ffmpeg.mjs` and its tests need checking for hard-coded DLL names. | DLL names in the 9.1 zip; `binaries.toml`.                                                                                                                                                                                  | High       |
| C11 | Not measured: whether the S005 crate tests, the encoder argument lists (`libwebp_anim`, x264, x265, VP9, GIF palette steps) and progress parsing behave the same on 9.1. 9.1 is a new major line (released 2026-11-19), 9.1.x patch releases will follow; 8.1.4 is a patch of an older line. | Release dates by tag; no test run.                                                                                                                                                                                         | Low        |
| C12 | libwebp itself has a decoder for animations, `WebPAnimDecoder` in `libwebpdemux` (header `webp/demux.h`), which returns whole RGBA canvases frame by frame with timestamps, and the example tool `anim_dump` writes every frame to PNG, TIFF or PAM files. BtbN's libwebp script patches `libanim_util` out of the build because its dependencies are disabled, so the pinned bundle has no `anim_dump` and no libwebp command-line tools. The libwebp tools `dwebp` (one still image) and `webpmux -get frame` (extract one frame) are separate programs that do not decode a whole animation in one call. | Header text via libwebp-sys vendored copy and libwebp's `examples/anim_dump.c` (search results, not opened); BtbN `scripts.d/50-libwebp.sh`. The libwebp tools docs page could not be fetched.                           | Medium     |
| C13 | libwebp is BSD-3-Clause (own `COPYING` file, "Copyright (c) 2010, Google Inc.", the usual three clauses); latest release read in `NEWS`: 1.6.0 (2025-06-30). BSD-3-Clause is on the repository's allow list (`deny.toml`, `licenses/allowed.json`). Its patent grant text was not read. | libwebp `COPYING` and `NEWS` (chromium.googlesource.com/webm/libwebp).                                                                                                                                                     | High (licence), Low (patents) |
| C14 | Rust crates (crates.io, read 2026-12-14): `image-webp` 0.2.5, "MIT OR Apache-2.0", pure Rust, updated 2026-12-02; its README says the decoder handles lossless, lossy, alpha and **animation**, with "no unsafe code" in the crate and its dependencies, and speed 70 to 100% of libwebp. `image` 0.25.10, MIT OR Apache-2.0 (uses `image-webp` for WebP; its animation API for WebP was not checked). `webp-animation` 0.10.0, MIT OR Apache-2.0, "a high-level Rust wrapper for decoding and encoding WebP animations" (wraps libwebp). `libwebp-sys` 0.14.5, MIT (bindings; compiles and statically links libwebp, so the shipped code is also BSD-3-Clause), updated 2026-11-28. `libwebp-sys2` 0.2.0, BSD-3-Clause, raw bindings. All licences are on the allow list. | crates.io API; `image-webp` README.                                                                                                                                                                                         | High (metadata), Medium (README claims) |
| C15 | The app today has no image-decoding crate and no libwebp; `Cargo.toml` and the crate manifests mention neither `image` nor `webp`. Every conversion, probe and thumbnail goes through the bundled FFmpeg (S005). | `grep` of manifests.                                                                                                                                                                                                        | High       |

## Options

A. **Move the pin to the BtbN `n9.1` build** (same release set, new file name,
   hashes and DLL names).
   - For: decoding, probing and conversion of animated WebP then work with the
     path S005 already has; no new code path, no new dependency, no new
     licence; the lossless test was bit-exact; one decoder for every format
     (the "one engine" idea of D-036). 9.1 is also the line that gets the
     fixes from now on, so this move is probably needed eventually.
   - Against: a new major FFmpeg line right after its release; C11 is
     unmeasured, so the S005 tests must pass before anyone trusts it; the
     pinned manifest, `scripts/ffmpeg.mjs` tests and `probe.rs` change (C9,
     C10); D-044 and its records need a dated update. Animated WebP is decoded
     as `argb`, so a WebP to JPG or video goes through a colour conversion
     (alpha is flattened by the encoder step as for any RGBA source, not
     measured further).
   - Effort: small to medium, mostly the S005 test run and the manifest.
     Works for every future AI or image feature that reads frames through
     FFmpeg. Matches the "pin by dated release" rule.

B. **Stay on 8.1.4 and add a libwebp decode path in the app.**
   - B1, `image-webp` (or `image`) in Rust: pure Rust, no unsafe code claimed,
     MIT OR Apache-2.0, no C build. Animation decoding exists (C14). Output
     would be RGBA canvases in memory; the app then needs to hand frames to
     FFmpeg (a raw video pipe, or temporary PNG files) with timestamps taken
     from the file. Needs a spec (S010 or a new one), tests with the same
     fixtures as FFmpeg, and a decision on who composes frames (the crate
     composes the canvas per the WebP spec; not verified here).
   - B2, `libwebp-sys` or `webp-animation`: wraps the reference decoder
     (`WebPAnimDecoder`), the most exact behaviour; compiles C code (a C
     toolchain is already needed for the Windows build tools, the build time
     grows) and adds a BSD-3-Clause C library to the licence inventory
     (`third_party/inventory.json`, source offer for GPL-3.0 stays unaffected).
   - Against both: a second decoder to keep in step with FFmpeg's file
     handling (cancel, progress, temporary names and the like of S004 and
     S005 would have to be redone for this path); the bundled FFmpeg still
     cannot open the file for probing, so the app would need its own
     "is it animated, how many frames, how long" code.
   - Effort: medium to large; the only advantage is staying on 8.1.

C. **Keep animated WebP as not usable** (Quick Drop shows static WebP only and
   refuses animated files with a clear message; one line in the S010 spec).
   - For: zero work now; the limit is temporary, because the next time the pin
     is raised (to 9.1 or a later line) support arrives with no code except the
     probe name.
   - Against: a visible feature gap in a converter whose pitch is dragging
     any image or animation; WebP is a common animation format (output of
     the app itself: `libwebp_anim` makes animated WebP, so the app can write
     files it cannot read back). Real users will hit it.

D. **Pin master** (`ffmpeg-N-129980-g60a52807d7`, the same autobuild).
   - Not recommended: it is not a release, it is replaced daily, and it moves
     ahead of 9.1. Only listed because it was the first idea for "latest".

## Recommendation

Option A, with C as the stopgap until it is done. Reasons: the capability
exists upstream in a released version, BtbN already builds it, it was measured
here to work (including bit-exact lossless with alpha), it keeps one engine,
and it adds no dependency or licence question. The work to do first is the
S005 test run on 9.1 and the `webp_anim` container name in `probe.rs`.
If the owners do not want a new major FFmpeg line yet, B1 (`image-webp`) is the
cleaner fallback than B2: no C code, same licences as the rest of the Rust
dependencies, but it is a new decoder path with its own spec.

## Open questions

1. Do the S005 tests (`npm test`, with the crate tests in `crates/ffmpeg`) and
   the real-app tests pass with the 9.1 build? Not run here; the instruction
   was to change no other file.
2. Is 9.1.x (patch releases) or 9.0.x preferable to the first 9.1? BtbN builds
   no 9.0, and `n9.0.3` (2026-11-27) exists upstream. The `n9.1` BtbN build
   tracks the 9.1 release branch, so it picks up patch fixes by itself.
3. Do the owners accept "animated WebP decodes as `argb`" for S010 previews,
   or should the interface convert? Not measured further.
4. Seeking, looping and first-frame thumbnails in the 9.1 demuxer: commits in
   2026-10 fixed seeking and keyframe flags (`45714cee10`, `078f7e7f48`,
   `3a3f5e24a9`), so the code was still moving in October. A test with a
   large file and `-ss` was not made.
5. Trac ticket #4907's final state and any known open bugs of the new decoder
   (blend and dispose modes, odd offsets) were not read. The test files from
   the pinned encoder use the encoder's defaults; hand-made files with
   unusual dispose and blend settings were not tested.
6. The libwebp patent grant (relevant to the codec-patents note) was not read.
7. Whether the owners want to count B1 or B2 as "linking a library into the
   core" in the sense of D-028 and D-007 (new inventory entries).

## Scratch files (outside the repository, not kept)

Test files and the 9.1 asset sit in the session scratchpad,
`...\scratchpad\webp` and `...\scratchpad\btbn91`. They are disposable.
