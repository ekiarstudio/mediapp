# Decisions

Dated log of product and technical decisions. Newest at the bottom. A decision
is **Decided** (by the owners), **Proposed** (a recommendation waiting for the
owners) or **Open** (no recommendation agreed yet). A decision is never edited
after the fact; a new entry replaces it and names the one it replaces.

## Decided

### D-001 · Interface direction (2026-12-13)

The interface follows part 2, "Your mix, developed", of
`docs/plan/combined.html`: a fixed sidebar grouped Make / Organise / Automate,
a soft, modern look with large targets, and a node graph as one view of a
workflow, never a requirement. The other directions in `docs/plan/` are kept
for reference only.

### D-002 · Technical base (2026-12-13)

Tauri 2, a Rust core, and a Svelte 5 + TypeScript interface. SQLite for data.
FFmpeg as a bundled sidecar. ONNX Runtime for local AI. ComfyUI over its HTTP
and WebSocket interface. Cloud services behind one adapter interface. Chosen
for start-up time, memory use, installer size, direct access to local files
and one codebase for three platforms. Electron was the alternative and is the
fallback if the system webview blocks a required feature.

Svelte over React: Svelte compiles to plain JavaScript with almost no runtime,
which helps the start-up target, and updates only the part of the page that
changed, which suits a screen full of live progress. Components are shorter,
so there is less to review. The graph editor (S064) can use Svelte Flow, from
the team behind React Flow. Given up: React's larger ecosystem, the larger
pool of contributors, and AI agents' greater familiarity with React than with
Svelte 5 runes. A change later would rewrite the interface only, not the core.

### D-003 · The pad ships in the first release (2026-12-13)

Always-on-top window with pinned recipes, drop from any folder, progress,
"show in folder", and a button to open the main window. Dragging results out
of the pad into other apps comes later.

### D-004 · One concept at three depths (2026-12-13)

Quick action, recipe and workflow are the same thing at three depths. A recipe
is stored as a small workflow graph from the first release, so the graph
editor (phase 5) opens existing recipes without a migration.

### D-005 · Spec-driven development (2026-12-13)

Spec-first, then spec-anchored, with `AGENTS.md` and `CONSTITUTION.md`.
Process in `specs/README.md`. Plain Markdown, no dedicated tool.

### D-009 · No AI attribution (2026-12-13)

No AI co-author trailer, no session trailer and no mention of an AI or tool in
commits or pull requests. Recorded in `AGENTS.md`.

### D-010 · Website, store and support page live in EkiarBrand (2026-12-13)

This repository links to them and does not contain them. Brief:
`docs/handoff/ekiarbrand-brief.md`.

### D-016 · Constitution ratified, product spec approved (2026-12-13)

The owners ratified `CONSTITUTION.md` (version 1.0.0) and approved spec 000.
The product name stays undecided (D-006). The other open points of spec 000
are deferred decisions, listed there with the spec that must settle each.

### D-017 · Licence: GPL-3.0-or-later (2026-12-13)

Settles the licence part of D-007. The app's code is published under
GPL-3.0-or-later. The name, logo and mascot stay trademarks of Ekiar Studio.

### D-018 · Public repository from the start (2026-12-13)

The code repository is public on GitHub from its first commit.

### D-019 · Reference machine (2026-12-13)

Performance targets are stated for a mid-range laptop: 4 processor cores,
8 GB of memory, integrated graphics, solid-state drive.

### D-020 · Windows 11 only at first release (2026-12-13)

The first release supports Windows 11. Windows 10 is not supported. Replaces
the Windows part of the proposal in D-014; macOS and Linux remain phase 6.

### D-021 · Repository location (2026-12-13)

Under the studio's GitHub organisation, named `mediapp` until the product name
is chosen.

### D-022 · No outside code for now (2026-12-13)

Problem reports are welcome. Code from outside the studio is not accepted
until the owners revisit this at the first public release. This keeps open the
option of ever publishing under a different licence.

### D-023 · Exception to article XI for spec 001 (2026-12-13)

The window delivered by spec 001 is a placeholder without themes, languages or
keyboard access. No build is released to users before spec 002 is Implemented.

### D-024 · Spec 001 approved (2026-12-13)

