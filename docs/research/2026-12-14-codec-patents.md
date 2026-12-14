# Codec patents: H.264 and HEVC in a free GPL converter

Research note, 2026-12-14. Evidence for the owners before spec 005 is
merged, and for D-044 (a GPL FFmpeg build with x264 and x265). It answers
open question 6 of `2026-12-13-ffmpeg-integration.md`. This note records
findings; it decides nothing. Decisions live in `docs/DECISIONS.md`.

**This is not legal advice.** Patent questions depend on the country, the
exact product and the facts. Nothing below replaces a patent lawyer.

## How it was made

- Research: Claude Opus 5.5, one agent, at low effort (the setting it was
  given). No sub-agents.
- **No challenge step.** No different model has checked these claims yet.
  AGENTS.md puts licences among the risky topics that call for several
  independent reviews before an owner decision.
- Sources: the pools' own pages and documents (Via LA, Access Advance),
  Microsoft Learn, the AOMedia patent licence, the FFmpeg, VideoLAN,
  Debian and OpenH264 pages, the x264 and x265 projects, plus press and
  mailing-list reports where no primary source was found. Some primary
  pages could not be read (Fedora's legal pages blocked the fetch, the x265
  FAQ answered "too many requests", the Via LA AVC FAQ and summary PDF
  returned 404). Those gaps are marked.
- The configure line of the pinned build was read from
  `third_party/binaries.toml`. No repository file other than this note was
  changed. Web searches used generic technical terms only.

## Result

1. **There is no exemption for free or open-source software** in any pool
   document found. The pools license "units" of encoders and decoders
   whoever distributes them. Free distribution is not shown to be outside
   the licences, and Cisco pays royalties on free OpenH264 downloads.
2. **The risk is real but, so far, theoretical for projects like this
   one.** Comparable free projects (VLC, HandBrake, Shotcut, OBS) ship x264
   and often x265 and have not been sued, as far as found. Enforcement in
   Europe is real for HEVC, but it has targeted device makers (Dolby against
   Roku, Munich, 2025).
3. **H.264 and HEVC are now very different.** A community-kept list puts
   the last European H.264 patents as expired on 2025-01-26, while US
   patents run until about 2031. HEVC patents run well into the 2030s, are
   in two pools plus outside holders, and are actively enforced in Germany.
4. **Dropping x264 and x265 does not remove the question.** Any FFmpeg
   build also contains native H.264 and HEVC **decoders**, which the pools
   license too, and the pinned build contains other patent-pool codecs
   (C17). A converter has to decode the HEVC files phones produce.
5. **Using the operating system's encoders and decoders moves the codec
   out of the app.** Windows and macOS ship licensed H.264 encoders, and
   a 2016 HEVC Advance policy said software using existing hardware owes no
   royalty. But removing FFmpeg's own decoders also breaks FFmpeg's
   hardware decoding, so this option is a large engineering change, not a
   build flag.

## Claims

Confidence: **High** (primary source read, or several consistent sources),
**Medium** (one good source, or a primary source that is old or
indirect), **Low** (reports, opinions, or inference).

