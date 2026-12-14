# AGENTS.md

Instructions for any coding agent (and any person) working in this repository.
Read this file, then `CONSTITUTION.md`, before doing anything else.

## What this project is

Mediapp (working codename) is an open-source desktop app by Ekiar Studio that
converts and edits images, video and animations by drag and drop, and grows
into a workspace for local and cloud AI workflows. Product definition:
`specs/000-product/spec.md`. Decisions taken so far: `docs/DECISIONS.md`.

Stack: Tauri 2, Rust core, Svelte 5 + TypeScript interface, SQLite, FFmpeg as a
bundled sidecar, ONNX Runtime for local AI, ComfyUI and cloud services through
adapters.

## Hard rules

### Commits and pull requests

- **No AI attribution of any kind.** No `Co-Authored-By` trailer for an AI, no
  `Claude-Session` or similar session trailer, no "Generated with ..." line, and
  no mention of an AI, an assistant, a model or a tool name in commit messages,
  pull request titles or pull request descriptions.
- Commit or push only when the human asks. Never commit on the default branch
  without being told to; create a branch first.
- Commit subject: imperative, under 72 characters, prefixed with the spec ID
  when the change belongs to one, for example `S014: add speed step`.
- Never commit secrets, API keys, model files or media test files over 1 MB.

### Process

- This repository uses spec-driven development. **No spec, no code.** The
  process is in `specs/README.md`; follow it exactly.
- A spec, a plan and an amendment to `CONSTITUTION.md` each need a human's
  approval before the next step. Do not approve your own work.
- If a product decision is missing or two sources disagree, stop and ask the
  human in chat. Do not guess and do not invent requirements.
- Do not modify `CONSTITUTION.md` or an approved `spec.md` as a side effect of
  another task. Propose the change, with the reason, and wait.

### Scope of this repository

- The website (ekiarstudio.com), the store listing and the support or payment
  page belong to the separate **EkiarBrand** project. This repository only links
  to them. See `docs/handoff/ekiarbrand-brief.md`.

## Model and effort per task

Every agent, sub-agent and task uses a model and a reasoning effort matched to
the complexity of that small task. Split work into small tasks first, then pick
the tier for each one. Never use the most capable tier by default, and never
use a cheap tier for work whose mistakes are expensive.

| Kind of task | Model tier | Effort |
|---|---|---|
| Mechanical: fetch or read a page, search files, rename, format, move text, fill a template | Small and fast | Low |
| Routine: research a known question, write a straightforward test or function, update docs from decided facts | Middle | Medium |
| Hard: write or review a spec or plan, architecture, concurrency, security, licences, data formats, debugging an unclear failure | Most capable | High |
| Critical: adversarial review before an owner approval, anything hard to undo | Most capable, and a different model from the one that wrote the work | High |

Adversarial reviews scale with what is at stake. None for small or routine
changes. One review, by a different model, for a normal spec, plan or batch.
Several independent reviews for risky work: security, data formats,
licences, anything hard to undo, or large changes. A spec or plan still
needs the owners' approval either way.

Raise effort above high only when a run at high has shown it misses things;
on the newest models the gains above high are uneven and the cost is not.

Current mapping, approved by the owners on 2026-12-13: small and fast is
Claude Haiku 5.5, middle is Claude Sonnet 5.5, most capable is Claude Opus 5.5.
Claude Fable 5.2 at high effort may be used when a task truly needs it, such
as the critical row. Do not overdo it: one agent instead of several, and no
sub-agent at all, when the task is small enough to do directly.

When a task turns out harder than its tier, stop and redo it one tier up
rather than pushing on.

Before launching any plan, sub-agent or multi-agent workflow, tell the owners
in chat what each piece will do and the model and effort it will use. When
reporting delegated work, say which model and effort each piece actually used.

## How to work on a task

1. Find the spec. Every task traces to `specs/NNN-slug/`. If there is none, the
   task is to draft one from `specs/_templates/spec.md`, by interviewing the
   owner one question at a time. Write no code while specifying.
2. Check its status in `specs/ROADMAP.md`. Only `Approved` or `In progress`
   specs may be implemented.
3. Read the spec and its `plan.md`, then take the next open task in `tasks.md`.
   Once the owners have approved a spec and its plan, implement all of its
   tasks in order in one batch, with tests first for each, and report once
   at the end.
4. Write the test first. Name the requirement's ID in the test, for example
   `s014_r2_keeps_audio_pitch`.
5. Implement the smallest change that makes it pass.
6. If the code had to differ from the spec, the spec is wrong or the code is.
   Decide which with the human and fix that one. Never leave them disagreeing.
7. A new or changed requirement: do not touch code. Edit the spec, show the
   diff and wait for approval.

