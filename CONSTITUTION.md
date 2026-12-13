# Constitution

**Version:** 1.0.0 (ratified by Ekiar Studio on 2026-12-13)
**Last amended:** 2026-12-13

This file holds the rules that every spec, plan, task and line of code in this
repository must respect. It is short on purpose. If a rule here and anything
else in the repository disagree, this file wins and the other thing is a bug.

"Mediapp" is the working codename of the product until a name is chosen
(see `docs/DECISIONS.md`, D-006).

## Order of authority

1. `CONSTITUTION.md` (this file)
2. `specs/000-product/spec.md` (what the product is)
3. Feature specs in `specs/NNN-slug/spec.md`
4. Each feature's `plan.md` and `tasks.md`
5. Code, tests and comments

A lower level may add detail. It may never contradict a higher one.

## Articles

### I. Specs come first and stay true

No behaviour is built without an approved spec. After the feature ships, its
spec stays in the repository and is kept correct for as long as the feature
exists. A change in behaviour starts as a change to the spec, in the same
change set as the code. The full process is in `specs/README.md`.

### II. Originals are never touched

The app never modifies, moves or deletes a user's source file. An output never
overwrites an existing file; on a name clash it gets a numeric suffix. The only
exception is an action whose spec says, in its first paragraph, that it replaces
a file, and which asks the user each time.

### III. Local first, private by default

Every feature that can run on the user's machine does so and works offline.
Nothing leaves the machine unless the user chose a cloud engine for that run.
No telemetry without explicit opt-in. Secrets live in the operating system
keychain and never in project files, logs or the catalog.

### IV. One engine

All processing is a workflow graph executed by the job queue in the Rust core.
Quick actions, recipes, the pad, tools, projects and any future command line
are different front doors to the same engine. The interface never processes
media itself and never bypasses the queue.

### V. Nodes are optional

Every workflow can be used through a plain form. No feature may require the
user to open the graph editor. A quick action never shows a node.

### VI. The interface never waits

Long work runs off the interface thread, reports progress and can be cancelled.
Each feature spec states its performance targets and they are tested.

### VII. Cross-platform by default

Windows, macOS and Linux are all targets. A feature that cannot work on one of
them needs a stated fallback in its spec. Platform code sits behind an
interface in the core.

### VIII. Engines are replaceable

FFmpeg, image codecs, ONNX Runtime, ComfyUI and each cloud service sit behind
adapter interfaces. A workflow names a capability and the engine is a setting.
Swapping an engine must not change a workflow file.

### IX. Open formats, portable projects

A project is a normal folder that can be copied, zipped and opened on another
machine with its history intact. Workflows, recipes, styles and characters are
stored in documented, text-based formats.

### X. Open source with clean licences

The source is public. Every dependency, bundled binary and AI model has its
licence recorded, and nothing is shipped whose licence conflicts with the
project's. The app shows the licence of any model it downloads.

### XI. One design system, usable by everyone

The interface is built from design tokens only. Light and dark themes, Spanish
and English, full keyboard access and visible focus are requirements of every
screen, checked before a feature is called done.

### XII. Tests are the gate

Every functional requirement in a spec has at least one automated test that
names its ID. A task ends with its tests passing; nobody moves on with a
failing test. A feature is done when all its requirements pass, and not before.

### XIII. The smallest thing that meets the spec

No speculative options, layers or abstractions. If the spec does not ask for
it, it is not built. Three similar cases come before one general mechanism.

## Amending this file

Only a human owner of the project approves an amendment. An amendment changes
the version (major for removing or redefining an article, minor for adding one,
patch for wording), updates the date above and adds a line below.

## Amendment log

- 0.1.0 (2026-12-13): first draft, written from the product decisions taken so far.
- 1.0.0 (2026-12-13): ratified by the owners without changes to the articles.
