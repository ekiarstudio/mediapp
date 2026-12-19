# Recipe files

**Formats:** `mediapp-workflow`, version 1, for each recipe;
`mediapp-recipes`, version 1, for the pinned ones
**Read by:** the app from version 0.1.0
**Defined by:** spec 018 (`specs/018-tools/`), requirements S018-R26 to R36

A recipe is a list of steps with their settings, and no file. Each one is a
workflow file as [workflow.md](workflow.md) describes, so anything that
reads workflows reads recipes.

## Where they are

In the app's data folder, beside the user's choices:

- `recipes/`, with one file for each recipe: `1.json`, `2.json` and so on.
  The name without `.json` is the recipe's id; a new recipe takes the number
  above every other. A recipe copied into the folder by hand, with any name,
  is listed the next time the Library is shown.
- `recipes.json`, with the ids of the pinned recipes in their order.

The app makes the folder with four examples when there is none. While it
does, the folder is called `recipes.new`.

## A recipe

A workflow with one input (`files`), one step and one result. The step is
`media.edit`, or `media.join` for a recipe that joins images. A workflow
with any other form, or with a setting that is not listed here, is shown in
the Library as one the tools cannot use, and is never changed.

The input's kind is always written as `video`; the kind of file a recipe
takes is the setting `takes`.

### Settings of `media.edit`

| Setting | Value | When left out |
|---|---|---|
| `steps` | Which steps there are, with spaces between them and in this order: `trim`, `crop`, `speed`, `mute`, `convert`. | none |
| `takes` | `image`, `animation`, `video`, `audio`, or `any` for every kind the steps fit. | `any` |
| `start`, `end` | Trim: seconds from the first frame. An `end` of 0 is the end of the file. | 0, 0 |
| `shape` | Crop: `free`, `1:1`, `9:16`, `16:9`, `4:5` or `4:3`. | `free` |
| `x`, `y` | Crop: the centre of the area, as shares of the picture from 0 to 1. | 0.5, 0.5 |
| `width`, `height` | Crop: for `free`, the size as shares of the picture. For a shape, `width` is the share of the largest area of that shape that fits the picture, and `height` is not used. | 1, 1 |
| `speed` | Speed: from 0.1 to 10. | 2 |
| `format` | Convert to: `mp4`, `webm`, `mov`, `mkv`, `gif`, `webp`, `png` or `jpg`. | `mp4` |
| `quality` | Convert to: `high`, `normal` or `small`. | `normal` |
| `rate` | Convert to, for a video made a GIF or a WebP: frames a second, from 1 to 50. 0 is the usual one. | 0 |
| `side` | The same, the long side in pixels, from 16. 0 is the usual one. | 0 |

The settings of a step that is not in `steps` are not written.

### Settings of `media.join`

| Setting | Value |
|---|---|
| `format` | `gif`, `webp` or `mp4`. |
| `quality` | `high`, `normal` or `small`. |
| `seconds` | How long each image is shown, from 0.02 to 60. |
| `name` | Empty: the result is named after the first image when the recipe runs. |

### Example

In the app's own layout; the app's tests read it.

```json
{
  "format": "mediapp-workflow",
  "version": 1,
  "readableBy": "0.1.0",
  "name": "Square clip, twice as fast",
  "inputs": [
    {
      "id": "files",
      "name": "Files",
      "kind": "video",
      "files": "one"
    }
  ],
  "steps": [
    {
      "id": "steps",
      "capability": "media.edit",
      "inputs": {
        "file": {
          "input": "files"
        }
      },
      "settings": {
        "height": {
          "value": 1
        },
        "shape": {
          "value": "1:1"
        },
        "speed": {
          "value": 2
        },
        "steps": {
          "value": "crop speed"
        },
        "takes": {
          "value": "video"
        },
        "width": {
          "value": 1
        },
        "x": {
          "value": 0.5
        },
        "y": {
          "value": 0.5
        }
      }
    }
  ],
  "results": [
    {
      "id": "file",
      "from": {
        "step": "steps",
        "result": "file"
      }
    }
  ]
}
```

## The pinned recipes

```json
{
  "format": "mediapp-recipes",
  "version": 1,
  "pinned": [
    "2",
    "1"
  ]
}
```

An id with no recipe, or of a recipe that cannot be used, is ignored. A file
that cannot be read counts as no pins. The app never writes over a file of a
higher version.
