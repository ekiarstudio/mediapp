# Spec 002 · Plan

| | |
|---|---|
| **Status** | Approved (2026-12-13, by the owners, with the 10-second safety net; D-039) |
| **Spec** | `specs/002-design-system/spec.md` (Approved 2026-12-13) |
| **Created** | 2026-12-13 |

HOW the approved spec is built. Every part names the requirements it covers.

Text corrected on 2026-12-14 with the owners' agreement, to match the code
after the implementation review: the failure paths of start-up, the
safety-net test, and the AGENTS.md note on `MEDIAPP_CONFIG_DIR`.

## Constitution check

| Article | How this plan meets it |
|---|---|
| III Offline, nothing leaves the machine | The fonts are bundled; the choices are a file in the user's own config folder; nothing uses the network (R21, R35). |
| IV Interface does not process media | No media in this spec. |
| VI The interface never waits | Reading and saving the choices is a few hundred bytes; the save runs in a command that does not block the window. N2 is measured (test strategy). |
| VII Three systems | Windows 11 is the supported system; the fallbacks of N3 are implemented and the tests skip themselves where a system has no such setting. |
| X Licences | Two font packages under OFL-1.1, added to the shipped list as D-038 approved; both appear in the inventory. |
| XI One design system | This spec is its first delivery: shared values, both themes, both languages, keyboard and focus. |
| XIII Smallest thing | No i18n library, no state library, no window plugin, no component gallery. Only the parts Settings uses. |

## Approach

1. The core (Rust) owns everything that must be known before the window is
   shown or that touches the operating system: the kept choices, the window's
   place and minimum size, the title bar's theme, and showing the window.
2. The interface (Svelte) owns the look and the words: it applies the shared
   values for the look in effect, picks the language, draws the sidebar and
   Settings, and tells the core when the first frame is drawn.
3. The window starts hidden. It is shown only after the interface has drawn
   its first frame in the right look and language (R17). This replaces the
   S001 behaviour where the window was visible from the start.

Start-up sequence:

1. The core reads the kept choices (R19), works out the window's place
   (R22 to R26), creates the window hidden at that place with its minimum
   size, and sets the title bar theme from the kept theme choice (R10).
2. The interface asks the core for the shell state: version, kept theme,
   colour and language (each may be absent).
