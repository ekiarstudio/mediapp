# Workflow file format

**Format:** `mediapp-workflow`, version 1
**Read by:** the app from version 0.1.0
**Defined by:** spec 003 (`specs/003-workflow-engine/`), requirements S003-R1
to R7 and S003-N4

A workflow is a graph of steps. Each step names a capability (what it does,
such as `video.speed`), never a particular engine, so the same file runs with
whichever engine the app has for that capability. Connections carry a result
of one step into an input of another. A workflow may branch (one result used
by several steps), merge (one step using the results of several) and have
several final results. It may not have loops.

## The file

- JSON (RFC 8259), UTF-8, without a byte order mark.
- The app writes LF line ends, two spaces of indent and a final newline, the
  top keys in the order below, and every object of free keys (`inputs` and
  `settings` of a step, and objects inside a setting's value) with its keys
  sorted. A file the app wrote gives the same bytes when the app stores it
  again. A file written by hand may use any spacing and key order; the app
  reads the same meaning and stores it in its own layout.
- Every field not described here is refused. Any addition to the format
  raises its version.

## Top level

| Key | Value |
|---|---|
| `format` | Always `"mediapp-workflow"`. |
| `version` | The format version, a whole number. This document describes `1`. |
| `readableBy` | The lowest app version that reads this format version, as text. For version 1, `"0.1.0"`. |
| `name` | The workflow's name, as text. |
| `inputs` | The workflow's inputs, a list. May be left out when empty. |
| `steps` | The steps, a list. At least one. |
| `results` | The workflow's final results, a list. May be left out when empty. |

`format`, `version` and `readableBy` keep their meaning in every later
version. An app refuses a file whose `version` is higher than the one it
reads, naming the `readableBy` written in the file, without reading anything
else of it.

Ids are text and unique within `inputs`, within `steps` and within
`results`.

## Inputs

An input of the workflow is a value a form can ask for when the workflow
runs.

| Key | Value |
|---|---|
| `id` | The input's id. |
| `name` | The name a form shows. |
| `kind` | One of `image`, `video`, `animation`, `audio`, `text`, `number`. |
| `files` | For `image`, `video`, `animation` and `audio` only, and required for them: `"one"` or `"several"`. |
| `default` | For `text` (a text) and `number` (a number) only, and optional: the value a form starts with. |

An input with no `default` must be given a value when the workflow runs.

## Steps

| Key | Value |
|---|---|
| `id` | The step's id. |
| `capability` | The id of the capability the step runs, such as `video.speed`. |
| `inputs` | An object from each input name of the capability to where it comes from. May be left out when empty. |
| `settings` | An object from setting names of the capability to their values. May be left out when empty. |

Where a step input comes from:

- `{ "input": "source" }`: the workflow input with that id.
- `{ "step": "speed", "result": "video" }`: the result named `video` of the
  step with id `speed`.

The kind of what is connected, and whether it is one file or several, must
match the capability's input.

A setting is one of:

- `{ "value": v }`: the value itself, any JSON value the capability accepts
  for that setting.
- `{ "input": "factor" }`: the workflow input with that id.

A setting left out takes the default its capability defines, which is the
same for every engine.

## Results

| Key | Value |
|---|---|
| `id` | The result's id. |
| `from` | `{ "step": id, "result": name }`: the step result that is a final result of the workflow. |

## Numbers

Whole numbers are written without a fraction (`2`, not `2.0`). Other numbers
are written in the shortest form that reads back as exactly the same number.
JSON has no way to write NaN or infinity, so neither can appear.

## Example

A workflow of one step that changes the speed of one video. Its speed is an
input of the workflow, with half speed as the form's starting value. The
example is in the app's own layout, and the app's tests read it.

```json
{
  "format": "mediapp-workflow",
  "version": 1,
  "readableBy": "0.1.0",
  "name": "Half speed",
  "inputs": [
    {
      "id": "source",
      "name": "Video",
      "kind": "video",
      "files": "one"
    },
    {
      "id": "factor",
      "name": "Speed",
      "kind": "number",
      "default": 0.5
    }
  ],
  "steps": [
    {
      "id": "speed",
      "capability": "video.speed",
      "inputs": {
        "video": {
          "input": "source"
        }
      },
      "settings": {
        "factor": {
          "input": "factor"
        }
      }
    }
  ],
  "results": [
    {
      "id": "video",
      "from": {
        "step": "speed",
        "result": "video"
      }
    }
  ]
}
```

## Recipes

A recipe of the app is a workflow of one step. Where recipes are kept, and
the settings of their step, are in [recipes.md](recipes.md).

## Later versions

The first spec that changes this format raises its version and adds the
upgrade of older files in memory: an older file opens in the newer app and
runs, and the file itself is unchanged until the user saves it.
