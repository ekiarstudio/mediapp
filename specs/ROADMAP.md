# Roadmap

Every spec and its status. Statuses are defined in `specs/README.md`.
Numbers are grouped by phase with gaps on purpose; an ID is never reused.
A spec that is "Not started" has no folder yet.

The order inside a phase is the order of work. A phase ships when its "Done
when" line is true.

## Phase 0 · Foundations

Done when: an empty app window opens from a clean checkout on Windows, CI runs
tests and the traceability check, and a workflow of one step can run through
the queue from a test.

| ID | Spec | Status |
|---|---|---|
| S000 | Product | Approved |
| S001 | App skeleton and project checks (build, automatic checks, spec-and-test check, licence inventory, reference machine) | In progress |
| S002 | Design system and app shell (tokens, light and dark, sidebar, Spanish and English) | Not started |
| S003 | Workflow engine and job queue (graph format, progress, cancel, limits) | Not started |
| S004 | Output naming and safe writing | Not started |
| S005 | FFmpeg engine (sidecar, probing, progress) | Not started |

## Phase 1 · Quick Drop (first public release)

Done when: every phase 1 row of the naming table in S000 works on a clean
Windows install with no settings touched, from the main window and from the pad.

| ID | Spec | Status |
|---|---|---|
| S010 | Quick Drop: drop, action picker, results | Not started |
| S011 | Convert image | Not started |
| S012 | Convert video | Not started |
| S013 | Video to GIF or animated WebP | Not started |
| S014 | Change video speed | Not started |
| S015 | Mute video | Not started |
| S016 | Crop video (presets and free) | Not started |
| S017 | Images to animation or video | Not started |
| S018 | Tools with steps; save as recipe; pin | Not started |
| S019 | The pad | Not started |
| S020 | Search or run | Not started |
| S021 | Queue | Not started |
| S022 | Settings and Engines (basic) | Not started |
| S023 | Windows installer and updates | Not started |

## Phase 2 · Image lab

Done when: a raster image and an SVG can each be reduced to a chosen number of
colours, with one colour replaced by another, from Quick Drop.

| ID | Spec | Status |
|---|---|---|
| S030 | Reduce colours, raster | Not started |
| S031 | Reduce and replace colours, vector | Not started |
| S032 | Image basics: resize, crop, trim, rotate, strip metadata | Not started |
| S033 | Raster to vector | Not started |

## Phase 3 · Local AI

Done when: an image can be upscaled on the user's GPU, or on the CPU when
there is none, with the model's licence shown before download.

| ID | Spec | Status |
|---|---|---|
| S040 | Local models: download, storage, licences | Not started |
| S041 | Upscale image | Not started |
| S042 | Remove background | Not started |
| S043 | Upscale video | Not started |

## Phase 4 · Projects and library

Done when: a project made on one computer opens on another with its results
and history, and a result can be run again.

| ID | Spec | Status |
|---|---|---|
| S050 | Projects: portable folder and catalogue | Not started |
| S051 | Project views: Results, Files, Runs, inspector | Not started |
| S052 | Styles | Not started |
| S053 | Characters | Not started |
| S054 | Library | Not started |

## Phase 5 · Workbench

Done when: a ComfyUI workflow file can be imported, used as a form inside a
project, and opened and edited as a graph.

| ID | Spec | Status |
|---|---|---|
| S060 | ComfyUI engine | Not started |
| S061 | Import a workflow and choose its inputs (form view) | Not started |
| S062 | Cloud engines and keys | Not started |
| S063 | Prompt bar and commands in projects | Not started |
| S064 | Graph editor | Not started |

## Phase 6 · Video AI and release polish

Done when: signed installers with updates exist for Windows, macOS and Linux.

| ID | Spec | Status |
|---|---|---|
| S070 | Cuts from a video | Not started |
| S071 | AI video workflows | Not started |
| S072 | macOS release | Not started |
| S073 | Linux release | Not started |

## What happens next

1. Done 2026-12-13: the owners ratified `CONSTITUTION.md` and approved S000.
2. Done 2026-12-13: S001 approved, its plan approved (D-030) and its 20
   tasks written. T1 to T20 done 2026-12-13; the owners decide
   whether S001 becomes Implemented. S001 is In progress.
3. S002 to S005 follow in order, then phase 1.
