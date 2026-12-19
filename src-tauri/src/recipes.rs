//! Recipes (spec 018): steps saved as workflow files, and the list of those
//! pinned to Quick Drop. Both are described in `docs/formats/recipes.md`.
//!
//! The folder is read again for every list, so a recipe copied into it by
//! hand is seen, and one that cannot be used is listed with its reason
//! (S018-R31). Recipes are read with the workflow reader alone, never
//! checked against the engines, so they are listed when FFmpeg is missing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{fs, io};

use mediapp_engine::workflow::{
    Files, Input, Kind, Literal, Number, Output, Setting, Source, Step, StepResult, Workflow,
    WorkflowError, read, write,
};
use mediapp_ffmpeg::{Convert, EDIT, InputKind, JOIN, Quality, Steps};
use serde::{Deserialize, Serialize};

use crate::quick_drop::Refusal;
use crate::quick_drop::place::{ToRun, Tool};
use crate::quick_drop::tools::tool_of;
use crate::settings::{Language, write_whole};

/// The folder of the recipes, beside the user's choices.
const FOLDER: &str = "recipes";
/// The same folder while the examples are being written (S018-R35).
const FOLDER_NEW: &str = "recipes.new";
/// The pinned recipes and their order.
const PINS: &str = "recipes.json";
const PINS_FORMAT: &str = "mediapp-recipes";
const PINS_VERSION: u64 = 1;

/// The longest name of a recipe, in characters.
const LONGEST_NAME: usize = 80;

const INPUT: &str = "files";
const STEP: &str = "steps";

/// The settings of `media.edit` this version knows.
const EDIT_SETTINGS: [&str; 14] = [
    "steps", "takes", "start", "end", "shape", "x", "y", "width", "height", "speed", "format",
    "quality", "rate", "side",
];

/// The workflow of some steps: one step and one input of any media file,
/// which spec 005 describes with the kind video. `joined` names the result
/// of a join.
pub fn workflow(name: &str, steps: &Steps, joined: &str) -> Workflow {
    let text = |value: &str| Literal::Text(value.to_owned());
    let (capability, port, files, settings) = match (steps.join, &steps.convert) {
        (Some(seconds), Some(convert)) => {
            let seconds = Number::from_f64(seconds).unwrap_or_else(|| 1.into());
            let settings = BTreeMap::from([
                ("format".to_owned(), text(&convert.format)),
                ("name".to_owned(), text(joined)),
                ("quality".to_owned(), text(convert.quality.name())),
                ("seconds".to_owned(), Literal::Number(seconds)),
            ]);
            (JOIN, "files", Files::Several, settings)
        }
        _ => (EDIT, "file", Files::One, steps.to_settings()),
    };
    Workflow {
        name: name.to_owned(),
        inputs: vec![Input {
            id: INPUT.into(),
            name: "Files".into(),
            kind: Kind::Video,
            files: Some(files),
            default: None,
        }],
        steps: vec![Step {
            id: STEP.into(),
            capability: capability.into(),
            inputs: BTreeMap::from([(port.to_owned(), Source::Input(INPUT.into()))]),
            settings: settings
                .into_iter()
                .map(|(name, value)| (name, Setting::Value(value)))
                .collect(),
        }],
        results: vec![Output {
            id: "file".into(),
            from: StepResult {
                step: STEP.into(),
                result: "file".into(),
            },
        }],
    }
}

/// The steps of a workflow made by [`workflow`]; none for any other, also
/// one with a setting this version does not know (S018-R31).
pub fn steps_of(workflow: &Workflow) -> Option<Steps> {
    let ([input], [step], [_]) = (
        workflow.inputs.as_slice(),
        workflow.steps.as_slice(),
        workflow.results.as_slice(),
    ) else {
        return None;
    };
    if !input.kind.is_file() {
        return None;
    }
    let settings = step
        .settings
        .iter()
        .map(|(name, setting)| match setting {
            Setting::Value(value) => Some((name.clone(), value.clone())),
            Setting::Input(_) => None,
        })
        .collect::<Option<BTreeMap<_, _>>>()?;
    let known = |names: &[&str]| settings.keys().all(|name| names.contains(&name.as_str()));
    match step.capability.as_str() {
        EDIT if known(&EDIT_SETTINGS) => Steps::from_settings(&settings).ok(),
        JOIN if known(&["format", "name", "quality", "seconds"]) => {
            let text = |name: &str, default: &str| match settings.get(name) {
                None => Some(default.to_owned()),
                Some(Literal::Text(text)) => Some(text.clone()),
                Some(_) => None,
            };
            let seconds = match settings.get("seconds") {
                None => 0.5,
                Some(Literal::Number(number)) => number.as_f64()?,
                Some(_) => return None,
            };
            let steps = Steps {
                convert: Some(Convert {
                    format: text("format", "gif")?,
                    quality: Quality::named(&text("quality", "normal")?)?,
                    rate: None,
                    side: None,
                }),
                join: Some(seconds),
                ..Steps::default()
            };
            steps.check().ok().map(|()| steps)
        }
        _ => None,
    }
}

