# Spec 002 · Design system and app shell

| | |
|---|---|
| **Status** | Approved (2026-12-13, by the owners) |
| **Owner** | Ekiar Studio |
| **Created** | 2026-12-13 |
| **Depends on** | S000, S001, `CONSTITUTION.md` (articles III, VI, VII, XI, XIII), D-001, D-023, D-037, D-038 |
| **Mockup** | `docs/plan/combined.html`, part 2 "Your mix, developed" (reference only) |

WHAT and WHY only. How it is built goes in `plan.md`.

## Context and goal

The window from spec 001 shows only the codename and the version. Every
later screen needs the same frame: the sidebar, the look in light and dark,
both languages, and keyboard and screen reader access (article XI). Until
that frame exists, no build may be released (D-023).

This spec delivers the frame and the shared look, and one real screen,
Settings, where the user chooses the theme, the colour and the language.
When it is done, each later spec adds its screen to the sidebar and builds it
from the same look.

## Users

- **Anyone using the app**, in Spanish or English, with a mouse, with the
  keyboard alone, or with a screen reader.
- **The owners and contributors**, who build every later screen from the
  shared look instead of choosing colours and sizes again.

## User stories

- **H1** As a user, I want the app to match my system's light or dark mode,
  or a mode I choose, so that it is comfortable to look at.
- **H2** As a user, I want to pick violet or orange as the app's colour, so
  that the app looks the way I like.
- **H3** As a user, I want the app in my language, Spanish or English, from
  the first launch, so that I understand every word.
- **H4** As a user who works with the keyboard or a screen reader, I want to
  reach and use everything without a mouse, so that I can use the app at all.
- **H5** As a user, I want the window to come back where I left it, so that I
  do not arrange it every time.
- **H6** As a contributor, I want one shared set of colours, type and spacing
  for every screen, so that new screens look right without new decisions.

## What this spec proves, and what later specs prove

This spec delivers the frame and the Settings screen. Its tests cover those,
plus checks that fail for any screen that breaks R11, R27 to R29 or R34.
Every later spec that adds a screen repeats the keyboard, focus, screen
reader, language and four-look checks for that screen (article XI).

## Functional requirements

### The sidebar

- **S002-R1** THE APP SHALL show a sidebar on the left of the main window,
  with its entries in the groups and order of S000: Make, Organise, Automate,
  then Queue, Engines and Settings at the bottom. The place of "Search or
  run" belongs to spec 020.
- **S002-R2** THE APP SHALL show a sidebar entry only when the feature it
  opens is available in the build (S000), and SHALL hide a group heading
  that has no entry shown. With this spec and specs 010 and 018, the
  entries are Quick Drop, Tools, Library and Settings.
- **S002-R3** WHEN the user chooses a sidebar entry, THE APP SHALL show that
  entry's screen, mark the entry as the current one, and leave the keyboard
  focus on the entry. A drag of files over the window brings Quick Drop
  without moving the focus (S010-R3).
- **S002-R4** THE APP SHALL show the codename at the top of the sidebar, with
  the version in small text below it and a placeholder mark beside it, and
  SHALL show the codename and the version in the window title. The mark is a
  plain rounded square in the chosen colour, with no name for screen
  readers, until D-015 is decided. This keeps S001-R1 met.

### Theme and colour

- **S002-R5** THE APP SHALL offer three theme choices: System, Light and Dark.
- **S002-R6** WHILE the theme choice is System, THE APP SHALL use the light
  or dark mode the operating system sets for apps, and SHALL follow a change
  of that mode while the app is open.
- **S002-R7** THE APP SHALL offer two colours, violet and orange, each in a
  light and a dark version (D-037).
- **S002-R8** WHEN no theme or colour choice is kept, THE APP SHALL use the
  System theme choice and the violet colour.
