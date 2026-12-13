# Spec 001 · Plan

| | |
|---|---|
| **Spec** | `spec.md` (Approved 2026-12-13) |
| **Status** | Approved (2026-12-13, D-030) |
| **Approved by** | The owners, 2026-12-13 |

HOW spec 001 will be built. No code yet. Versions were read from the package
registries and official documentation on 2026-12-13. Anything marked "confirm
on first build" was not run, because Rust is not installed on the studio
machine yet.

The owners settled the open points on 2026-12-13: the Node minimum (D-026),
npm in PowerShell (D-027), copyleft licences one package at a time (D-028),
and two amendments to the spec (D-029). The owners then approved this plan,
licence lists included (D-030). Four reading rules for the spec check were
added during T3 and approved (D-031), and six counting rules during T4
(D-032).

## Constitution check

| Article | How this plan respects it |
|---|---|
| I. Specs come first | The spec-and-test check (S001-R11 to R14) is built here and runs on every change. Before S001 is marked Implemented, a test runs the check on S001 as if it were Implemented. |
| II. Originals are never touched | The app reads and writes no files. Tests observe it from outside, through the window title and the process list. |
| III. Local first, private by default | The app makes no network request and sends no telemetry. |
| IV. One engine | The version comes from the Rust core; the interface only displays it. The engine itself arrives in spec 003. |
| V. Nodes are optional | Not applicable: no workflows yet. |
| VI. The interface never waits | Only one short call at start-up. |
| VII. Cross-platform by default | Built and tested on Windows, macOS and Linux in CI. Windows-only tests skip themselves at run time elsewhere, and the skip is visible in the output. |
| VIII. Engines are replaceable | Not applicable: no engines yet. |
| IX. Open formats | All configuration is in text files: TOML, JSON and YAML. |
| X. Clean licences | Licence gate and inventory (R15 to R17) cover every Rust crate for all three systems, every npm package and every bundled binary. |
| XI. Design system and accessibility | Exception D-023: the window is a placeholder and is never released to users before spec 002 is Implemented. |
| XII. Tests are the gate | Every R requirement maps to a named test under "Test strategy". The real-app tests stay in CI; they are never moved out without the owners' decision. |
| XIII. Smallest thing | One Rust crate, no engine crate yet, no browser driver, no task runner, no git hooks and no dependency bot. Each was considered and left out below. |

**Exceptions:** D-023 only, already approved with the spec.

## Approach

The repository becomes a Tauri 2 app with a Svelte 5 interface. The Rust side
is one crate, the Tauri shell in `src-tauri/`, inside a Cargo workspace at the
root, so spec 003 can add engine crates under `crates/` without moving
anything. The version lives only in the root `Cargo.toml`.

At start-up the window title is "Mediapp". The page calls `app_version`, shows
"Mediapp" and the version, then calls `app_ready` with the text it actually
rendered. The shell sets the window title to that text. An outside test can
therefore read, from the real app and without a browser driver, proof that
the page loaded, the command answered and the page showed the right value.
The moment the title changes is also the start-up time measured for N3.

Every contributor task is an npm script, because Node is needed anyway for the
interface. Anything longer than one line is a small Node script in `scripts/`
with no dependencies, tested with Vitest. A `setup.cmd` file at the root
covers the one thing an npm script cannot do: notice that Node itself is
missing. It then installs everything else, so a later test run needs no
network.

GitHub Actions runs one workflow on pull requests and on pushes to `main`.
Its jobs are listed under "CI". A final job, `ci-ok`, passes only if every
other job succeeded. The owners' ruleset requires only `ci-ok`, so renaming a
job never leaves the rule waiting for a check that no longer exists.

## Required tools (R4, R6)

`scripts/tool-versions.json` holds every minimum. `setup.cmd` checks Node
itself, because it cannot read JSON without Node; a test keeps its number
equal to the JSON file.