## When you finish any task

- Run the tests and the linters and report the real result, including failures.
- Tick each task in `tasks.md` as it is verified, and stop after the last
  task of the approved plan. Do not start the next spec unasked.
- Say what you changed, what you verified and what you did not verify.
- Treat your own output as a draft: a human reviews every change before it is
  merged.

## Repository layout

```
AGENTS.md            this file
CLAUDE.md            imports this file for Claude Code
CONSTITUTION.md      non-negotiable rules
specs/               specs, plans, tasks, roadmap, templates
docs/DECISIONS.md    dated log of product and technical decisions
docs/plan/           the original plan and interface mockups (HTML)
docs/handoff/        briefs for other projects
docs/research/       dated research notes; evidence, not decisions
```

The app lives in `src-tauri/` (the Rust shell) and `src/` (the Svelte
interface); `scripts/` holds the project's Node scripts and `tests/` their
tests. Spec 003 adds engine crates under `crates/`.

## Setup (Windows 11)

1. Install these tools. `scripts/tool-versions.json` holds the minimums.
   - Git 2.40 or later.
   - Node.js 24.15 or later on the 24 line, or 26 and later (25 is not
     supported). npm comes with it.
   - rustup. It installs the pinned Rust compiler (`rust-toolchain.toml`) by
     itself during setup.
   - Visual Studio Build Tools 2022 or later, with the "Desktop development
     with C++" workload and a Windows SDK.
   - The WebView2 Runtime, which every Windows 11 already has.
2. Run `setup.cmd` from the repository root, in the Command Prompt or by
   double-clicking it. It installs the pinned Rust compiler, checks the
   tools and stops, naming the tool and the version it needs, if one is
   missing or too old. Then it installs the npm packages and every crate, and
   builds the interface. After that, the tests need no network connection.
   When double-clicked, it waits for a key at the end so you can read the
   result.
3. Start the app with `npm run dev`. In PowerShell, see the note below first.

## Commands

Every command is an npm script, run from the repository root.

| Command | What it does |
|---|---|
| `npm run dev` | Checks the tools, then starts the app in development mode: Tauri starts Vite on port 5173 (`interface:dev`) and opens the window. |
| `npm run check` | Builds the interface, then checks formatting and code quality: `cargo fmt`, `cargo clippy`, `svelte-check` and Prettier. |
| `npm test` | Builds the interface, then runs every test: Rust, Vitest and the spec check. On Windows it first makes the release build, and the real-app tests in `tests/app/` start that executable and open its window. |
| `npm run test:offline` | Runs exactly `npm test` with Cargo kept offline. |
| `npm run build` | Builds the interface, checks the licences of the packages inside it, removes its source maps, then builds the app's executable without an installer, in `target/release`. |
| `npm run specs` | Runs the spec check alone. |
| `npm run licenses` | Checks the tools it needs (cargo-deny too), regenerates `third_party/inventory.json`, then checks every npm package and Rust crate against the licence lists. Commit the inventory when it changes. Needs `cargo install cargo-deny@0.22.3 --locked` once. |
| `npm run doctor` | Checks that the required tools are installed and recent enough. |

The app reads `MEDIAPP_CONFIG_DIR`: when set, it keeps the user's choices
and window place in that folder instead of the user's local app data. The
real-app tests set it to a temporary folder, so they never touch your own
settings. It only moves where the user's own choices are kept.

Two helper scripts are used by the commands above and rarely run by hand:
`interface:dev` (the Vite development server) and `interface:build` (the
interface build into `dist/`).

**PowerShell.** On a default Windows 11, `npm` typed in PowerShell fails,
because the default script policy blocks `npm.ps1` (D-027). Choose one:
- Run the commands from the Command Prompt (`cmd`) instead.
- Or run this once in PowerShell, which allows signed and local scripts for
  your user only: `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`.

`npm run doctor` detects the blocked policy and prints both options. It
changes nothing by itself.

## Conventions

- Language: repository documents, code, comments and commit messages in
  English. Interface text in Spanish and English from the start. Chat with the
  owners in the language they use. Briefs in `docs/handoff/` are written in
  the language of the project that receives them.
- The chosen interface direction is part 2 ("Your mix, developed") of
  `docs/plan/combined.html`. Treat it as the visual reference, not as a spec.
- IDs: specs are `S` + three digits (`S014`), in folders `specs/014-slug/`.
  Functional requirements are `S014-R3`, written in EARS notation.
  Non-functional ones are `S014-N1`. Tasks are `T1`, `T2`... Open items are
  marked `[NEEDS CLARIFICATION]`. IDs are never reused or renumbered.
- Dates are written `YYYY-MM-DD`.