The owners approved spec 001 and the update of spec 000 that marks the
licence and the reference machine as settled.

### D-025 · Model and effort matched to each task (2026-12-13)

Every agent and every task uses a model and a reasoning effort matched to the
complexity of that small task, not the most capable one by default. The rule
and its tiers are in `AGENTS.md`.

### D-026 · Node.js minimum (2026-12-13)

Node 24.15 or later on the 24 line, or 26 and later; 25 is refused. Reason:
the test tools (jsdom 31, Vitest 5) accept only those ranges. The studio
machine updates from 22.15.1.

### D-027 · npm in PowerShell (2026-12-13)

`AGENTS.md` documents two options for the default Windows 11 script policy,
which blocks `npm` in PowerShell: use the Command Prompt, or run
`Set-ExecutionPolicy -Scope CurrentUser RemoteSigned` once. Each person
chooses; the project changes no setting by itself.

### D-028 · Copyleft licences inside the app, one package at a time (2026-12-13)

Third-party GPL, LGPL and MPL-2.0 components inside the app are allowed only
one package at a time, with the reason logged here. Reason: a third-party GPL
component removes the option D-022 keeps open, and each one should be a
visible decision. AGPL needs the owners' decision per package (D-007).

### D-029 · Spec 001 amended; traceability rules clarified (2026-12-13)

S001-R17 now allows a second licence list for build and test tools that are
not distributed (A1). A new edge case says Superseded specs need no tests and
their IDs stay valid unless removed (A2). `specs/README.md` now says a test
name starts with the ID, comments do not count, run-time skips on other
systems count, and N requirements need no test.

### D-030 · Spec 001 plan approved (2026-12-13)

The owners approved `specs/001-app-skeleton/plan.md`, including its licence
lists, after the adversarial review and the decisions D-026 to D-029.

### D-031 · Spec check: stricter reading rules (2026-12-13)

A review of task T3 showed that unusual Markdown could make a requirement
disappear from the spec check without any warning. The owners approved four
rules that make such cases fail with a message instead: a code block that is
never closed, a second Status row, a spec file not named exactly `spec.md`,
and a Status that is not one of the five statuses with an optional note in
brackets. Code blocks are examples, numbered lists count, and a nested
requirement is its own item. The rules are in
`specs/001-app-skeleton/plan.md`, "Spec-and-test check rules".

### D-032 · Spec check: what counts as a test (2026-12-13)

A review of task T4 found ways a requirement could look tested when it was
not. The owners approved the stricter reading in six places:
- Tests expected to fail do not count.
- Tests declared conditionally do not count.
- Rust tests ignored on some systems do not count.
- Rust tests count only at module level and only when their module is
  always compiled.
- Folders named `fixtures`, `node_modules`, `target` or `dist` are never
  scanned, at any depth.
- Only `#[test]` and `#[path::test]` are recognised in Rust.

The rules are in `specs/001-app-skeleton/plan.md`, "Spec-and-test check
rules".

### D-033 · npm licence check: per-package rules (2026-12-13)

Three review rounds of task T14 shaped how per-package exceptions and
clarifications work, and the owners approved the result:
- LGPL-2.0, GPL-1.0-or-later and AGPL were added to the per-package list.
- Every exception must cite a decided entry in this file. An AGPL exception
  also needs its own decided entry that names the package.
- A clarification only reads licence text that the check cannot read. It
  never relabels a licence the lists already name.

The real lock file passed with no differences from the plan. The rules are
in `specs/001-app-skeleton/plan.md`, "Licence lists", under "Per-package
entries".

### D-034 · Source maps do not ship (2026-12-13)

The interface build writes source maps so the licence check can see which
packages are inside the bundle. Tauri embeds every file in `dist/` in the
executable, which would add about 530 KB of maps to the app. The owners chose
to have `npm run build` run the bundle licence check and then delete the maps
before Tauri builds the app.

### D-035 · MPL-2.0 crates pulled in by Tauri (2026-12-13)