| Tool | Minimum | How it is detected |
|---|---|---|
| Git | 2.40 | `git --version` |
| Node.js (D-026) | 24.15 on the 24 line, or 26 and later; 25 is refused | `node --version`, checked against the range that Vite, Vitest and jsdom all accept |
| npm | the one bundled with that Node | `npm --version` |
| rustup | any | `rustup --version`. The compiler version is pinned by `rust-toolchain.toml` (1.100.1); rustup downloads it during setup, so "Rust too old" cannot occur. |
| Rust host | `x86_64-pc-windows-msvc` | `rustc -vV`, host line |
| Microsoft C++ build tools with a Windows SDK | Visual Studio Build Tools 2022 or later | `vswhere` with the C++ tools component |
| WebView2 Runtime | any | registry key of the Evergreen runtime (present on every Windows 11) |
| cargo-deny | 0.22.3 | `cargo deny --version`; needed only by `npm run licenses`, checked only by that command |

Setup steps: install the tools above, then run `setup.cmd`. When rustup is
present it first runs `rustup toolchain install`, which installs the pinned
compiler with rustfmt and clippy and shows its progress; then it runs the
tool check, `npm ci`, `cargo fetch --locked` and a first build of the
interface. Started by a double-click, it waits for a key at the end so the
result can be read. (Changed 2026-12-13 after the T9 review: the tool check's
`rustc -vV` would otherwise download the compiler silently, under a 60 s
limit.)

**PowerShell (D-027).** On a default Windows 11, typing `npm run dev` in
PowerShell fails: `npm` resolves to `npm.ps1`, which the default script policy
blocks. This was confirmed on the studio machine. `AGENTS.md` documents two
options: use the Command Prompt, or run once
`Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`. The tool check detects
the blocked policy and prints both options. It changes nothing by itself.

## Commands (R5, R7, R14)

| Command | What it runs, in order |
|---|---|
| `npm run dev` | tool check; Vite on port 5173; `tauri dev` |
| `npm run check` | interface build (the Rust crate does not compile without it); `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `svelte-check`; `prettier --check` on code and configuration only (`.prettierignore` excludes `specs/`, `docs/` and Markdown, so approved documents are never reformatted) |
| `npm test` | interface build; `cargo test --workspace --locked`; Vitest (unit, interface, script and config tests); the spec check. On Windows it first runs `npm run build`, and the real-app tests then run against that executable. |
| `npm run test:offline` | exactly `npm test`, with Cargo told to stay offline. A test keeps the two from drifting apart. |
| `npm run build` | interface build; the bundle licence check (R17); deleting the source maps from `dist/` (D-034); `tauri build --no-bundle --ci`. The executable lands in the workspace `target/release` |
| `npm run specs` | the spec check alone |
| `npm run licenses` | regenerate the inventory; npm licence gate; `cargo deny check licenses` |
| `npm run doctor` | the tool check alone |

## Modules

| Part | Where | Requirements |
|---|---|---|
| Cargo workspace, single version, licence metadata | `Cargo.toml`, `src-tauri/Cargo.toml`, `rust-toolchain.toml` (channel 1.100.1, components rustfmt and clippy) | R3, R15 |
| Tauri shell: window, `app_version` and `app_ready` commands, exit on close, build script, placeholder icon | `src-tauri/src/`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/icons/icon.ico` (Windows), `src-tauri/icons/icon.png` (macOS and Linux; added 2026-12-13 after the first CI run) | R1, R2, R3 |
| Interface: one page showing codename and version | `index.html`, `src/App.svelte`, `src/main.ts`, `vite.config.ts` | R1 |
| Setup and tool check | `setup.cmd`, `scripts/doctor.mjs`, `scripts/tool-versions.json` | R4, R6 |
| Commands | `package.json` scripts | R4, R5, R7, R14 |
| Spec-and-test check | `scripts/check-specs.mjs`, fixtures in `scripts/fixtures/specs/` | R11 to R14 |
| Licence gate and inventory | `deny.toml`, `licenses/allowed.json`, `scripts/check-licenses.mjs`, `scripts/inventory.mjs`, `third_party/binaries.toml`, `third_party/inventory.json` | R16, R17 |
| Commit-message check | `scripts/check-commits.mjs`, `scripts/ai-attribution.json` | R18 |
| Real-app tests (Windows) | `tests/app/*.test.ts` | R1, R2, R3, R4, N3 |
| CI | `.github/workflows/ci.yml` | R7 to R10, R14, N1, N4 |
| Line endings and formatting scope | `.gitattributes` (`* text=auto eol=lf`; CRLF fixtures marked `-text`), `.prettierignore` | R5, R15, R16 |
| Root documents | `LICENSE`, `CONTRIBUTING.md`, `README.md`, `AGENTS.md` commands section | R4, R5, R15, R19 |