3. The interface resolves the look (System follows the system's mode through
   the browser engine's colour-scheme query) and the language (the kept one,
   or the system's display language), writes the shared values for that look
   on the page root, sets the page's language, and mounts the shell.
4. After two animation frames (each raced with a 50 ms timer, in case the
   engine pauses frames in a window never shown), the interface calls
   `app_ready` with exactly "<codename> <version>" as rendered in the
   sidebar's name block. The core sets the title and shows and focuses the
   window. The interface puts focus on the current sidebar entry (R18).

Failure paths:

- If `shell_state` fails, the interface starts with the defaults (R8, R12),
  logs the failure, and still calls `app_ready` with "<codename> <version>".
- If `app_version` fails, the interface shows the codename without a
  version, logs the failure and does not call `app_ready`, since the title
  would be wrong (S001-R1). The safety net below shows the window.
- Safety net (approved by the owners with this plan): if `app_ready` has not
  arrived 10 seconds after start, the core shows the window anyway, with the
  title "Mediapp" from the config. This happens only when the interface has
  failed, so R17 holds for every start that works; a hidden, unusable app
  would be worse.

## Modules

| Part | Where | Requirements |
|---|---|---|
| Shared values: colours per look, type, spacing, corners, motion; the list of colour pairs used together | `src/design/tokens.ts` | R7, R34, N1, N4 |
| Applying a look to the page; reduced motion and contrast themes in CSS | `src/design/look.ts`, `src/design/base.css` | R6, R9, R32, R33, R28 |
| Fonts | `src/design/fonts.ts` (imports Manrope's variable `wght.css`, whose unicode ranges load only the files a text needs, and IBM Plex Mono's `latin-400.css`, used for the version under the codename) | R35 |
| Words in two languages, language detection | `src/i18n/en.ts`, `src/i18n/es.ts`, `src/i18n/index.ts` | R11 to R14, R29 |
| Shell state in the interface (choices in effect, saving) | `src/shell/state.svelte.ts` | R5 to R9, R12, R13, R20 |
| Sidebar | `src/shell/Sidebar.svelte`, `src/shell/entries.ts` (the full S000 list with group, order and whether the feature exists) | R1 to R4, R31 |
| Settings screen | `src/screens/Settings.svelte` | R15, R5, R7, R14 |
| Frame | `src/App.svelte` | R16, R17, R18, R27 |
| Kept choices: read with per-choice fallback, save by writing a new file and renaming it | `src-tauri/src/settings.rs` | R8, R19, R20, R21 |
| Window place: pure function from kept place and screens to the place to open, plus tracking while open | `src-tauri/src/window_place.rs` | R22 to R26, N3 |
| Commands and start-up | `src-tauri/src/lib.rs` | R10, R17 |
| Window starts hidden | `src-tauri/tauri.conf.json` (`"visible": false`, label `main`) | R17 |
| Licence lists | `licenses/allowed.json`, `deny.toml` (OFL-1.1 in the shipped list) | D-038 |
| Real-app tests (Windows) | `tests/app/shell.test.ts`, helpers in `tests/app/windows.ts` | R17, R23, R24, R19, R4 |

## Data model

One file, `settings.json`, in the app's local data folder for the current
user (Tauri's `app_local_data_dir`; on Windows `%LOCALAPPDATA%\<identifier>\`),
not the roaming folder, which a domain network may copy to a server (R21).
The environment variable `MEDIAPP_CONFIG_DIR`, when set, replaces that
folder. Every real-app test sets it to a temporary folder by default (the
shared start helper does it), so no test reads or overwrites the owner's own
choices.

The core reads the file once at start into one `Mutex<Settings>` held in
Tauri's managed state. `save_choices` (an async command, so it never runs on
the window's thread) and the close handler each update only their own fields
and write the whole object while holding the lock, so neither overwrites the
other's newer values.

```json
{
  "version": 1,
  "theme": "system",
  "colour": "violet",
  "language": "es",
  "window": { "x": 120, "y": 80, "width": 1100, "height": 720, "maximized": false }
}
```

- Every field is optional. `language` is absent until the user chooses one
  (R12, R13).
- Reading (R19): each field is read on its own. A missing field, a field of
  the wrong type or an unknown value (`theme` other than system, light, dark;
  `colour` other than violet, orange; `language` other than es, en; a window
  with a non-positive size) gives "nothing kept" for that field only. A file
  that is missing or is not JSON gives nothing kept for every field. An
  unknown `version` is read the same way, field by field.
- Saving (R20): the core writes the whole object to `settings.json.tmp` and
  renames it over `settings.json`, so a crash never leaves half a file. A
  failure returns an error to the caller, which logs it and keeps the choice
  for the session.
- The window's position is kept in physical pixels of the whole desktop,
  the units in which Tauri reports screens and their usable areas. `width`
  and `height` are kept in scaled (logical) pixels and converted with the
  scale factor of the screen the window opens on. They are the normal (not
  maximised) size (R23).

## Window place (R22 to R26)

`window_place::open_place(kept: Option<Kept>, screens: &[Screen]) -> Place`
is a pure function, unit tested with made-up screen lists:

- Nothing kept, or no screen reported: 960 by 640, centred on the main
  screen's usable area (R22).
- Reachable test (R24): the title bar is the strip 32 scaled pixels high at
  the top of the kept rectangle. It is reachable when at least 100 by 32 of
  it lies inside one screen's usable area. If not, the window is centred on
  the main screen.
- Too large (R25): width and height are reduced to the usable area of the
  screen the window opens on, then the position is moved so the window lies
  inside it.
- Minimum size (R26): 800 by 560 scaled pixels, reduced to the usable area
  of the screen when that is smaller. It is set at start and again when the
  window moves to another screen.
- Maximised: the window opens at its normal place, then is maximised, so
  restoring returns to the normal size (R23).

The normal place is read when the window closes, not tracked from events:
Windows sends the move event of a maximise before the window reports itself
maximised, so event tracking would keep the maximised corner as the normal
position. On Windows the core reads the window's normal rectangle from the
system (the restored position Windows keeps for every window, which also
covers a window closed while minimised); elsewhere it keeps the last place
seen while neither maximised nor minimised. It saves that with the
maximised flag on the close request (R23). The unit tests include screens
with different scale factors. On systems that do not let an app place its window (some Linux
desktops), the position is simply ignored by the system (N3).

## Look

- `tokens.ts` holds:
  - `colours[look]` for the four looks `violet-light`, `violet-dark`,
    `orange-light`, `orange-dark`, with the same names in each: background,
    sidebar, surface, surface-raised, border, text, text-muted, accent,
    accent-text (text on accent), focus, current-entry.
  - Shared scales: font families, text sizes in rem, weights, spacing in rem,
    corner radii, border width, motion durations.
  - `pairs`: every pair used together, as (foreground, background, kind),
    kind being text, large text or non-text.
- The starting values are the mockup's part 2 colours. Where a pair fails
  N1, the value is changed (darker orange accent on light surfaces, stronger
  borders); the contrast test decides, and the four looks are shown to the
  owners in the review of the batch.
- `look.ts` writes each value as a CSS custom property on the page root
  (`--colour-text`, `--space-2`, ...) and sets `color-scheme`. Changing the
  look rewrites the properties in one step, so there is no mixed frame (N2).
- `base.css`:
  - Sizes are in rem, so text size and scaling apply (R30); the sidebar's
    width is in rem too (R31).
  - `@media (prefers-reduced-motion: reduce)` sets every motion duration to
    0 (R32).
  - `@media (forced-colors: active)` lets the system colours apply and keeps
    real borders on controls and `outline` for the focus mark, which contrast
    themes keep visible (R33).
  - The focus mark is a 2 px outline with an offset, in `--colour-focus`, on
    `:focus-visible` (R28).
- Components use only `var(--…)` values; a test enforces it (R34).

## Language

- `en.ts` is the source of keys; `es.ts` is typed `typeof en`, so a missing
  key fails type checking, and a test also compares the two key sets and
  rejects empty strings (R11).
- Detection (R12): `navigator.languages[0]`, which the browser engine takes
  from the system's display language. A value starting with `es` gives
  Spanish; anything else, or nothing, gives English.
- The page's `lang` attribute is `es-ES` or `en-US`, set before mounting and
  on every change, so screen readers switch voice (R29).
- The language names "Español" and "English" are not translated and carry
  their own `lang` attribute (R14).

## Commands (core)

| Command | Does | Requirements |
|---|---|---|
| `shell_state` | Returns the kept theme, colour and language, each possibly absent | R8, R12, R19 |
| `save_choices` | Saves theme, colour and language (any subset); errors are returned | R9, R13, R20 |
| `set_title_bar_theme` | Takes the choice (system, light or dark), never the resolved mode: system maps to the system's theme. Returns the mode now in effect, so the interface applies the look in one step | R6, R10 |
| `app_ready` | Sets the title, shows and focuses the window | R17, S001-R1 |
| `app_version` | Unchanged from S001; the interface still gets the version from it | S001-R1 |

`shell_state` returns only the kept choices, so the version has one source.

On Windows the title bar theme and the page's colour-scheme query are tied:
Tauri passes the window's theme to the browser engine. Forcing Light or Dark
therefore also forces the query, which is what R6 wants for those choices.
When the user goes back to System, the interface does not read the query
straight away (it may still hold the forced value); it uses the mode that
`set_title_bar_theme` returns, then follows the query's changes.

All are the app's own commands, so no capability file is needed.

## Decisions

| Decision | Chosen | Rejected, and why |
|---|---|---|
| Where choices are kept | Own JSON file written by the core | The store plugin: another dependency and its own permission set, and no per-field fallback. The page's local storage: lives in the browser profile, which the core cannot read before the window exists. |
| Window place | Own pure function and event tracking | The window-state plugin: does not implement the reachable title bar rule or shrinking to fit as the spec states, and is harder to test with made-up screens. |
| No flash at start | Window hidden until the first frame is drawn | A splash screen: a frame in no theme, which R17 forbids. |
| System language | `navigator.languages` in the interface | A locale crate in the core: one more dependency for the same answer. Checked on the studio machine (risks). |
| Translations | Two typed modules | An i18n library: plural rules and formats no screen of this spec needs. |
| Shared values | A TypeScript module applied as CSS properties | A CSS-only file: the contrast test would have to parse CSS. A token build tool: another tool for four looks. |
| Fonts | `@fontsource-variable/manrope` 5.3.2 and `@fontsource/ibm-plex-mono` 5.3.2 (OFL-1.1), only the weights used | Copying font files by hand: no version or licence in the inventory. |
| Settings controls | Native radio buttons in groups with a legend | Custom controls: would need their own keyboard and screen reader handling. |

## New dependencies

| Package | Kind | Licence | Why |
|---|---|---|---|
| `@fontsource-variable/manrope` 5.3.2 | npm, shipped | OFL-1.1 | Interface font (D-038) |
| `@fontsource/ibm-plex-mono` 5.3.2 | npm, shipped | OFL-1.1 | Numbers (D-038): the version under the codename; latin, weight 400 only |
| `serde` (derive), `serde_json` | Rust, shipped | MIT OR Apache-2.0 | Reading and writing `settings.json`; both already in the tree through Tauri |
| `@testing-library/user-event` | npm, build-only | MIT | Pressing Tab and arrow keys in interface tests; jsdom does not move focus by itself |

## Test strategy

Every test's name starts with the requirement it covers. Interface tests run
in Vitest with jsdom and a mocked core; core tests are Rust unit tests;
"real app" tests run on Windows against the release executable, with
`MEDIAPP_CONFIG_DIR` set to a temporary folder.

| Requirement | Tests | Kind |
|---|---|---|
| R1, R2 | `s002_r1_entries_follow_s000_order` (with every feature marked available, the sidebar shows S000's groups and order); `s002_r2_only_available_entries_show` (this build: one entry, Settings; no empty group heading) | Interface |
| R3 | `s002_r3_choosing_an_entry_marks_it_and_keeps_focus` | Interface |
| R4 | `s002_r4_sidebar_shows_codename_version_and_mark`; `s001_r1_*` keep passing | Interface |
| R5 to R9 | `s002_r5_three_theme_choices`, `s002_r6_system_follows_colour_scheme` (mocked media query changes while open; Dark then System gives the mode the core returns), `s002_r7_two_colours_in_both_themes`, `s002_r8_defaults_are_system_and_violet`, `s002_r9_change_applies_keeps_focus_and_saves` | Interface |
| R10 | `s002_r10_title_bar_follows_theme_choice` (the command receives the choice, system, light or dark, never the resolved mode) | Interface |
| R11 to R14 | `s002_r11_both_languages_have_the_same_texts`, `s002_r11_no_untranslated_text_on_screen` (every visible text of the shell comes from the dictionary, except the listed exceptions), `s002_r12_language_from_system` (es-MX, es-ES, es, ca, fr, none), `s002_r13_choice_applies_keeps_focus_and_saves`, `s002_r14_language_names_in_their_own_language` | Interface |
| R15, R16 | `s002_r15_settings_has_appearance_and_language`; `s002_r16_opens_on_settings` | Interface |
| R17 | `s002_r17_ready_only_after_first_frame` (interface: `app_ready` comes after the look and language are applied); `s002_r17_window_hidden_until_drawn` (real app: no visible window of the process before its title carries the version) | Interface, real app |
| R18 | `s002_r18_focus_starts_on_current_entry` | Interface |
| R19 to R21 | `s002_r19_each_choice_falls_back_alone` (Rust, table of damaged files); `s002_r19_damaged_file_still_starts` (real app); `s002_r20_failed_save_keeps_choice_for_session` (interface); `s002_r20_save_replaces_file_whole` (Rust); `s002_r20_choice_and_window_saves_keep_each_other` (Rust: saving choices keeps the window place, and the reverse); `s002_r21_choices_kept_in_local_user_folder` (Rust: the path is under the local data folder, not the roaming one, or the override) | Rust, interface, real app |
| R22 to R26 | `s002_r22_first_place_is_centred_960_by_640`, `s002_r23_maximised_opens_at_normal_place_then_maximises`, `s002_r23_mixed_scale_screens_convert_size`, `s002_r24_unreachable_title_bar_centres`, `s002_r25_too_large_shrinks_to_screen`, `s002_r26_minimum_size_fits_small_screen` (Rust, made-up screens); `s002_r23_window_restores_size_and_position` (real app: move, close, restart and check; maximise, close, restart, restore and check the normal place; minimise, close, restart and check. The PowerShell helper makes itself aware of per-screen scaling before reading rectangles) | Rust, real app |
| R27 | `s002_r27_tab_order_follows_layout` (with the user-event library: Tab from the start reaches the sidebar entry, then each group of Settings; arrow keys move inside a group). This proves the order in the page; the order on the real screen is checked in the manual pass | Interface |
| R28 | `s002_r28_focus_mark_uses_shared_focus_colour` (CSS rule present and the focus colour passes N1 against every surface it can sit on) | Interface |
| R29 | `s002_r29_controls_have_names_and_states` (every control found by role and name in both languages); `s002_r29_page_language_follows_choice` | Interface |
| R30, R31 | `s002_r30_sizes_are_relative` (no fixed text sizes; the sidebar width is in rem); `s002_r30_spanish_at_200_percent_fits` (real app, Windows: the test starts the executable with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=0`, so the shipped app needs no hook, and drives it over the browser's debugging protocol with Node's built-in WebSocket: window at minimum size, zoom 200%, in both languages, it checks that no text element is clipped and that no two controls' rectangles overlap); `s002_r31_sidebar_has_no_resize_or_collapse` | Interface, real app |
| R32, R33 | `s002_r32_reduced_motion_removes_animation` (CSS rule sets durations to 0); `s002_r33_contrast_themes_keep_borders_and_focus` (CSS rule present; controls use real borders and the focus mark uses outline) | Interface |
| R34 | `s002_r34_screens_use_only_shared_values` (outside `src/design/`, no `.svelte` or `.css` file has a colour literal or named colour, a font name, a length other than 0, a time value, an easing function or a font-size keyword; Svelte transitions are not used in this spec) | Interface |
| Safety net | `s002_r17_window_shown_when_ready_never_comes` (real app: a debug build with the interface embedded, as in a release, so the page loads; `MEDIAPP_TEST_NO_READY=1`, read only in debug builds, makes the core ignore `app_ready`; the window appears with the title "Mediapp" after about 10 seconds. Built in its own target folder so the development build is not rebuilt) | Real app |
| R35 | `s002_r35_fonts_are_bundled` (after the build: the font files are in `dist`, and no address outside the app appears in the CSS) | Build |
| N1 | `s002_n1_declared_pairs_meet_aa` (every pair in every look: 4.5 to 1 for text, 3 to 1 for large text and non-text) | Interface |
| N2 | Report only: the startup-time job keeps measuring S001-N3; an interface test times a look and language change in jsdom as a rough check. Measured on a reference machine before a public release. | Measure |

**Manual pass**, recorded in the validation table: with Windows Narrator,
keyboard only, both languages, the four looks and a contrast theme on, at
text size 200% and at the minimum window size. The pass covers the WCAG 2.2
AA criteria the tests cannot check (for example reading order and focus
visibility on the real screen).

## Risks and unknowns

| Risk | Smallest experiment |
|---|---|
| WebView2 may not follow the Windows "Text size" setting (it follows display scaling) | T1 (a) was skipped by the owners on 2026-12-13, so this stays unverified. All sizes are in rem, which follows display scaling and page zoom; whether Windows text size reaches the page is checked in the manual pass. If it does not, the fix (the core reads the text scale factor and the interface sets the root font size) goes to the owners as a plan change. |
| `navigator.languages` in WebView2 may not be the Windows display language; animation frames may not run in a window never shown | T1 (b) passed 2026-12-13: with Windows in es-ES, the page reported ["es", "es-ES", "en", "en-GB", "en-US"]. T1 (c) is checked in T6, once the window starts hidden; the 50 ms timer covers it either way. |
| A white frame may still appear between showing the window and its first paint | Real-app check by eye and the R17 test. Fallback: the core sets the window's background colour to the look's background before showing it. |
| The test-only `MEDIAPP_CONFIG_DIR` variable is also honoured in the shipped app | Accepted: it only moves where the user's own choices are kept. Stated in AGENTS.md's test notes. |
| The build may copy every language subset of the fonts | Accepted: Manrope is about 96 KB for all subsets, and unicode ranges mean only the files a text needs are loaded. The R35 test lists what is in `dist`. |
| Orange on light surfaces fails N1 as a control colour | Expected; the token task darkens it until the test passes and shows the result to the owners. |

## Rollout

The batch lands as one pull request from `s002/spec` after the spec and
plan commits, with screenshots of the four looks in both languages in the
description. Nothing reaches users before the owners accept the validation
table.
