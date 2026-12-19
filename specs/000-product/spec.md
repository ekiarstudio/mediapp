# Spec 000 · Product

| | |
|---|---|
| **Status** | Approved (2026-12-13, by the owners, with the decisions listed below deferred) |
| **Owner** | Ekiar Studio |
| **Created** | 2026-12-13 |
| **Depends on** | `CONSTITUTION.md` |
| **Mockup** | `docs/plan/combined.html`, part 2 "Your mix, developed"; `docs/plan/pad.html` |

This is the umbrella spec. It says what the product is and how it is organised.
Each feature has its own spec, listed in `specs/ROADMAP.md`, and must fit
inside this one. "Mediapp" is a working codename.

## Context and goal

People who make things with images and video lose time on small, repeated
jobs: convert this, mute that, crop it square, make a GIF. Each job means
opening a heavy editor or pasting a command. The same people are starting to
use AI models, locally and in the cloud, and those tools are powerful but
scattered and hard to repeat.

Mediapp does the small jobs in one drop, with the result saved next to the
original under a predictable name. The same app then grows with the user:
saved recipes, organised projects, reusable styles and characters, and full AI
workflows, without ever forcing the complicated view on someone who only wants
the simple one.

## Users

- **The quick converter.** Has a file, wants another format or a small edit,
  now. Never opens a project.
- **The maker.** Designer, illustrator, video editor or small studio. Repeats
  the same chains of steps and wants them saved and one click away.
- **The AI creator.** Runs ComfyUI or cloud models. Wants projects, consistent
  styles and characters, and a record of how each result was made.

## How the product is organised

One concept at three depths. Each depth is the previous one, opened up.

| Depth | What it is | Where the user meets it |
|---|---|---|
| Quick action | One built-in operation with sensible defaults | Quick Drop, the pad |
| Recipe | One or more steps with saved settings and a naming rule | Tools, the pad, Library |
| Workflow | A graph of steps with inputs, usable as a form or as a node graph | Workflows, Projects |

The main window has a fixed sidebar in three groups, plus what is always there:

- **Make:** Quick Drop, Tools
- **Organise:** Projects (with pinned projects), Library (Styles, Characters, Recipes, Models)
- **Automate:** Workflows
- **Always there:** Queue, Engines, Settings, and "Search or run"

An entry appears once its feature exists in the build; until then it is not
shown (spec 002).

**The pad** is the same app shrunk to a small window that stays on top of
other windows and shows the pinned recipes, so a file can be dropped on a
recipe from any folder without bringing the main window forward.

A **project** is a folder the user owns. It holds inputs, results, the styles
and characters used, the workflows, and the history of every run. There is no
chatbot: the user gives commands through a prompt bar with reference chips,
and each command becomes a run with a visible recipe or workflow behind it.

## User stories

- **H1** As a quick converter, I want to drop a file and pick an action, so
  that the result appears next to my file without any other question.
- **H2** As a maker, I want to chain steps and save them as a recipe, so that
  I can repeat them with one drop.
- **H3** As a maker, I want my pinned recipes floating over my other apps, so
  that I can use them without switching windows.
- **H4** As an AI creator, I want to import a ComfyUI workflow and use it as a
  simple form, so that I do not rewire nodes for every run.
- **H5** As an AI creator, I want saved styles and characters, so that results
  stay consistent across a project.
- **H6** As any user, I want to see how a result was made and run it again, so
  that nothing I made is a one-off I cannot reproduce.

## Functional requirements

Product-level only. Feature specs refine these and may not contradict them.

**Dropping and running**

- **S000-R1** WHEN the user drops one or more files on Quick Drop, THE APP
  SHALL offer only the actions that apply to those file types.
- **S000-R2** WHEN the user picks a quick action, THE APP SHALL run it with
  its defaults without asking anything else.
- **S000-R3** WHEN a run finishes, THE APP SHALL show the result with a way to
  open it and a way to show it in its folder.
- **S000-R4** WHILE a run is in progress, THE APP SHALL show its progress and
  let the user cancel it.

**Outputs**

- **S000-R5** WHEN a run started outside a project writes a file, THE APP
  SHALL save it in the folder of the source file, under the name given by the
  action's naming rule.
- **S000-R6** IF a file with the output name already exists, THEN THE APP
  SHALL add a numeric suffix and leave the existing file unchanged.
- **S000-R7** IF the source folder cannot be written to, THEN THE APP SHALL
  ask for a destination once and reuse it for the rest of that batch.
- **S000-R8** THE APP SHALL never modify, move or delete a source file.

**Recipes and workflows**

- **S000-R9** WHEN the user has configured one or more steps in a tool, THE
  APP SHALL let them save the steps as a recipe and pin it.
- **S000-R10** THE APP SHALL let any recipe be opened as a workflow, and any
  workflow be used through a form without opening the graph.