## Data model

No database. Files added:

- `scripts/tool-versions.json`: tool minimums (table above).
- `licenses/allowed.json`: the licence lists below, per-package exceptions
  with a reason each, and per-package clarifications where a lock file states
  no licence. Read by the npm gate. `deny.toml` carries the same shipped list;
  a test fails if they differ.
- `third_party/binaries.toml`: hand-written record of bundled binaries, with
  name, version, licence, upstream and source address, file hashes and build
  flags. Empty in this spec; spec 005 adds FFmpeg.
- `third_party/inventory.json`: generated list with one entry per Rust crate
  (from `cargo metadata`, all platforms), npm package (from
  `package-lock.json`) and bundled binary. Each entry has name, version,
  licence and source; npm entries also say "shipped" or "build-only".
  Committed, so a dependency change shows in review; CI fails if it is out of
  date.
- `scripts/ai-attribution.json`: the names, addresses and patterns used by the
  commit check (rule below).

## Spec-and-test check rules (R11 to R14)

- Reads every `specs/NNN-*/spec.md`. A spec's status is the first word or
  words of its Status row, which must be Draft, Approved, In progress,
  Implemented or Superseded; any text in brackets after it is ignored. A
  missing or unknown status fails and names the file (R13).
- A requirement is a list line that starts with a bold ID (`**S001-R3**`). A
  requirement is removed when `(removed YYYY-MM-DD)` appears anywhere in its
  text, which may wrap over several lines. A duplicate ID fails.
- Added on 2026-12-13 (D-031). Markdown is read as CommonMark reads it:
  - Lines in fenced or indented code blocks are examples; they define no
    status or requirement and carry no removed marker.
  - Bulleted and numbered list items both count.
  - A nested requirement is its own item.

  The reader fails, naming the file and line, when:
  - a code block is never closed;
  - a spec has a second Status row;
  - the spec file is not named exactly `spec.md` (for example `Spec.md`);
  - the Status is anything other than one of the five statuses, optionally
    followed by one note in brackets (`**Approved**` and
    `Approved (note) more` both fail).
- Tests are found in Rust files under `src-tauri/` and `crates/`, and in
  `*.test.ts` and `*.test.mjs` files. Fixtures and `node_modules` are not
  scanned. A test names a requirement when its name starts with the
  lower-case ID followed by `_` or a space (`s001_r1_...`), so `s001_r1` never
  matches `S001-R11`.
  - Rust: a function with `#[test]` or `#[...::test]` above it.
  - TypeScript and JavaScript: `test(` or `it(` whose title starts with the ID.
- Counted: a test that is always declared, including one that skips itself at
  run time on other systems.
- Not counted: `.skip`, `.todo`, `.skipIf`, `.runIf`, `#[ignore]`, commented-out
  code, and IDs that appear only in comments.
- Added on 2026-12-13 (D-032). These are also not counted:
  - Tests expected to fail: `.fails`, and `{ fails: true }`.
  - The same skips written as an options object (`{ skip: true }`,
    `{ todo: true }`), and tests inside a describe skipped either way.
  - A test declared conditionally (inside `if`, `for`, `&&`, a ternary, or
    any block that is not a describe callback).
  - A Rust test with `cfg_attr(..., ignore)`.
  - A Rust test that is not at module level (inside a function, an `impl` or
    a macro), which the Rust test runner never runs.
  - A Rust test whose module, or module file, is under a `cfg` other than
    `cfg(test)`.

  Other rules added the same day:
  - A title built from pieces names no requirement.
  - Folders named `fixtures`, `node_modules`, `target` or `dist` are not
    scanned at any depth, and Vitest leaves out the same folders.
  - Only `#[test]` and `#[path::test]` are recognised in Rust; `#[rstest]`
    and `#[test_case]` are not.
- Fails (R11): an Implemented spec has a functional (R) requirement, not
  removed, with no counted test. The message names the requirement.
- Fails (R12): a test names an ID that no spec defines, or one marked removed.
  The message names the test and its file. N IDs are valid names.
- Draft, Approved, In progress and Superseded specs need no tests. Superseded
  IDs stay valid unless removed (proposed in amendment A2).
- Output: one line per problem, in a format GitHub shows as an annotation, and
  exit code 1 if there are any problems.