### The patent pools

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C1  | Via LA's AVC/H.264 licence counts a "unit" as a decoder, an encoder, or one product with both. For PC products: units 1 to 100,000 a year free (for one legal entity in a group), then $0.20 each up to 5 million, then $0.10. Enterprise cap $9.75 million a year since 2017. | High | Via LA AVC/H.264 programme page |
| C2  | The Via LA AVC page says nothing about free or open-source software. MPEG LA said in 2010 that its licences "do not make any distinction for products offered for free". | Medium | Via LA page (silence); 2010 statement quoted in press and mailing lists |
| C3  | Internet video that is free to viewers carries no AVC royalty for the life of the licence; this concerns content, not the converter itself. | High | MPEG LA announcement 2010, Via LA streaming terms |
| C4  | Patent licences for HEVC are split: Access Advance's HEVC Advance pool, and the former Via LA HEVC/VVC pool, which Access Advance bought in December 2025 and now runs as "VCL Advance". Neither guarantees that it holds every essential patent. | High | Access Advance press release 2025-12-15; Via LA HEVC/VVC page |
| C5  | VCL Advance (ex-Via HEVC): units 1 to 100,000 a year free, then $0.30 per unit in Region 1 (which includes Europe and the US). Cap $30 million. | High | Via LA HEVC/VVC page |
| C6  | HEVC Advance (July 2026 overview): "All HEVC Software" pays $1.00 per copy in Region 1 ($0.50 in Region 2) at the best in-compliance rate, $1.333 at the standard rate. No free units; a $25,000 annual credit for licensees in compliance. Region 1 includes every EU member state. | High | HEVC Advance Program Overview, July 2026 |
| C7  | HEVC Advance licenses parties that "Sell" consumer products, including software, and says royalties are due "for HEVC Software Sold separately from a device". Whether a free download is a "Sale" is not defined in the public overview. | High (text), Low (meaning) | Same overview |
| C8  | In 2016 HEVC Advance said application software downloaded after a device's sale owes no royalty, and named VLC, HandBrake and Firefox as examples. Software that only uses an existing hardware decoder owes none. Exceptions included standalone products marketed for "advanced HEVC" at $45 or more. Whether this still applies under the 2026 terms is unknown. | Medium | Streaming Media report, 2016-11-22 |
| C9  | Avanci Video licenses AV1, HEVC, VVC, VP9 and MPEG-DASH to **internet streaming services**, not to desktop software. | Medium | Avanci Video page and launch coverage |
| C10 | The pools' primary targets are branded sellers of end products. MPEG LA has said a licence passes downstream to end users, and pools reserve the right to pursue any infringer. | Medium | HEVC Advance overview (footnote on who needs a licence); 2010 reports |

### Patents in force and enforcement

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C11 | Last H.264 patents (High profiles, priority before 2005-03-01): Europe expired 2025-01-26 (EP 1709801, EP 2384002); Japan 2025-08-09; China 2025-08-16; Canada 2024-03-30; Brazil 2030-11-10; US 2031-05-22 (US 8374237). | Medium | Wikimedia Meta page "Have the patents for H.264 MPEG-4 AVC expired yet?", community-kept, not legal advice |
| C12 | Via LA's AVC list still had 2,647 active patent entries on 2026-05-01 (about 28 % of all entries). Their countries were not broken down; some may cover later H.264 extensions not in C11. | Medium | IPKat guest post, July 2026, from Via LA data |
| C13 | HEVC patents are enforced in Europe: Dolby (an HEVC Advance licensor) won a preliminary injunction against Roku in Munich on 2025-11-19 (EP 2 777 270), the first European preliminary injunction on a standard-essential patent. A UPC Mannheim HEVC decision in June 2026 concerned a streaming service. | High | Access Advance press release 2025-11-24; law-firm commentary |
| C14 | No lawsuit by a pool or licensor against a free, non-commercial desktop app (VLC, HandBrake, Shotcut, OBS, FFmpeg) was found. Absence of evidence only. | Low | Searches only |

### Europe and Spain

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C15 | The EPC excludes programs "as such", but the EPO grants patents on programs with a "further technical effect", and its Guidelines name video compression as an example. European codec patents exist and are enforced (C11, C13). VideoLAN's view that software patents do not apply to it in France is a legal position, not a settled rule. | High | EPO Guidelines G-II 3.6; VideoLAN legal page |
| C16 | Spain is outside the Unitary Patent and the Unified Patent Court. A European patent validated in Spain is enforced in Spanish courts; a download offered into Germany or another UPC state could be reached there. | Medium (status), Low (reach) | Bird & Bird UP/UPC map; Kluwer Patent Blog |