- **S002-R9** WHEN the user changes the theme choice or the colour, THE APP
  SHALL apply it to every open screen within the time of N2, with no
  restart, SHALL keep the keyboard focus on the control the user used, and
  SHALL keep the choice for later launches.
- **S002-R10** WHERE the operating system allows it, THE APP SHALL draw the
  window's title bar in the theme in effect.

### Language

- **S002-R11** THE APP SHALL show every text of its screens in Spanish (as
  used in Spain) or in English (as used in the United States), in the
  language in effect. The exceptions are the codename, the version, the two
  language names of R14, and text the operating system draws itself. Both
  languages hold the same set of texts, with none missing.
- **S002-R12** WHILE the user has not chosen a language, THE APP SHALL use
  Spanish if the operating system's display language is any variant of
  Spanish, and English for any other language or when the system reports
  none, and SHALL follow a change of that language at the next start.
- **S002-R13** WHEN the user chooses a language, THE APP SHALL apply it to
  every open screen within the time of N2, with no restart, SHALL keep the
  keyboard focus on the control the user used, and SHALL keep the choice for
  later launches, after which the system's language no longer applies.
- **S002-R14** THE APP SHALL show the name of each language in that language:
  "Español" and "English".

### Settings

- **S002-R15** THE APP SHALL have a Settings screen, opened from the sidebar,
  with an Appearance section (theme choice and colour) and a Language
  section.
- **S002-R16** (removed 2026-12-14) WHILE Settings is the only screen
  available in the build, THE APP SHALL open on Settings. Replaced by
  S010-R1.

### Start-up and kept choices

- **S002-R17** WHEN the app starts, THE APP SHALL not show the window until
  its content is drawn in the theme, colour and language in effect, so no
  frame shows an empty background or another theme or language.
- **S002-R18** WHEN the app starts, THE APP SHALL put the keyboard focus on
  the current sidebar entry.
- **S002-R19** IF a kept choice (theme, colour, language or window place) is
  missing, cannot be read or is not a known value, THEN THE APP SHALL use,
  for that choice alone, the value it uses when nothing is kept, keep the
  other choices, show no message and keep working.
- **S002-R20** IF a choice cannot be saved, THEN THE APP SHALL apply it for
  the rest of the session, show no message and keep working.
- **S002-R21** THE APP SHALL keep the choices on the computer, for the
  current user of the computer, and SHALL send them nowhere.

### The window

- **S002-R22** WHEN no window place is kept, THE APP SHALL open the window at
  960 by 640 scaled pixels, reduced to fit the usable area of the main screen
  when that is smaller, centred on the main screen.
- **S002-R23** WHEN the app closes, THE APP SHALL keep the window's normal
  size and position and whether it was maximised, and SHALL restore them at
  the next start. A window restored maximised returns to the kept normal
  size when the user restores it. A window closed while minimised keeps the
  normal size and position it had before.
- **S002-R24** IF the title bar at the kept position cannot be reached on
  any connected screen, THEN THE APP SHALL open the window centred on the
  main screen.
- **S002-R25** IF the kept size is larger than the screen the window opens
  on, THEN THE APP SHALL reduce it to fit that screen.
- **S002-R26** THE APP SHALL not let the main window become smaller than 800
  by 560 scaled pixels, or than the usable area of the screen when that is
  smaller.

### Access

- **S002-R27** THE APP SHALL let the user reach and use every control with
  the keyboard alone, in an order that follows the layout, starting with the
  sidebar.
- **S002-R28** THE APP SHALL show a visible focus mark on the control that
  has the keyboard focus, in every theme and colour.
- **S002-R29** THE APP SHALL give every control a name and, where it has one,
  a state that screen readers announce, in the language in effect, and SHALL
  tell screen readers which language its text is in, including after a
  change of language.
- **S002-R30** THE APP SHALL follow the operating system's text size and
  display scaling. At the minimum window size, in either language, with the
  text size at 200%, no text is cut off and nothing overlaps; text may wrap
  and a screen may scroll. Above 200% the same holds, and the sidebar may
  scroll too.