- The checker exports `scan(root, options)`. One option treats a named spec as
  Implemented, which the last task uses to prove S001 covers itself.

## Commit check rules (R18)

- **Commits checked:** on a pull request, every commit from the base branch to
  the head, read from the merge commit (`HEAD^1..HEAD^2`), with the full
  history fetched. Merge commits are checked like any other. A git error or an
  empty range fails the job.
- **On a push to `main`:** the job does not run. Direct pushes are blocked by
  the ruleset, so every change on `main` arrived through a checked pull
  request.
- **AI co-author:** a `Co-authored-by:` trailer fails when its address is at a
  listed domain (for example `anthropic.com` or `openai.com`) or is a listed
  bot address, or when its name is exactly a listed product name, optionally
  followed by a model word or version (`Claude`, `Claude Opus 5.5`,
  `GitHub Copilot`, and so on). Whole names only: "Claude Martin" with a
  personal address passes.
- **Session trailer:** any trailer whose key ends in `-Session` fails, for
  example `Claude-Session:`.
- **Generated line:** a line fails when it starts, after any symbols such as an
  emoji, with "Generated with" or "Generated by" and contains a listed product
  name. "inventory generated with cargo metadata" in the middle of a sentence
  passes.
- All matching ignores case. The job prints each offending commit's short hash
  and subject, and which rule it broke.
- **Known gap, for the owners:** when a pull request is squashed, GitHub
  composes the final message at merge time, outside the check. Its default
  text is built from the commits that already passed; whoever merges must not
  add an attribution line.

## Licence lists for the owners to approve (R17)

R17 asks for the exact list here, approved by the owners. There are two lists,
because GPL compatibility only matters for code that is combined into the app
and distributed. Amendment A1 states this in the spec.

**Shipped (inside the app), allowed automatically:** MIT, MIT-0, Apache-2.0,
Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, 0BSD,
BSL-1.0, CC0-1.0, Unlicense, Unicode-3.0, Unicode-DFS-2016.

**Shipped, allowed only per package, with a reason logged in
`docs/DECISIONS.md` (D-028):**
- MPL-2.0. Expected now: `cssparser`, `cssparser-macros`, `selectors`,
  `dtoa-short` and `option-ext`, all pulled in by Tauri.
- Any GPL or LGPL licence compatible with GPL-3.0-or-later.

GPL and LGPL are handled per package because a third-party GPL component,
especially GPL-3.0-only, removes the option D-022 keeps open: publishing the
app under another licence one day. No current dependency needs them.

**Build-only (tools that build or test the app and are not shipped):** the
shipped list plus MPL-2.0, BlueOak-1.0.0, CC-BY-4.0 and PSF-2.0. These are
found today in Vite, jsdom and their dependencies.

**AGPL:** not allowed without a per-package decision by the owners, as D-007
says.

**Never:** GPL-2.0-only, EPL, CDDL, SSPL, any proprietary licence, a package
with no licence, and licence text that is not a valid identifier unless it is
clarified per package.

**How a licence expression is read:** "A OR B" passes if one side is allowed.
"A AND B" needs every part allowed. "WITH" is matched as one unit. Brackets are
followed. Deprecated identifiers such as `GPL-3.0` fail until mapped
explicitly. An exception or clarification that no package uses fails, so the
lists hold only what is needed.

**What counts as shipped:**
- Rust: every crate, including test-only ones (`include-dev = true`), is
  checked against the shipped list for all three systems.
- npm: a package is shipped unless the lock file marks it dev-only. A test
  after the interface build checks that every package actually inside the
  bundle is a production dependency, so a misplaced package cannot slip
  through the looser list.

**Per-package entries (approved 2026-12-13, D-033):**
- The per-package list holds MPL-2.0 and these GPL-family identifiers:
  LGPL-2.0, LGPL-2.1 and LGPL-3.0 (each `-only` or `-or-later`),
  GPL-1.0-or-later, GPL-2.0-or-later, GPL-3.0-only, GPL-3.0-or-later, and
  AGPL-3.0 (`-only` or `-or-later`). Each may carry a WITH exception.
- An exception names the package and its licence, and its reason cites a
  D-NNN entry under "Decided" in `docs/DECISIONS.md`. An AGPL exception also
  needs its own decided entry, other than D-007 and D-028, that names the
  package in backticks.