- **S000-R11** WHEN a workflow marks a value as an input, THE APP SHALL show
  that value as a field in the workflow's form.

**The pad**

- **S000-R12** WHEN the user opens the pad, THE APP SHALL show the pinned
  recipes in a small window that stays above other windows.
- **S000-R13** WHEN the user drops files on a recipe in the pad, THE APP SHALL
  run that recipe exactly as the main window would.
- **S000-R14** THE APP SHALL let the user switch between the pad and the main
  window in one action, in both directions.

**Projects and library**

- **S000-R15** WHEN a run happens inside a project, THE APP SHALL record what
  made the result (workflow or recipe, settings, inputs, engine) and let the
  user run it again.
- **S000-R16** WHEN a project folder is copied to another computer and opened
  there, THE APP SHALL show its results and history.
- **S000-R17** THE APP SHALL let the user save styles and characters, each
  made of reference images, text, or both, and attach them to a run.

**Engines**

- **S000-R18** THE APP SHALL run every built-in conversion and edit on the
  user's computer with no network connection.
- **S000-R19** WHEN a run would send data to a cloud service, THE APP SHALL
  make that visible before the run starts.
- **S000-R20** WHEN the user connects a ComfyUI server, THE APP SHALL run
  imported ComfyUI workflows on it and collect their results as runs.

**Everywhere**

- **S000-R21** THE APP SHALL offer every screen in a light and a dark theme
  and in Spanish and English.
- **S000-R22** WHEN the user opens "Search or run", THE APP SHALL let them
  find and start any action, recipe, workflow or project from the keyboard.

## Non-functional requirements

- **S000-N1** Platforms: Windows first. macOS and Linux follow; nothing in the
  first release may block them.
- **S000-N2** The app is ready for a drop within 2 seconds of launch on the
  reference machine defined in spec 001.
- **S000-N3** The interface stays responsive during any run.
- **S000-N4** Every screen can be used with the keyboard alone.
- **S000-N5** The source is public under GPL-3.0-or-later (D-017).

## Output and naming

The built-in rules. Each feature spec owns the detail of its own rule.

| Action | Output name |
|---|---|
| Convert image | `name.<new ext>` |
| Convert video | `name.<new ext>` |
| Change speed | `name_speed_<n>x.<ext>` |
| Mute | `name_muted.<ext>` |
| Crop video | `name_crop.<ext>` |
| Trim video | `name_trim.<ext>` |
| Video to animation | `name.gif` or `name.webp` |
| Images to animation or video | the name the user types |
| Upscale | `name_<n>x.<ext>` |
| Reduce colours | `name_<n>colors.<ext>` |
| Chained steps | suffixes in step order, for example `name_speed_2x_muted.mp4` |

## Edge cases

Covered by product rules above and detailed in feature specs: name clashes
(R6), read-only folders (R7), mixed file types in one drop (R1), cancelled
runs (R4, and no partial file is left behind), source removed while running,
no network (R18), engine not installed or not reachable.

## Out of scope

- A chatbot or free conversation with an assistant.
- A timeline video editor or a layer-based image editor.
- Hosting or selling AI models. The app connects to engines the user has.
- The website, store listing and support page (EkiarBrand project).
- Generating code from specs (see `specs/README.md`).

## Done when

The first public release is done when every row of the naming table that
belongs to phase 1 works on a clean Windows install with no settings touched,
from the main window and from the pad.

## Deferred decisions

Postponed by the owners when they approved this spec. None changes what the
product is. Each must be settled before the spec named in the last column is
approved.

| Decision | Record | Settle before |
|---|---|---|
| Product name (codename `mediapp` until then) | D-006 | S023, and anything public |
| Licence | D-007 | Settled 2026-12-13: GPL-3.0-or-later (D-017) |
| How official builds are distributed and paid for | D-008 | S023 |
| Accent colour: violet from the mockup or Ekiar orange | D-011 | Settled 2026-12-13: both, chosen by the user (D-037) |
| Which GPUs local AI supports at first | D-012 | S040 |
| Which cloud services come first | D-013 | S062 |
| Reference machine for the target in S000-N2 | D-019 | Settled 2026-12-13: defined in S001-N2 |

## Open questions

None.

## Changelog

- 2026-12-13: drafted from the plan, the chosen mockup and the decisions in `docs/DECISIONS.md`.
- 2026-12-13: approved by the owners. Open questions became deferred decisions; the name stays undecided.
- 2026-12-13: licence and reference machine marked as settled (D-017, D-019), and S000-N5 names the licence. Approved by the owners.
- 2026-12-13: a sidebar entry appears once its feature exists; accent colour settled (D-037). Approved by the owners in chat, during the clarify pass of spec 002.
- 2026-12-18: naming table: trim a video. Approved by the
  owners with spec 018 (D-049).