/// A recipe as the interface lists it (S018-R28, R31, R32).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeView {
    /// The name of its file, without its extension.
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<Steps>,
    /// The tool its steps belong to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<Tool>,
    /// What a result's name gains, such as `trim_speed_2x`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub suffix: String,
    pub pinned: bool,
    /// Why it cannot be used: `cannot-read`, `newer` or `not-steps`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<&'static str>,
}

/// Every recipe, the oldest first, and the pinned ones in their order.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Listed {
    pub recipes: Vec<RecipeView>,
    pub pinned: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Pins {
    format: String,
    version: u64,
    pinned: Vec<String>,
}

/// The store of recipes. One lock covers every change and every list.
pub struct Recipes {
    dir: PathBuf,
    lock: Mutex<()>,
}

/// The store could not be read or written; nothing was kept.
fn failed(error: io::Error) -> Refusal {
    Refusal {
        code: "store".into(),
        text: Some(error.to_string()),
    }
}

/// A name as it is kept: one line, without spaces around it.
fn clean(name: &str) -> Result<String, Refusal> {
    let name: String = name
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(LONGEST_NAME)
        .collect();
    if name.trim().is_empty() {
        return Err(Refusal::code("name"));
    }
    Ok(name.trim().to_owned())
}

fn checked(steps: &Steps) -> Result<(), Refusal> {
    steps.check().map_err(|text| Refusal {
        code: "steps".into(),
        text: Some(text),
    })
}