- A clarification is tied to one package version and the exact licence text
  it replaces. It may do three things, and only these:
  - read text that names no listed licence;
  - respell a listed identifier as the same licence (letter case, deprecated
    forms);
  - read text that names a licence family, written short or in full (for
    example "GPLv3" or "Mozilla Public License 2.0"), as a licence of that
    family and that version.
  It never turns a licence the lists name into another one. The result is
  then checked against the lists like any other licence.
- When several exceptions could each allow a package, the least restrictive
  one is used. Any exception left unused fails.

**Provisional:** the lists were not run against a real dependency tree,
because Rust is not installed yet. The first licence task runs them. Every
difference it finds goes back to the owners for approval before the task is
ticked. This is not legal advice.

## Decisions

| Decision | Why | Alternative rejected |
|---|---|---|
| Plain Svelte 5 + Vite | A single window needs no router or server conventions. | SvelteKit in static mode: an adapter, an SSR switch and route rules for nothing. |
| One Rust crate now; workspace at the root | Workspace ready for spec 003 without empty crates. | An empty `crates/core`: code with no behaviour (article XIII). |
| Version only in `[workspace.package]` of the root `Cargo.toml`; no version in `tauri.conf.json`; `package.json` fixed at `0.0.0` and `private` | Tauri falls back to the crate version when its config has none (checked in its 2.x source). One place to edit. | Version in `package.json`: puts the JavaScript side in charge of a Rust-core product. |
| `app_version` returns `env!("CARGO_PKG_VERSION")` through a core function, not `package_info()` | The test runtime fixes `package_info` at 0.1.0, which would hide a wrong version. | `app.package_info().version`: a false pass in tests. |
| Title set from the text the page rendered, via `app_ready` | Outside proof of R1 and an N3 timing point, with no environment variable, no file and no browser driver. | A timing file named by an environment variable: the shipped app would write wherever a variable points (against article II). A browser driver (tauri-driver, WebdriverIO, msedgedriver matched to WebView2): more installs for three checks. Kept for later specs that need clicks. |
| Codename "Mediapp", identifier `com.ekiarstudio.mediapp.dev` | Tauri requires an identifier. `.dev` marks it as temporary until D-006 and spec 023. | A final identifier: the name is not decided. |
| Placeholder icon: a plain square with the letter M, generated by a script in the repository, under 1 KB, as an ICO for Windows and a PNG for macOS and Linux | Tauri cannot build without an icon for the system it builds on. The mascot (D-015) and brand are still open. | The La Bicha mascot: not decided for this app. |
| npm, with `package-lock.json` committed | Comes with Node; nothing else to install. | pnpm: one more tool and extra configuration. |
| npm scripts plus small Node scripts | Same commands on Windows and CI with no extra tool. | `just`: one more install. A Rust `xtask` crate: cannot report that Rust is missing. |
| `setup.cmd` | Runs on a fresh Windows 11 under the default policy and can say that Node is missing. | A `.ps1` setup file: blocked by the default policy. A note "install Node first": R6 asks the project to stop and name the tool. |
| Node 24.15+ or 26+ (D-026) | jsdom 31 needs 22.22.2, 24.15 or 26 and later; Vitest refuses 25. Node 24 is an LTS line and the one the Tauri CI guide uses. CI runs on the minimum to keep it honest. The studio machine (22.15.1) must update. | Staying on Node 22 with an older DOM library: saves one update now and costs one later. |
| Rust pinned to 1.100.1 with rustfmt and clippy; `rust-version = "1.92"` (Tauri's minimum) | Same results on every machine. CI uses the runner's preinstalled rustup, which reads the same file. | Floating stable: a new compiler can fail `npm run check` with no change in the repository. |
| TypeScript 6.0.x | The Svelte type checker does not yet accept TypeScript 7. | TypeScript 7: dependency conflict. |
| Interface tests: Vitest + Testing Library + jsdom + Tauri's `mockIPC` | Tauri's documented way to test an interface without the app. | happy-dom: fewer Tauri examples. |
| Platform-only tests skip themselves at run time | Counted by the spec check, and visible as skipped in the output. | `skipIf`: invisible to the check, or a loophole if counted. |
| Spec-and-test check in Node with regular expressions | Reads text files only, needs no build, and runs in seconds. | OpenFastTrace: needs Java and its own tag syntax. Other tools are unmaintained or tied to Python. |
| Licence gate: cargo-deny for Rust in CI; own Node script over `package-lock.json` for npm. Inventory from `cargo metadata` and the lock file. | cargo-deny is the maintained standard. Building the inventory from metadata means contributors need no extra tool for `npm test`. | `license-checker-rseidelsohn`: declares itself deprecated. Reading `node_modules`: gives different results on each system. |
| Licence job runs once, on Linux, checking all three systems' dependencies | Same answer on any runner; one run instead of three. | Windows only: leaves the macOS and Linux crates that CI builds unchecked (article X). |
| Commit check in Node | Testable with Vitest, prints each commit. | A grep in bash: hard to test, reports the whole range at once. |
| No local git hook, no dependency bot | CI enforces the commit rule; no requirement asks for automatic update requests. | Both: more to maintain for nothing the spec asks. |
| Actions pinned by major version | Public repository with no secrets. | Pinning by commit hash: safer but noisier; can be done later. |

## CI

One workflow, `ci.yml`, triggered by `pull_request` (no path or branch filter,
so changes to documents also run everything), `push` to `main` and manual
runs. `permissions: contents: read` at the top, no job widens it, checkouts do
not keep credentials, there is no `pull_request_target` and no secret is
referenced.

| Job | Runs on | What it does |
|---|---|---|
| `build-test` | Windows, macOS and Linux (matrix, does not stop the others on failure) | setup steps; `npm run check`; `npm test` (on Windows this includes the release build, the real-app tests and the dev-mode test) |
| `offline` | Linux | setup, then `npm run test:offline` inside a network namespace with no interfaces, so any network use fails (R7) |
| `licenses` | Linux | `npm run licenses`, cargo-deny installed at version 0.22.3 |
| `workflow-lint` | Linux | actionlint |
| `commits` | Linux, pull requests only | the commit check |
| `startup-time` | Windows | five starts of the release build. Reports the first start and the median of the others in the job summary. Fails only if the app never becomes ready within 60 s, never because of the number. |
| `ci-ok` | Linux, `if: always()` | needs every job above; passes only if each one succeeded, with one exception: `commits` may be skipped on a push |

## New dependencies

Licences as published on 2026-12-13; the licence gate confirms them on the
first run.

| Name | Purpose | Ships? | Licence |
|---|---|---|---|
| `tauri` 2.13.x, `tauri-build` 2.8.x | App shell | Yes | Apache-2.0 OR MIT |
| `serde`, `serde_json` | Command data | Yes | MIT OR Apache-2.0 |
| `@tauri-apps/api` 2.13.x | Interface calls to the shell | Yes | Apache-2.0 OR MIT |
| `svelte` 5.61.x | Interface | Yes | MIT |
| `@tauri-apps/cli` 2.13.x | Dev and build commands | No | Apache-2.0 OR MIT |
| `vite` 8.4.x, `@sveltejs/vite-plugin-svelte` 7.3.x | Build the interface | No | MIT (Vite pulls in `lightningcss`, MPL-2.0) |
| `typescript` 6.0.x | Types | No | Apache-2.0 |
| `svelte-check` 4.8.x | Type check for Svelte | No | MIT |
| `prettier`, `prettier-plugin-svelte` | Formatting check | No | MIT |
| `vitest` 5.1.x, `@testing-library/svelte` 5.4.x, `@testing-library/jest-dom`, `jsdom` 31.x | Tests | No | MIT (dependencies include BlueOak-1.0.0 and CC-BY-4.0 data) |
| `yaml` | Tests that read the workflow | No | ISC |
| `smol-toml` | Tests and scripts that read TOML | No | BSD-3-Clause |
| `cargo-deny` 0.22.3 (tool) | Rust licence gate | No | MIT OR Apache-2.0 |
| `actionlint` 1.7.x (tool, CI only) | Lint the workflow | No | MIT |

## Test strategy

Every test's name starts with the requirement it covers. "Real app" tests run
on Windows against the executable that `npm test` has just built. A missing
executable on Windows fails the test. On other systems these tests skip
themselves and say so. Window timeouts are generous: 60 s to the first title,
15 s to exit, and 15 s for helper processes to disappear.

| Requirement | Tests | Kind |
|---|---|---|
| R1 | `s001_r1_version_command_returns_workspace_version` (Rust: the command's answer equals the version read from the root `Cargo.toml`); `s001_r1_page_shows_codename_and_version` (Vitest, mocked call); `s001_r1_real_window_shows_codename_and_version` (real app: exactly one visible top-level window, and its title becomes "Mediapp" plus the workspace version, which is only possible after the page rendered it) | Unit, interface, real app |
| R2 | `s001_r2_closing_window_leaves_no_process` (real app): starts the exe with its own WebView2 data folder, closes the window, waits for exit, then searches the process list by that folder's path and by the exe's path, and fails if anything remains | Real app |
| R3 | `s001_r3_single_version_source` (no version in `tauri.conf.json`, every crate inherits the workspace version, `package.json` at 0.0.0); `s001_r3_build_carries_workspace_version` (real app: the exe's Windows file version equals the workspace version) | Config, real app |
| R4 | `s001_r4_dev_command_opens_the_window` (Windows: starts `npm run dev`, waits up to 10 minutes for the title with the version, then stops the process tree); `s001_r4_dev_command_is_wired` (the script, `devUrl` and Vite port agree) | Real app, config |
| R5 | `s001_r5_one_documented_script_per_job` (the scripts exist and `AGENTS.md` lists them); `s001_r5_release_build_has_no_installer` (after the build: the exe exists and no installer folder was made) | Config, build |
| R6 | `s001_r6_missing_tool_is_named`, `s001_r6_old_tool_is_named_with_minimum`, `s001_r6_node_25_is_refused`, `s001_r6_wrong_rust_host_is_named`, `s001_r6_blocked_powershell_policy_is_explained` (tool check with faked command output); `s001_r6_setup_without_node_names_node` (Windows: runs `setup.cmd` with a search path that has no Node, and expects failure naming Node and its minimum); `s001_r6_setup_node_minimum_matches_tool_versions` | Unit, real script |
| R7 | `s001_r7_offline_run_is_the_full_test_run` (`test:offline` is `npm test` with Cargo offline; setup fetches every dependency; the workflow runs it in the isolated job). The `offline` CI job is the proof on Linux. | Config, CI |
| R8 | `s001_r8_ci_runs_checks_and_tests_on_three_systems` (pull-request trigger with no filter; the matrix job runs `npm run check` and `npm test` on the three systems); actionlint | Config |
| R9 | `s001_r9_ci_uses_no_secrets` (every workflow file: allowed triggers only, read-only permissions never widened, credentials not kept, no `secrets` in any form) | Config |
| R10 | `s001_r10_ci_ok_gates_every_job` (`ci-ok` has `if: always()`, needs every other job, and requires success with only the named exception) | Config |
| R11 to R13 | `s001_r11_*`, `s001_r12_*` and `s001_r13_*` over fixture folders: covered, missing test, `.skip`, `skipIf`, run-time skip, comment only, commented-out test, `s001_r1` versus `S001-R11`, two tests for one requirement, untested N requirement, test naming an N ID, removed requirement (named and unnamed, marker on a wrapped line), unknown ID, duplicate ID, missing status, unknown status, status with a note in brackets, "In progress", Draft spec with uncovered requirements, Superseded spec, `#[tokio::test]` and stacked attributes, CRLF line endings; plus one test that runs the command and checks its exit code and output. `s001_r11_this_spec_is_covered` runs the check on the real repository with S001 treated as Implemented. | Unit |
| R14 | `s001_r14_spec_check_runs_in_ci_and_locally` (the workflow and `package.json` both call `npm run specs`, and `ci-ok` depends on it) | Config |
| R15 | `s001_r15_licence_text_and_metadata` (`LICENSE` matches the official GPL-3.0 text by hash, with line endings normalised; every crate and `package.json` declare GPL-3.0-or-later) | Config |
| R16 | `s001_r16_inventory_lists_every_locked_package` (every crate in `cargo metadata` and every package in `package-lock.json` is listed with name, version and licence); `s001_r16_inventory_is_current` (regenerating gives the committed file); `s001_r16_lists_a_bundled_binary` (a sample `binaries.toml` entry goes through the generator) | Unit |
| R17 | `s001_r17_disallowed_licence_fails`, `s001_r17_missing_licence_fails`, `s001_r17_or_expression_passes_if_one_allowed`, `s001_r17_and_expression_needs_every_part`, `s001_r17_unreadable_licence_fails`, `s001_r17_exception_is_per_package`, `s001_r17_unused_exception_fails`, `s001_r17_build_only_list_applies_to_dev_packages`, `s001_r17_bundled_packages_are_production_dependencies`, `s001_r17_rust_and_npm_lists_agree`; plus `cargo deny check licenses` in CI | Unit, build, CI |
| R18 | `s001_r18_ai_coauthor_fails`, `s001_r18_session_trailer_fails`, `s001_r18_generated_line_fails` (including one starting with an emoji), `s001_r18_human_coauthor_passes` (a human named Claude with a personal address), `s001_r18_generated_mid_sentence_passes`, `s001_r18_names_each_commit`, `s001_r18_bad_or_empty_range_fails` (temporary git repository) | Unit |
| R19 | `s001_r19_contributing_note_states_policy` | Config |
| N3 | The `startup-time` CI job, report only. A measurement on a machine that matches N2 is recorded before each public release. | CI measure |

**Recorded evidence**, as the spec asks for R8 to R10. Each goes into the
validation table of `tasks.md` with its date and a link:
- R8: the first pull request, showing checks on the three systems.
- R9: one pull request from a fork, for example an owner's personal fork, not
  merged. It shows the checks ran with a read-only token, and how GitHub's
  approval step for first-time contributors behaved.
- R10: a pull request with a deliberately failing check, shown blocked from
  merging.

## Risks and unknowns

| Risk | Smallest experiment |
|---|---|
| Tauri may not take the version from the workspace when `tauri.conf.json` has none (read in Tauri's source, not run) | First build: the R1 and R3 real-app tests compare with the workspace version. |
| On Windows, test binaries of a crate that links Tauri can fail to start (error 0xc0000139), because the build script embeds the system-controls manifest only in the app | Run the Rust tests on Windows in the first task. Known fix: embed the same manifest for test targets from `build.rs`. |
| The Windows CI runner may not allow a visible window | First CI run. **If it fails, stop and bring the options to the owners**; the real-app tests are not moved out of CI without their decision. |
| The mock-runtime API for Rust command tests is documented only in the API reference | Compile the R1 Rust test first; adjust to the compiler. |
| The licence lists were not run on a real tree | The licence task runs them first; every difference goes to the owners before the task is ticked. |
| `cargo deny` exception key name | First run of `cargo deny check licenses`. |
| Running the offline job in a network namespace on the hosted Linux runner (needs `sudo`, then drops back to the normal user) | First CI run. If it is not possible, bring the options to the owners. |
| Ubuntu 26.04 behind `ubuntu-latest` may name the WebKit packages differently | First CI run; fall back to `ubuntu-24.04`. |
| The Windows file version may not be set from the crate version | First build; if not, set it from `build.rs` using the same workspace version. |
| Required checks on a free organisation's public repository: strongly implied by GitHub's docs, not stated in one sentence | The owner sees whether "Rulesets" is available when setting R10. |
| The GPL-3.0 text must be downloaded from gnu.org | Ask the owners before downloading it during the task. |

## Rollout

Nothing reaches users. Order:

1. The owners create the public repository `mediapp` under the studio
   organisation (D-018, D-021).
2. First push on `main`: the existing documents only.
3. The skeleton arrives through pull requests on branches. The first one makes
   CI report `ci-ok`.
4. As soon as `ci-ok` has reported once, an owner adds a ruleset on `main`:
   `ci-ok` required, pull requests required, direct pushes blocked,
   repository admins on the bypass list (the override in R10). They also check
   the setting for approving runs from first-time contributors.
5. Then the R8, R9 and R10 evidence runs are recorded.

## Spec amendments (approved 2026-12-13, D-029)

- **A1, S001-R17.** A second licence list for tools that only build or test
  the app and are not distributed. Reason: test and build tools such as jsdom
  use licences (CC-BY-4.0, BlueOak-1.0.0) that matter only if distributed.
- **A2, edge cases.** Superseded specs need no tests, and their IDs stay
  valid unless removed. Reason: the spec and the process left this open, and
  the check must behave one way.

`specs/README.md` was clarified along the same lines: a test name starts with
the ID, comments do not count, run-time skips on other systems count, and N
requirements need no test.