### What the pinned build contains

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C17 | Besides x264 and x265, the pinned BtbN build enables other encoders or decoders of pooled or patented formats: FFmpeg's native H.264, HEVC and VVC decoders, `libkvazaar` (a second HEVC encoder), `libvvenc` (VVC), `libopenh264`, `liblcevc-dec`, `libxavs2`, `libdavs2` and `libuavs3d` (AVS2, AVS3), plus native AAC and others. Their patent status was not researched. | High (flags), not researched (status) | `third_party/binaries.toml` configure line |
| C18 | Cisco pays the AVC royalties for OpenH264 only for **its own binary, downloaded at install time**. A copy compiled from source, as in the BtbN build, is not covered. OpenH264 only supports the baseline profile in its encoder. | High | OpenH264 FAQ |

### What other free projects do

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C19 | VideoLAN (France) says neither French law nor European conventions recognise software as patentable, so software patent licences do not apply to VLC. | High | videolan.org/legal |
| C20 | HandBrake, Shotcut and OBS ship x264, and HandBrake and Shotcut ship x265, in their own builds. None of them publishes a patent statement that was found. | Medium | Project documentation and release notes |
| C21 | Fedora keeps H.264 and HEVC out: its `ffmpeg-free` disables the native H.264, HEVC and VC-1 decoders and has no x264 or x265, and since 2022 its Mesa leaves out VA-API H.264 and HEVC. Stated reason: legal exposure for Red Hat and other distributors. H.264 comes only from Cisco's OpenH264 binary in a separate repository. | High | Fedora devel list 2022; LWN; Fedora OpenH264 wiki |
| C22 | Debian's policy says it "will not knowingly distribute software encumbered by patents", yet x264 and x265 are in Debian main. Practice and policy differ. | High | debian.org/legal/patent; Debian package tracker |
| C23 | Chromium's open-source builds leave H.264 out by default ("patent portfolio licensing requirements"); Google Chrome includes it. Firefox does not bundle H.264 and uses the operating system's decoders, with Cisco's OpenH264 only for WebRTC. | High | Chromium audio-video notes and code reviews; Mozilla support |
| C24 | FFmpeg's legal page: for commercial products "you might have a problem", and MPEG LA "is vigilant and diligent". For private use there is "remarkably little reason to be concerned". | High | ffmpeg.org/legal.html |

### The encoders' own projects

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C25 | x265's GPL and its commercial licence (MulticoreWare) cover copyright only, not patents; the x265 documentation tells distributors to license patents themselves and points to the pools. | High (docs), Medium (FAQ, not re-read) | x265 documentation; x265.org FAQ via search |
| C26 | x264's commercial licence (x264 LLC, 2010) also excluded patents; the pool rules make the product maker pay, not the encoder's author. | Medium | x264-devel mailing list, 2010 and 2011 |

### Operating-system encoders and decoders

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C27 | Windows has an inbox Media Foundation H.264 encoder (`mfh264enc.dll`, Baseline, Main and High) since Windows 7, and uses a certified hardware encoder in its place when present. FFmpeg can reach it through `h264_mf`. | High | Microsoft Learn, H.264 Video Encoder |
| C28 | The Media Foundation HEVC encoder (`mfh265enc.dll`, Main profile only) needs Windows 10 or later and, in practice, the HEVC Video Extensions ($0.99 in the Microsoft Store unless the PC maker preinstalled them) and usually HEVC hardware. | High (doc), Medium (store details) | Microsoft Learn, H.265 Video Encoder; press reports |
| C29 | Via LA's AVC licence for products built into a PC operating system includes the end user's right to use its encoders and decoders "for personal and consumer (including internal business) purposes". An app that calls the OS encoder distributes no AVC unit of its own. This is a reading, not a pool statement. | Medium | Via LA AVC page; inference |
| C30 | FFmpeg also wraps vendor hardware encoders (`h264_nvenc`, `hevc_nvenc`, `h264_qsv`, `h264_amf`, `hevc_amf`) and, on macOS, `h264_videotoolbox` and `hevc_videotoolbox`. The pinned build enables AMF, NVENC and oneVPL. | High | FFmpeg documentation; `binaries.toml` |
| C31 | FFmpeg's hardware **decoding** (D3D11VA, DXVA2, VideoToolbox, VAAPI) runs inside its native H.264 and HEVC decoders, which parse the stream in software. Disabling those decoders, as Fedora does, also disables that hardware path. Decoding without them needs the OS's own decoder outside FFmpeg (Media Foundation, VideoToolbox) or vendor-specific decoders. | Medium | FFmpeg architecture; Fedora `ffmpeg-free` (C21); not tested here |
| C32 | Windows "N" editions ship without Media Foundation codecs unless the Media Feature Pack is installed. | Medium | Microsoft documentation, from memory, not re-read |