Under D-028, these Rust crates are allowed MPL-2.0 one by one: `cssparser`,
`cssparser-macros`, `dtoa-short`, `option-ext` and `selectors`. Tauri pulls
them in: the first three and `selectors` through `tauri-utils` (its
`dom_query` dependency, used when building the app), and `option-ext` through
`dirs`, used by `tauri` and `wry`. They are the ones
the plan for spec 001 expected and the owners approved with it ("Licence
lists"). MPL-2.0 applies file by file and is compatible with
GPL-3.0-or-later, so the app's licence is unchanged; changes to those crates'
own files would have to stay under MPL-2.0. The first run of
`cargo deny check licenses` on 2026-12-13 found exactly these five and no
other crate outside the shipped list.

### D-036 · FFmpeg: separate program now, linked engine only where frames need it (2026-12-13)

Extends the FFmpeg part of D-002 ("FFmpeg as a bundled sidecar"), which the
owners reopened and then kept, with a path for later.
- Conversion, probing and progress run FFmpeg as a separate bundled program,
  one process per job (spec 005).
- The engine interface is built around capabilities, such as convert, probe,
  frame at a given time and stream of frames, never around FFmpeg options.
  Frames travel through their own transport layer: a pipe from the separate
  program for now.
- An engine that links FFmpeg's libraries into the Rust core may be added
  later, only for frame-level features such as live preview, timeline
  scrubbing and AI on video frames. It needs a spec that sets a measured
  target the separate program misses, and that spec chooses the crate, the
  build path and the licence check (D-028). Conversion stays on the separate
  program.
- Every FFmpeg build that ships is recorded in `third_party/binaries.toml`
  with its version, licence, build flags and hashes.

Reasons: a crash or hang on a bad file ends one job, not the app; cancelling
stops a process; jobs run in parallel across cores; the same command can run
on another machine or worker later; no C build of FFmpeg on three systems in
CI for a two-person team; FFmpeg can be updated without rebuilding the app;
and the option D-022 keeps open is not narrowed. The cost accepted: frames
for preview and AI pass through a pipe until a spec shows that is too slow.
Chosen by the owners in chat on 2026-12-13.

### D-037 · Accent colour: violet and orange, chosen by the user (2026-12-13)

Settles D-011. The app offers both looks of the chosen mockup (part 2 of
`docs/plan/combined.html`): Pad violet and Ekiar orange, each in a light and
a dark theme. The user chooses the colour and the theme. Details such as the
default and where the choice is made belong to spec 002. Chosen by the
owners in chat on 2026-12-13.

### D-038 · Bundled fonts under the SIL Open Font License (2026-12-13)

The app bundles the fonts of the chosen mockup, Manrope for the interface
and IBM Plex Mono for file names and numbers, so the look is the same on
every system and needs no network (article III). Both are under the SIL
Open Font License 1.1 (OFL-1.1), which is added to the licences allowed for
what the app ships; each font is listed in the inventory with its licence.
Chosen by the owners in chat on 2026-12-13, for spec 002.

### D-039 · Spec 002 plan approved (2026-12-13)

The owners approved `specs/002-design-system/plan.md` after one review by a
fresh Claude Opus 5.5 agent (the owners chose the same model that wrote the
plan). With it they approved a safety net for the hidden start: if the
interface has not reported ready 10 seconds after start, the app shows its
window anyway, titled with the codename, so a failed interface never leaves
an invisible app running.

### D-040 · Spec 002 details settled after the implementation review (2026-12-14)

After one review of the spec 002 implementation by Claude Fable 5.2, the
owners chose:

- The first window, 960 by 640, is reduced to fit the main screen when that
  screen is smaller, so its title bar is never out of reach (S002-R22
  amended).
- A window left partly outside the screen reopens moved inside it, and a
  window snapped to part of the screen reopens at its place before the
  snap. Both are written in the spec's edge cases; no other behaviour.
- The colour samples in Settings show each colour's accent in the theme in
  effect, instead of two fixed colours, and are checked for contrast like
  the rest of the look.

Chosen by the owners in chat on 2026-12-14.

### D-041 · Spec 003 approved (2026-12-14)

The owners approved `specs/003-workflow-engine/spec.md` after one clarify
review by Claude Fable 5.2, asking for the reviewed spec to be approved
without a further round: every answer the review proposed was accepted as
written. None of them reversed an answer the owners gave in the interview.

### D-042 · Spec 003 amended from the plan reviews (2026-12-14)

The two plan reviews raised three points the spec had to settle. The owners
told the team to go ahead with the proposed answers without a further
question: a setting a workflow leaves out takes its capability's default, the
same for every engine (R1); only one input of a submission makes a batch
(R9); and two stated fallbacks for macOS and Linux until those systems are
released (N2).

### D-043 · Plan 003 approved (2026-12-14)

The owners approved `specs/003-workflow-engine/plan.md` after two reviews
by different models (Claude Fable 5.2 and Claude Sonnet 5.5) and the changes
those reviews brought, including the spec amendment of D-042.

### D-044 · Specs 004 and 005: owners' choices and approval in advance (2026-12-14)

To finish phase 0 quickly, the owners chose in chat:
- FFmpeg ships as a GPL build that includes x264 and x265 (answers the
  research note's first question; D-007 expected it).
- The build is a pinned third-party build (BtbN FFmpeg-Builds), fetched by
  the setup and checked by SHA-256, with the address of its exact source
  recorded. The studio's own mirror comes before the first public release.
- A name clash gives `name (2).ext`, as the Windows Explorer does.
- Specs 004 and 005 and their plans are approved in advance, after one
  review by a different model whose proposed answers are taken unless they
  contradict an owner's decision; open doubts are still asked in chat.

### D-045 · H.264 and HEVC patents: ship as decided, trim what is unused (2026-12-14)

After the research note `docs/research/2026-12-14-codec-patents.md` (no
free-software exemption in the patent pools; no lawsuit found against
comparable free projects; HEVC patents still enforced in the EU), the
owners chose to keep the GPL build with x264 and x265 (D-044) and accept the
patent risk as a known risk, with these limits:
- The app names the encoder for every output format, so encoders no spec
  needs (kvazaar, vvenc, OpenH264 and the like) are never used.
- The studio's own build, before the first public release, leaves out the
  codecs no spec needs, and the risk is looked at again then, with the
  distribution countries and stores known.
This is a product decision, not legal advice.

### D-046 · Spec 010 approved (2026-12-14)

The owners approved spec 010 (Quick Drop) after one review, with these
choices: drop on the whole screen, and a drag anywhere in the window brings
Quick Drop; action cards, with "Convert to" as the first action; a card for
every action that fits at least one file, saying how many; drops add to the
waiting files; no card for a file's own format; folders taken to their
first level; a destination asked once per batch and used only for the jobs
that could not write; results kept until the app ends. The amendments it
makes to S002-R2, R3 and R16 and to S005-R4 are written into those specs
with the implementation, when their tests change.

### D-047 · Plan 010 approved; FFmpeg moves to 9.1 (2026-12-14)

The owners approved plan 010, after one review, and chose:
- The pinned FFmpeg moves from n8.1.4 to BtbN's n9.1 GPL build, the
  first line that decodes animated WebP (research note
  `docs/research/2026-12-14-animated-webp.md`), as the first task of spec
  010. The S005 tests must pass on it; D-044 and D-045 still apply.
- Two additions to approved specs, changing nothing existing: S003-R28
  lets an engine read a file outside the queue, writing nothing; S005-R3
  gives the reason a capability is unavailable as a code as well as a
  text. Both are written into those specs with the implementation.

### D-048 · Specs 011 to 017 approved in advance (2026-12-15)

The owners asked for the actions of Quick Drop (specs 011 to 017) in one
batch and approved their specs and shared plan in advance, after one review
by another model, as in D-044. They review everything before it is merged.
They chose:
- Speed cards 2x and 0.5x, keeping the pitch; crop cards 1:1, 9:16 and 16:9,
  centred. Other speeds and the free crop come with Tools (S018).
- Joining images asks only for the name, with one proposed; an exception to
  S000-R2 that follows S000's naming table.

### D-049 · Tools, recipes and pins (2026-12-18)

The owners approved spec 018 in chat, after one review by another model, with
the changes it asks for in specs 000, 002, 003, 005, 010, 011, 012, 016 and
017. They chose:
- Four tools in the first version: Convert, Crop and trim, Speed and audio,
  Animate. Trimming a video joins phase 1.
- One sample on screen; the same steps run on every file added.
- The preview is the original with the settings drawn over it. Videos the
  system cannot play show still pictures; a light copy to play them was not
  chosen for now.
- Speeds from 0.1x to 10x; three qualities (High, Normal, Small file).
- Recipes live in Library; four examples are pinned at first start; files
  dropped on a pinned recipe run at once.

### D-050 · Plan of spec 018 (2026-12-18)

The owners approved the plan in chat, after one review by another model, and
with it one change of the spec: converting a file to the format it already
has runs when the quality is High or Small file (S018-R25). The steps of a
tool are one capability that encodes once, so a recipe opened as a graph will
show one node.

## Decided in principle, detail open

### D-007 · Open source (2026-12-13)

**Decided:** the app is open source and has a way to support its development.

**Proposed licence: GPL-3.0-or-later.** Reasons: it lets the app ship complete
FFmpeg builds (x264 and x265 are GPL) and GPL libraries such as libimagequant
without a commercial licence; it keeps forks open; and it allows charging for
official builds. The alternative, a permissive licence (MIT or Apache-2.0),
would limit the app to LGPL builds of FFmpeg and exclude those libraries, in
exchange for letting others reuse the code in closed products. The name, logo
and mascot stay trademarks of Ekiar Studio and are not covered by the code
licence. AGPL components (for example gifski) need a separate check in the
plan of the spec that would use them.

### D-008 · How the app is supported and distributed (2026-12-13)

**Decided:** one support destination, linked from the website and from GitHub
(sponsor button), handled by a platform that takes care of taxes and payments.
**Idea from the owners:** a store listing, pay what you want, minimum about
10 EUR.

**Open:** which platform (see the brief), and which of these models:

- **A. Paid official builds.** Source is free on GitHub. The signed installer
  with updates is downloaded from the store, pay what you want from the
  minimum. Anyone may build from source. This is how some established GPL
  desktop apps fund themselves.
- **B. Free builds, voluntary support.** The installer is a free download. The
  store page is a pay-what-you-want "supporter" purchase with no minimum
  required to use the app.
- **C. Free builds, paid extras.** The installer is free. Supporters get
  something extra (early builds, recipe or workflow packs, their name in the
  app).

Under every model the payment is a sale of a digital product through the
platform, not a donation. The platforms that take over tax handling (Stripe
Managed Payments, Polar, Paddle) forbid donations in their terms, so under
model B the purchase must still deliver something. Whether the distinction
matters for the studio's taxes is a question for the studio's accountant.

First research (2026-12-13, figures and sources in the brief): provisional
order is Stripe Managed Payments, then Polar, with Gumroad as the
no-integration fallback. Lemon Squeezy is closing. Payhip and Shopify do not
take over the full tax and payment burden.

## Open

### D-006 · Product name

"Tesela" was rejected on 2026-12-13. Earlier candidates (Likine, Alfar,
Falcata, Greca, Caetra) were not chosen. New candidates, none checked yet for
trademarks, domains or existing apps:

| Name | Meaning | Why it fits |
|---|---|---|
| Trama | Weft; halftone screen; plot of a story | Three meanings, three parts of the app: weaving steps into workflows, images, video |
| Suelta | "Drop it", "let go" | Names the main gesture. Friendly, easy to say |
| Crisol | Crucible | Where material goes in and comes out transformed |
| Telar | Loom | Threads in, fabric out; matches the node graph |
| Rauda | Swift | Says "fast" in one uncommon word |

`mediapp` stays as the technical codename (folder, package and identifiers)
until a name is chosen, so the choice does not block spec 001.

### D-011 · Accent colour

Violet as in the chosen mockup, or Ekiar orange. The mockup has a switch to
compare both. Settled by D-037.

### D-012 · GPU support for local AI at first release of phase 3

Proposal: DirectML on Windows (covers NVIDIA, AMD and Intel) with CPU as the
fallback; CUDA and CoreML later.

### D-013 · First cloud services

Which services the first cloud adapters target.

### D-014 · Launch platforms

Proposal: Windows first; macOS and Linux in phase 6.

### D-015 · Use of the mascot in the app

Whether and where La Bicha appears (empty states, about screen, icon).