- **S002-R31** THE APP SHALL let the sidebar's width grow with the text
  size, and SHALL not let the user resize or collapse the sidebar.
- **S002-R32** WHILE the operating system asks for reduced motion, THE APP
  SHALL show changes without animation.
- **S002-R33** WHILE a contrast theme of the operating system is on, THE APP
  SHALL use the system's contrast colours instead of its own looks, with the
  borders of controls and the focus mark still visible.

### The shared look

- **S002-R34** THE APP SHALL take every colour, font, text size, spacing,
  corner and motion value on every screen from one shared set of named
  values. The colours are defined for each of the four looks (two themes by
  two colours); the other values are shared by all four. A check fails for
  any screen that uses a value outside the set.
- **S002-R35** THE APP SHALL show its text in the fonts bundled with it
  (D-038), with no network access.

## Non-functional requirements

- **S002-N1** Every screen meets WCAG 2.2 level AA in all four looks. Text
  has a contrast of at least 4.5 to 1 with its surface (3 to 1 for large
  text), and controls and the focus mark have at least 3 to 1 with what is
  next to them. Where a colour of the mockup fails this, the colour changes
  and this requirement stands. It does not apply to the system's colours of
  R33.
- **S002-N2** On the reference machine (S001-N2), start-up stays within the
  target of S001-N3, and a change of theme, colour or language takes at most
  100 milliseconds from the user's action to the first frame entirely in the
  new look or language, with no mixed frame. The automatic checks measure it
  as an approximation; it is measured on a machine matching S001-N2 before
  each public release, as S001-N3 is.
- **S002-N3** Supported system: Windows 11, as in S001-N1. The automatic
  checks also build and test the app on macOS and Linux, with these
  fallbacks where a system lacks a setting: no light or dark mode reported
  gives the light theme; no display language reported gives English; no
  reduced-motion setting means changes are animated; no system text size
  means the app follows display scaling only; where the system does not let
  an app place its window, the app keeps its size and maximised state only.
- **S002-N4** One density only: the soft look of the mockup with large
  targets.

## Output and naming

Not applicable. This spec writes no user files. It keeps the user's choices
and the window's place between launches (R21).

## Edge cases

- The operating system's language is neither Spanish nor English (for
  example Catalan or French): the app uses English (R12).
- The Windows language changes while the user has not chosen one: the app
  follows it at the next start (R12). After the user chooses one, it does not
  (R13).
- The operating system switches between light and dark while the app is
  open: with System chosen, the app follows (R6); with Light or Dark chosen,
  nothing changes. If it switched while the app was closed, the next start
  shows the new mode, with no frame in the old one (R17).
- The screen the window was on is disconnected, or only a sliver of the
  window is left on a screen: R24.
- The window was closed on a large monitor and the app opens on a smaller
  laptop screen: R25.
- The window is moved between two screens with different scaling: it keeps
  its size in scaled pixels.
- The window is at its minimum size with the longer Spanish labels and the
  text size at 200%: R30.
- The window was closed maximised or minimised: R23.
- The window was left partly outside the screen's usable area, with enough
  of its title bar on the screen to stay there (R24): it reopens at the same
  size, moved so the whole window is inside the usable area.
- The window was snapped to part of the screen (for example with Win+Left):
  it reopens at the place and size it had before it was snapped, the normal
  place Windows keeps for it (R23).
- The main screen is smaller than the first window (for example 1920 by 1080
  at 175%): the first window is reduced to fit (R22).
- One kept choice is damaged and the others are fine: only that one falls
  back (R19).
- The computer has no network, at the first launch or any other: nothing in
  this spec uses the network (R35).
- A Windows contrast theme is turned on while the app is open: the app
  switches to the system's colours (R33).
- A sidebar group has no available entry: its heading is not shown (R2).

## Out of scope