### Royalty-free formats

| ID  | Claim | Confidence | Source |
| --- | ----- | ---------- | ------ |
| C33 | AV1 comes with the AOMedia Patent License 1.0: royalty-free, worldwide, for encoders and decoders, with defensive termination against anyone who sues over an implementation. VP9 has a similar Google grant. | High (AV1), Medium (VP9) | aomedia.org patent licence |
| C34 | Sisvel runs AV1 and VP9 pools that claim patents and charge consumer **devices** (VP9: EUR 0.18 to 0.24 per display device); no content royalty. Software encoders were "not ruled out" in 2019; no later statement found. | Medium | Sisvel pages; Streaming Media 2019 |
| C35 | The pinned build already has royalty-free encoders: `libsvtav1`, `libaom`, `librav1e` (AV1) and `libvpx` (VP8, VP9), plus `libdav1d` for AV1 decoding. | High | `binaries.toml` configure line |

## Options for the owners

Each option is described with its trade-offs; none is recommended as a
decision. "Risk" means the chance of a demand or a lawsuit, which
nothing found can measure.

### A. Ship as decided: GPL FFmpeg with x264 and x265

- **For:** the best encoders; the same choice as HandBrake and Shotcut
  (C20); no change to D-044 or S005; H.264 in Europe looks out of patent
  (C11).
- **Against:** HEVC encoding and decoding stay exposed to two pools and
  outside holders who enforce in Germany (C13); US H.264 patents until
  about 2031 for US users; the build also carries other pooled codecs
  (C17). No pool exempts free software (C2, C7). If downloads ever exceed
  100,000 a year, the Via LA free tier would no longer cover the app even
  if it took a licence (C1, C5).