/// The recipes of the first start, all pinned (S018-R35).
fn examples(language: Language) -> [(&'static str, Steps); 4] {
    let names = match language {
        Language::Es => [
            "Imagen a WebP",
            "Vídeo a MP4",
            "Vídeo a GIF",
            "Velocidad 2x sin sonido",
        ],
        Language::En => [
            "Image to WebP",
            "Video to MP4",
            "Video to GIF",
            "Speed 2x, no sound",
        ],
    };
    let convert = |takes: InputKind, format: &str| Steps {
        takes: Some(takes),
        convert: Some(Convert {
            format: format.into(),
            quality: Quality::Normal,
            rate: None,
            side: None,
        }),
        ..Steps::default()
    };
    [
        (names[0], convert(InputKind::Image, "webp")),
        (names[1], convert(InputKind::Video, "mp4")),
        (names[2], convert(InputKind::Video, "gif")),
        (
            names[3],
            Steps {
                takes: Some(InputKind::Video),
                speed: Some(2.0),
                mute: true,
                ..Steps::default()
            },
        ),
    ]
}

impl Recipes {
    pub fn new(dir: PathBuf) -> Recipes {
        Recipes {
            dir,
            lock: Mutex::new(()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder(&self) -> PathBuf {
        self.dir.join(FOLDER)
    }

    /// The path of a recipe in the folder. Ids come from the page, so only
    /// a plain file name that is there is taken.
    fn path(&self, id: &str) -> Result<PathBuf, Refusal> {
        let name = format!("{id}.json");
        let plain = Path::new(&name)
            .file_name()
            .is_some_and(|own| own == name.as_str())
            && !name.contains(['/', '\\', ':']);
        let path = self.folder().join(&name);
        if plain && path.is_file() {
            Ok(path)
        } else {
            Err(Refusal::code("gone"))
        }
    }

    /// The ids of the files in the folder, numbers first and in order.
    fn ids(&self) -> io::Result<Vec<String>> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(self.folder())? {
            let path = entry?.path();
            let json = path
                .extension()
                .is_some_and(|extension| extension == "json");
            if let (true, true, Some(stem)) = (json, path.is_file(), path.file_stem()) {
                ids.push(stem.to_string_lossy().into_owned());
            }
        }
        ids.sort_by_key(|id| (id.parse::<u64>().unwrap_or(u64::MAX), id.clone()));
        Ok(ids)
    }

    /// The pinned ids. A file that does not read counts as no pin; one of a
    /// newer version is never written over.
    fn pins(&self) -> io::Result<Vec<String>> {
        let text = match fs::read_to_string(self.dir.join(PINS)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        match serde_json::from_str::<Pins>(&text) {
            Ok(pins) if pins.version > PINS_VERSION => Err(io::Error::other(format!(
                "{PINS} was written by a newer version of the app"
            ))),
            Ok(pins) if pins.format == PINS_FORMAT => Ok(pins.pinned),
            _ => Ok(Vec::new()),
        }
    }

    fn save_pins(&self, pinned: Vec<String>) -> io::Result<()> {
        let pins = Pins {
            format: PINS_FORMAT.into(),
            version: PINS_VERSION,
            pinned,
        };
        let text = serde_json::to_string_pretty(&pins).map_err(io::Error::other)?;
        write_whole(&self.dir, PINS, &format!("{text}\n"))
    }

    /// Makes the store with its examples when there is none (S018-R35). The
    /// folder gets its name last, so a stop half-way starts again.
    fn start(&self, language: Language) -> io::Result<()> {
        if self.folder().is_dir() {
            return Ok(());
        }
        // Windows renames a folder over a file without a word.
        if fs::symlink_metadata(self.folder()).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let new = self.dir.join(FOLDER_NEW);
        match fs::remove_dir_all(&new) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => fs::create_dir_all(&new)?,
        }
        let mut pinned = Vec::new();
        for (at, (name, steps)) in examples(language).iter().enumerate() {
            let id = (at + 1).to_string();
            let text = write(&workflow(name, steps, ""));
            write_whole(&new, &format!("{id}.json"), &text)?;
            pinned.push(id);
        }
        self.save_pins(pinned)?;
        fs::rename(&new, self.folder())
    }

    fn view(&self, id: &str, pinned: bool) -> RecipeView {
        let mut view = RecipeView {
            id: id.to_owned(),
            name: format!("{id}.json"),
            steps: None,
            tool: None,
            suffix: String::new(),
            pinned,
            problem: None,
        };
        let text = fs::read_to_string(self.folder().join(format!("{id}.json")));
        match text.map(|text| read(&text)) {
            Err(_) => view.problem = Some("cannot-read"),
            Ok(Err(WorkflowError::Newer { .. })) => view.problem = Some("newer"),
            Ok(Err(_)) => view.problem = Some("cannot-read"),
            Ok(Ok(workflow)) => {
                view.name.clone_from(&workflow.name);
                match steps_of(&workflow) {
                    Some(steps) => {
                        view.tool = Some(tool_of(&steps));
                        view.suffix = steps.suffix();
                        view.steps = Some(steps);
                    }
                    None => view.problem = Some("not-steps"),
                }
            }
        }
        view
    }

    fn listed(&self) -> io::Result<Listed> {
        let pins = self.pins().unwrap_or_default();
        let recipes: Vec<RecipeView> = self
            .ids()?
            .iter()
            .map(|id| self.view(id, pins.contains(id)))
            .collect();
        // A pin without its recipe, or with one that cannot run, has no
        // tile.
        let usable = |id: &String| {
            recipes
                .iter()
                .any(|recipe| recipe.id == *id && recipe.problem.is_none())
        };
        let pinned = pins.iter().filter(|id| usable(id)).cloned().collect();
        Ok(Listed { recipes, pinned })
    }

    /// Every recipe; the store is made first if there is none.
    pub fn list(&self, language: Language) -> Result<Listed, Refusal> {
        let _held = self.lock();
        self.start(language).map_err(failed)?;
        self.listed().map_err(failed)
    }

    /// A recipe ready to run.
    pub fn to_run(&self, id: &str) -> Result<ToRun, Refusal> {
        let _held = self.lock();
        self.path(id)?;
        let view = self.view(id, false);
        match view.steps {
            Some(steps) => Ok(ToRun {
                name: view.name,
                steps,
            }),
            None => Err(Refusal::code(view.problem.unwrap_or("gone"))),
        }
    }

    /// Keeps a new recipe and gives its id (S018-R26). Its number is above
    /// every one in the folder and in the pins, so it never takes the pin
    /// of one deleted.
    pub fn add(&self, name: &str, steps: &Steps, pin: bool) -> Result<(String, Listed), Refusal> {
        let name = clean(name)?;
        checked(steps)?;
        let _held = self.lock();
        fs::create_dir_all(self.folder()).map_err(failed)?;
        let mut pins = self.pins().map_err(failed)?;
        let last = self
            .ids()
            .map_err(failed)?
            .iter()
            .chain(&pins)
            .filter_map(|id| id.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        let id = (last + 1).to_string();
        let text = write(&workflow(&name, steps, ""));
        write_whole(&self.folder(), &format!("{id}.json"), &text).map_err(failed)?;
        if pin {
            pins.push(id.clone());
            self.save_pins(pins).map_err(failed)?;
        }
        Ok((id, self.listed().map_err(failed)?))
    }

    /// Gives a recipe another name, other steps, or both (S018-R29, R30).
    pub fn change(
        &self,
        id: &str,
        name: Option<&str>,
        steps: Option<&Steps>,
    ) -> Result<Listed, Refusal> {
        let name = name.map(clean).transpose()?;
        if let Some(steps) = steps {
            checked(steps)?;
        }
        let _held = self.lock();
        self.path(id)?;
        let kept = self.view(id, false);
        let Some(old) = kept.steps else {
            return Err(Refusal::code(kept.problem.unwrap_or("gone")));
        };
        let changed = workflow(&name.unwrap_or(kept.name), steps.unwrap_or(&old), "");
        write_whole(&self.folder(), &format!("{id}.json"), &write(&changed)).map_err(failed)?;
        self.listed().map_err(failed)
    }

    /// Pins a recipe after the others, or unpins it (S018-R29).
    pub fn pin(&self, id: &str, pin: bool) -> Result<Listed, Refusal> {
        let _held = self.lock();
        self.path(id)?;
        let mut pins = self.pins().map_err(failed)?;
        pins.retain(|pinned| pinned != id);
        if pin {
            pins.push(id.to_owned());
        }
        self.save_pins(pins).map_err(failed)?;
        self.listed().map_err(failed)
    }

    /// Puts the pinned recipes in this order (S018-R32). One not named
    /// keeps its pin, after the others.
    pub fn order(&self, ids: &[String]) -> Result<Listed, Refusal> {
        let _held = self.lock();
        let pins = self.pins().map_err(failed)?;
        let named = ids.iter().filter(|id| pins.contains(id));
        let rest = pins.iter().filter(|id| !ids.contains(id));
        self.save_pins(named.chain(rest).cloned().collect())
            .map_err(failed)?;
        self.listed().map_err(failed)
    }

    /// Deletes a recipe's own file and nothing else; its pin goes first
    /// (S018-R29).
    pub fn delete(&self, id: &str) -> Result<Listed, Refusal> {
        let _held = self.lock();
        let path = self.path(id)?;
        let pins = self.pins().map_err(failed)?;
        if pins.iter().any(|pinned| pinned == id) {
            let left = pins.into_iter().filter(|pinned| pinned != id).collect();
            self.save_pins(left).map_err(failed)?;
        }
        fs::remove_file(path).map_err(failed)?;
        self.listed().map_err(failed)
    }

    /// Where a recipe is, to show it in its folder (S018-R31).
    pub fn file(&self, id: &str) -> Result<PathBuf, Refusal> {
        self.path(id)
    }
}

#[cfg(test)]
mod tests {
    use mediapp_ffmpeg::{Crop, Trim};

    use super::*;
    use crate::quick_drop::test_support::temp_dir;

    fn store(name: &str) -> (Recipes, PathBuf) {
        let dir = temp_dir(name);
        (Recipes::new(dir.clone()), dir)
    }

    fn names(listed: &Listed) -> Vec<&str> {
        listed
            .recipes
            .iter()
            .map(|recipe| recipe.name.as_str())
            .collect()
    }

    fn speed(speed: f64) -> Steps {
        Steps {
            speed: Some(speed),
            ..Steps::default()
        }
    }

    #[test]
    fn s018_r26_saved_without_any_file() {
        let (recipes, dir) = store("s018-r26");
        recipes.list(Language::En).unwrap();
        let steps = Steps {
            takes: Some(InputKind::Video),
            trim: Some(Trim {
                start: 1.25,
                end: None,
            }),
            crop: Some(Crop {
                shape: "4:5".into(),
                x: 0.3,
                y: 0.5,
                width: 0.8,
                height: 1.0,
            }),
            speed: Some(2.0),
            mute: true,
            convert: examples(Language::En)[2].1.convert.clone(),
            join: None,
        };
        let (id, listed) = recipes.add("  My\nclip ", &steps, true).unwrap();
        assert_eq!(id, "5");
        assert_eq!(listed.pinned, ["1", "2", "3", "4", "5"]);
        let kept = listed.recipes.last().unwrap();
        assert_eq!(kept.name, "My clip");
        assert_eq!(kept.steps, Some(steps));
        assert_eq!(kept.tool, Some(Tool::Trim));
        assert_eq!(kept.suffix, "trim_crop_speed_2x_muted");
        // A workflow file of spec 003, stored again byte for byte.
        let text = fs::read_to_string(dir.join("recipes/5.json")).unwrap();
        assert_eq!(write(&read(&text).unwrap()), text);
        assert!(!text.contains(&*dir.to_string_lossy()));

        // A join keeps its seconds and quality, and no name of a result.
        let join = Steps {
            join: Some(0.07),
            convert: Some(Convert {
                format: "mp4".into(),
                quality: Quality::High,
                rate: None,
                side: None,
            }),
            ..Steps::default()
        };
        let (_, listed) = recipes.add("Frames", &join, false).unwrap();
        assert_eq!(listed.recipes.last().unwrap().steps, Some(join));
        assert_eq!(
            recipes.add(" \t", &speed(2.0), true).unwrap_err().code,
            "name"
        );
        assert_eq!(
            recipes.add("x", &speed(11.0), true).unwrap_err().code,
            "steps"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r27_kept_after_restart() {
        let (recipes, dir) = store("s018-r27");
        recipes.list(Language::En).unwrap();
        recipes.add("Slow", &speed(0.25), true).unwrap();
        let before = recipes
            .order(&["5".into(), "2".into(), "9".into()])
            .unwrap();
        assert_eq!(before.pinned, ["5", "2", "1", "3", "4"]);
        let after = Recipes::new(dir.clone()).list(Language::Es).unwrap();
        assert_eq!(after, before);
        let _ = fs::remove_dir_all(dir);
    }

    /// The documented files are what the app writes, byte for byte.
    #[test]
    fn s018_r27_documented_files_are_the_written_ones() {
        let document = include_str!("../../docs/formats/recipes.md").replace("\r\n", "\n");
        let mut examples = document
            .split("```json\n")
            .skip(1)
            .map(|part| part.split("```").next().unwrap());
        let example = examples.next().unwrap();
        let steps = steps_of(&read(example).unwrap()).unwrap();
        assert_eq!(steps.crop.as_ref().unwrap().shape, "1:1");
        assert_eq!(steps.speed, Some(2.0));
        assert_eq!(
            write(&workflow("Square clip, twice as fast", &steps, "")),
            example
        );

        let (recipes, dir) = store("s018-r27-documented");
        fs::create_dir_all(&dir).unwrap();
        recipes.save_pins(vec!["2".into(), "1".into()]).unwrap();
        let pins = fs::read_to_string(dir.join(PINS)).unwrap();
        assert_eq!(Some(pins.as_str()), examples.next());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r29_rename_change_pin_delete() {
        let (recipes, dir) = store("s018-r29");
        recipes.list(Language::En).unwrap();
        let listed = recipes.change("1", Some("Photos"), None).unwrap();
        assert_eq!(listed.recipes[0].name, "Photos");
        assert!(listed.recipes[0].steps.is_some());
        let listed = recipes.change("1", None, Some(&speed(3.0))).unwrap();
        assert_eq!(listed.recipes[0].name, "Photos");
        assert_eq!(listed.recipes[0].steps, Some(speed(3.0)));
        assert_eq!(recipes.pin("2", false).unwrap().pinned, ["1", "3", "4"]);
        assert_eq!(recipes.pin("2", true).unwrap().pinned, ["1", "3", "4", "2"]);
        let listed = recipes.delete("4").unwrap();
        assert_eq!(listed.pinned, ["1", "3", "2"]);
        assert_eq!(listed.recipes.len(), 3);
        // The number of one deleted last is not used while a pin has it.
        fs::remove_file(dir.join("recipes/3.json")).unwrap();
        let (id, listed) = recipes.add("New", &speed(2.0), false).unwrap();
        assert_eq!(id, "4");
        assert_eq!(listed.pinned, ["1", "2"]);

        // Nothing outside the folder can be named.
        fs::write(dir.join("other.json"), "{}").unwrap();
        for id in ["../other", "..\\other", "", ".", "C:other", "77"] {
            assert_eq!(recipes.delete(id).unwrap_err().code, "gone", "{id}");
        }
        assert!(dir.join("other.json").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r31_bad_newer_and_other_files_listed() {
        let (recipes, dir) = store("s018-r31");
        recipes.list(Language::En).unwrap();
        let folder = dir.join("recipes");
        let good = fs::read_to_string(folder.join("3.json")).unwrap();
        fs::write(folder.join("5.json"), "not json").unwrap();
        fs::write(
            folder.join("6.json"),
            good.replace("\"version\": 1", "\"version\": 2"),
        )
        .unwrap();
        // Another capability, and a setting this version does not know.
        fs::write(folder.join("7.json"), good.replace("media.edit", "video.x")).unwrap();
        fs::write(
            folder.join("8.json"),
            good.replace("\"quality\"", "\"sparkle\""),
        )
        .unwrap();
        fs::write(folder.join("mine.json"), &good).unwrap();
        fs::write(folder.join("note.txt"), "x").unwrap();
        recipes.pin("6", true).unwrap();
        let listed = recipes.list(Language::En).unwrap();
        let problems: Vec<_> = listed
            .recipes
            .iter()
            .map(|recipe| (recipe.id.as_str(), recipe.problem))
            .collect();
        assert_eq!(
            problems,
            [
                ("1", None),
                ("2", None),
                ("3", None),
                ("4", None),
                ("5", Some("cannot-read")),
                ("6", Some("newer")),
                ("7", Some("not-steps")),
                ("8", Some("not-steps")),
                ("mine", None),
            ]
        );
        // No tile for it, and it does not run; it can be found and deleted.
        assert_eq!(listed.pinned, ["1", "2", "3", "4"]);
        assert_eq!(recipes.to_run("6").unwrap_err().code, "newer");
        assert!(recipes.file("5").is_ok());
        assert_eq!(recipes.delete("5").unwrap().recipes.len(), 8);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r35_four_examples_once() {
        let (recipes, dir) = store("s018-r35");
        let listed = recipes.list(Language::Es).unwrap();
        assert_eq!(
            names(&listed),
            [
                "Imagen a WebP",
                "Vídeo a MP4",
                "Vídeo a GIF",
                "Velocidad 2x sin sonido"
            ]
        );
        assert_eq!(listed.pinned, ["1", "2", "3", "4"]);
        let takes: Vec<_> = listed
            .recipes
            .iter()
            .map(|recipe| recipe.steps.as_ref().unwrap().takes)
            .collect();
        assert_eq!(
            takes,
            [
                InputKind::Image,
                InputKind::Video,
                InputKind::Video,
                InputKind::Video
            ]
            .map(Some)
        );
        for id in ["1", "2", "3", "4"] {
            recipes.delete(id).unwrap();
        }
        // None comes back, in any language.
        let again = Recipes::new(dir.clone()).list(Language::En).unwrap();
        assert_eq!(again, Listed::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r35_stopped_half_way() {
        let (recipes, dir) = store("s018-r35-half");
        // The app ended while it wrote the examples.
        let new = dir.join(FOLDER_NEW);
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("1.json"), "half").unwrap();
        fs::write(new.join("9.json"), "old").unwrap();
        let listed = recipes.list(Language::En).unwrap();
        assert_eq!(listed.recipes.len(), 4);
        assert!(listed.recipes.iter().all(|recipe| recipe.problem.is_none()));
        assert!(!new.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r27_store_that_cannot_be_written_said() {
        let (recipes, dir) = store("s018-store");
        // A file where the folder should be.
        fs::write(dir.join(FOLDER), "x").unwrap();
        assert_eq!(recipes.list(Language::En).unwrap_err().code, "store");
        assert_eq!(
            recipes.add("x", &speed(2.0), true).unwrap_err().code,
            "store"
        );
        assert_eq!(fs::read_to_string(dir.join(FOLDER)).unwrap(), "x");
        // Pins of a newer version are never written over.
        let (recipes, newer) = store("s018-store-newer");
        recipes.list(Language::En).unwrap();
        let text = "{\"format\":\"mediapp-recipes\",\"version\":2,\"pinned\":[]}";
        fs::write(newer.join(PINS), text).unwrap();
        assert_eq!(recipes.pin("1", true).unwrap_err().code, "store");
        assert_eq!(fs::read_to_string(newer.join(PINS)).unwrap(), text);
        assert_eq!(recipes.list(Language::En).unwrap().recipes.len(), 4);
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(newer);
    }
}