- Quick Drop and its becoming the opening screen: spec 010.
- The pad and the switch between the pad and the main window: spec 019.
- "Search or run", its place and its keyboard shortcut: spec 020.
- The Queue screen: spec 021.
- Engines and every other setting: spec 022, which adds to the Settings
  screen of this spec.
- The final product name (D-006), the logo and the mascot (D-015). The
  codename and the placeholder mark stay until those are decided.
- A compact density, a sidebar the user can resize or collapse, a third
  language, and dates and numbers, which no screen of this spec shows.
- The installer and updates: spec 023.

## Done when

- The app opens with the sidebar and the Settings screen, in the theme,
  colour and language of the first launch or the ones kept.
- Each of the four looks and both languages can be chosen in Settings, apply
  within N2 and are kept.
- The whole app can be used with the keyboard alone and with Windows
  Narrator, with a visible focus mark.
- Every pair of colours the shared set declares as used together (text on
  its surface, a control or the focus mark on what is next to it) is checked
  automatically against S002-N1 in all four looks.
- A manual pass over the WCAG 2.2 AA criteria that cannot be checked
  automatically is recorded, with its result, in the validation table.
- Every functional requirement has a passing test that names it.
- Article XI is met for the frame and Settings, so the exception D-023 ends.
  A public release still waits for the rest of S000 and D-006.

## Open questions

None. The question on Windows contrast themes was answered by the owners on
2026-12-13 (R33).

## Changelog

- 2026-12-13: drafted from the owners' answers in chat: both colours (D-037);
  System, Light or Dark, starting on System and violet; the language from
  the system; a small Settings screen extended later by spec 022; entries
  hidden until available; the window remembered, minimum 800 by 560, sidebar
  of fixed width; WCAG 2.2 AA; bundled fonts (D-038); US English and Spanish
  of Spain. The owners also accepted these five points as proposed: (A) the
  codename "Mediapp" and the placeholder mark until D-006 and D-015, the
  name kept in one place, no mascot; (B) the app opens on Settings until
  Quick Drop exists; (C) the design system is the shared values for the four
  looks plus only the parts this spec uses, with no gallery and nothing in
  advance; (D) one density, the soft look; (E) start-up within the 2-second
  target, no flash of the wrong theme or language, and a change shown within
  100 milliseconds.
- 2026-12-13: clarify pass by a different model. The owners accepted these
  answers: the app follows Windows contrast themes (R33); S000 amended so an
  entry appears once its feature exists; the language follows the system
  until the user chooses one, any Spanish counting as Spanish (R12, R13);
  the minimum size in scaled pixels or the screen when smaller, 200% text
  with wrapping, a sidebar that grows with the text (R26, R30, R31); mockup
  colours change where they fail AA, and a manual AA pass is recorded (N1,
  Done when); first window 960 by 640 centred, an unreachable title bar
  counts as off-screen, too-large sizes shrink (R22 to R25); focus starts on
  and stays on the sidebar entry, stays on the control used after a change,
  and screen readers are told the language (R3, R9, R13, R18, R29); damaged
  or unsaved choices fall back one by one with no message, kept on the
  computer for the current user (R19 to R21); the version also shown under
  the name in the sidebar (R4); the title bar follows the theme where allowed
  (R10). Wording fixes: measurement of N2, exceptions to "every text",
  fallbacks on macOS and Linux, what later specs must prove.
- 2026-12-13: approved by the owners in chat.
- 2026-12-14: after the review of the implementation, the owners chose
  (D-040): the first window is reduced to fit a smaller main screen (R22);
  a window left partly outside the usable area reopens moved inside, and a
  snapped window reopens at its place before the snap (edge cases).
- 2026-12-14: spec 010 adds Quick Drop: R2 and R3 amended, R16 removed
  (D-046).
- 2026-12-18: R2 adds Tools and Library to the sidebar. Approved by the
  owners with spec 018 (D-049).