- **Variants that lower exposure without changing the product:** trim the
  build to the codecs the specs need (C17: VVC, AVS, LCEVC, kvazaar,
  OpenH264 from source); never charge for the app or the codec features
  (C8's 2016 policy turned on sales and price).

### B. Keep x264, drop x265 (and kvazaar)

- **For:** removes the HEVC **encoder**, the part closest to "advanced HEVC
  video functions"; keeps high-quality H.264; H.264's European patents
  have expired (C11).
- **Against:** HEVC **decoding** stays in FFmpeg, and a converter needs it
  for phone video; users lose HEVC output unless option C adds it through
  the OS. Still US exposure for H.264 until about 2031.

### C. OS and hardware encoders for H.264 and HEVC; FFmpeg keeps only royalty-free encoders

- **For:** the codec comes from Microsoft, Apple or the GPU maker, who are
  licensees (C27 to C30); closest to what Firefox does (C23). FFmpeg could
  then be an LGPL build, which reopens D-007's reasoning.
- **Against:** the Media Foundation software encoder is weaker than x264
  and lacks 10-bit; HEVC output needs the paid extension or hardware (C28);
  N editions lack codecs (C32); results differ per machine, which hurts
  reproducible output. **Decoding is the hard part:** removing FFmpeg's
  H.264 and HEVC decoders also removes its hardware decoding (C31), so the
  app would need its own Media Foundation and VideoToolbox decoding path.
  Without that, only the encoders move and decoding stays as in A.

### D. Default to AV1 or VP9 and offer H.264 and HEVC as options

- **For:** royalty-free by licence (C33); the encoders are already in the
  build (C35); AV1 compresses better than H.264.
- **Against:** users of a converter mostly expect MP4 with H.264; older
  devices and some editors do not play AV1; Sisvel claims on AV1 and VP9
  devices (C34). It changes the default only: unless combined with B or C,
  the patent exposure of A remains.

### E. Take pool licences

- **For:** removes the doubt for the pools that are signed.
- **Against:** three or more agreements with reporting (Via LA AVC, HEVC
  Advance, VCL Advance) and still no cover from holders outside the
  pools; HEVC Advance has no free tier (C6), so about $1 per copy in
  Europe beyond the $25,000 credit. How a per-copy patent licence fits
  GPL-3.0 sections 11 and 12 (and GPL-2.0 section 7 for x264 and x265)
  needs a lawyer. No comparable free project was found doing this.

Options combine. For example, B with C for HEVC output, D for the
default, and A's trimming of unneeded codecs.

## Open questions for the owners

1. Which risk is acceptable for a free app distributed from Spain: is
   "comparable free projects have not been sued" (C14, C20) enough, or is
   Fedora's line (C21) the standard?
2. Is the app distributed worldwide from the first release, including the
   US, where H.264 patents last until about 2031 (C11)? Would app stores
   (Microsoft Store, Mac App Store) change who counts as the distributor?
3. Must a converter read HEVC from day one? If yes, options B and C do not
   remove HEVC decoding without the extra work in C31.
4. Should the pinned build be trimmed to the codecs the specs need (C17)?
   This is independent of the other choices and lowers exposure.
5. Does the 2016 HEVC Advance software policy (C8) still apply under the
   2026 terms, and is a free download a "Sale" (C7)? Only Access Advance or
   a lawyer can answer.
6. Would a paid support option (D-007's "way to support its development")
   or paid official builds turn the app into a "sold" product under the
   pools' terms?
7. Should this note get an independent challenge by a different model, or
   a lawyer's opinion, before S005 is merged? AGENTS.md treats licences as
   risky work.

## Main sources

- Via LA: AVC/H.264 programme page (royalty table, caps, OS clause); HEVC/VVC
  programme page.
- Access Advance: HEVC Advance Program Overview July 2026 (PDF); "Where and
  when is a royalty due"; press releases 2025-11-24 (Dolby v. Roku) and
  2025-12-15 (Via HEVC/VVC acquisition).
- Streaming Media: "HEVC Advance Makes Some Software Royalty Free"
  (2016-11-22); Sisvel VP9 and AV1 pool coverage (2019).
- Avanci Video page and launch coverage; Sisvel video coding platform page.
- AOMedia Patent License 1.0 (aomedia.org).
- Wikimedia Meta: "Have the patents for H.264 MPEG-4 AVC expired yet?"
  (edited 2026-12-14); IPKat guest post on SEP expiry, July 2026.
- EPO Guidelines for Examination G-II 3.6; Bird & Bird UP and UPC map
  (Spain); Kluwer Patent Blog on Spain and the UPC.
- VideoLAN legal page; FFmpeg legal page; Debian patent policy and package
  tracker; Fedora devel list (2022, Mesa VA-API) and Fedora OpenH264 wiki;
  LWN; Chromium audio-video notes; Mozilla support articles on H.264 and
  OpenH264.
- OpenH264 FAQ; x265 documentation and FAQ (via search); x264-devel mailing
  list (2010, 2011).
- Microsoft Learn: H.264 Video Encoder, H.265/HEVC Video Encoder.
- The repository: D-007, D-036, D-044, S005-R1, `third_party/binaries.toml`,
  `docs/research/2026-12-13-ffmpeg-integration.md`.
