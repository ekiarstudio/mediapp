//! The user's kept choices (spec 002): theme, colour, language and the
//! window's place, in one `settings.json` in the app's local data folder.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The file's name inside the settings folder.
pub const FILE_NAME: &str = "settings.json";
/// When set, replaces the settings folder. The real-app tests use it so they
/// never touch the owner's own choices.
pub const DIR_OVERRIDE: &str = "MEDIAPP_CONFIG_DIR";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Colour {
    Violet,
    Orange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Es,
    En,
}

/// The window's normal place: the position in physical pixels of the whole
/// desktop, the outer size in scaled (logical) pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

/// Every choice is optional: absent means "nothing kept" (S002-R8, R12).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowPlace>,
}

/// The choices the interface may change (the window place is the core's).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choices {
    pub theme: Option<ThemeChoice>,
    pub colour: Option<Colour>,
    pub language: Option<Language>,
}

const VERSION: u64 = 1;

fn field<T: for<'de> Deserialize<'de>>(object: &Map<String, Value>, name: &str) -> Option<T> {
    object
        .get(name)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

impl Settings {
    /// Reads the file's text, each field on its own: a field that is
    /// missing, of the wrong type or an unknown value is "nothing kept" for
    /// that field alone (S002-R19).
    pub fn parse(text: &str) -> Settings {
        let Ok(Value::Object(object)) = serde_json::from_str::<Value>(text) else {
            return Settings::default();
        };
        let window = field::<WindowPlace>(&object, "window").filter(|place| {
            place.width.is_finite()
                && place.height.is_finite()
                && place.width > 0.0
                && place.height > 0.0
        });
        Settings {
            theme: field(&object, "theme"),
            colour: field(&object, "colour"),
            language: field(&object, "language"),
            window,
        }
    }

    /// Reads the settings file; a missing or unreadable file keeps nothing.
    pub fn load(dir: &Path) -> Settings {
        fs::read_to_string(dir.join(FILE_NAME))
            .map(|text| Settings::parse(&text))
            .unwrap_or_default()
    }

    /// Changes only the choices that are given.
    pub fn apply(&mut self, choices: &Choices) {
        if choices.theme.is_some() {
            self.theme = choices.theme;
        }
        if choices.colour.is_some() {
            self.colour = choices.colour;
        }
        if choices.language.is_some() {
            self.language = choices.language;
        }
    }

    /// Writes the whole object to a new file and renames it over the old
    /// one, so a crash never leaves half a file (S002-R20).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut object = serde_json::to_value(self).map_err(std::io::Error::other)?;
        if let Value::Object(map) = &mut object {
            map.insert("version".into(), VERSION.into());
        }
        let text = serde_json::to_string_pretty(&object).map_err(std::io::Error::other)?;
        write_whole(dir, FILE_NAME, &text)
    }
}

/// Writes a text file whole under another name, then gives it its own, so a
/// crash never leaves half a file (S002-R20, S018-R27).
pub fn write_whole(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let temporary = dir.join(format!("{name}.tmp"));
    {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&temporary, dir.join(name))
}

/// Applies the interface's choices to the shared settings and writes the
/// whole object while holding the lock, so a window save cannot interleave
/// (S002-R20).
pub fn save_choices(
    shared: &Mutex<Settings>,
    dir: &Path,
    choices: &Choices,
) -> std::io::Result<()> {
    let mut settings = shared
        .lock()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    settings.apply(choices);
    settings.save(dir)
}

/// Sets the window place in the shared settings and writes the whole
/// object, keeping the choices (S002-R20, R23).
pub fn save_window(
    shared: &Mutex<Settings>,
    dir: &Path,
    place: WindowPlace,
) -> std::io::Result<()> {
    let mut settings = shared
        .lock()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    settings.window = Some(place);
    settings.save(dir)
}

/// The settings folder: the override when it is set and not empty,
/// otherwise the app's local data folder for the current user (S002-R21),
/// never the roaming one.
pub fn settings_dir(override_dir: Option<std::ffi::OsString>, local_data_dir: PathBuf) -> PathBuf {
    match override_dir {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => local_data_dir,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mediapp-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const PLACE: WindowPlace = WindowPlace {
        x: 10,
        y: 20,
        width: 1000.0,
        height: 700.0,
        maximized: true,
    };

    #[test]
    fn s002_r19_each_choice_falls_back_alone() {
        let full = r#"{"version":1,"theme":"dark","colour":"orange","language":"es",
            "window":{"x":10,"y":20,"width":1000,"height":700,"maximized":true}}"#;
        assert_eq!(
            Settings::parse(full),
            Settings {
                theme: Some(ThemeChoice::Dark),
                colour: Some(Colour::Orange),
                language: Some(Language::Es),
                window: Some(PLACE),
            }
        );
        // Each damaged field falls back alone; the others are kept.
        let cases = [
            (
                r#"{"theme":"purple","colour":"orange"}"#,
                None,
                Some(Colour::Orange),
            ),
            (
                r#"{"theme":3,"colour":"orange"}"#,
                None,
                Some(Colour::Orange),
            ),
            (
                r#"{"theme":"light","colour":"green"}"#,
                Some(ThemeChoice::Light),
                None,
            ),
            (
                r#"{"theme":"light","colour":null}"#,
                Some(ThemeChoice::Light),
                None,
            ),
        ];
        for (text, theme, colour) in cases {
            let parsed = Settings::parse(text);
            assert_eq!((parsed.theme, parsed.colour), (theme, colour), "{text}");
        }
        let language = Settings::parse(r#"{"language":"fr","theme":"dark"}"#);
        assert_eq!(
            (language.language, language.theme),
            (None, Some(ThemeChoice::Dark))
        );
        for window in [
            r#"{"x":1,"y":1,"width":0,"height":600,"maximized":false}"#,
            r#"{"x":1,"y":1,"width":-5,"height":600,"maximized":false}"#,
            r#"{"x":1,"y":1,"width":800,"maximized":false}"#,
            r#""big""#,
        ] {
            let parsed = Settings::parse(&format!(r#"{{"theme":"dark","window":{window}}}"#));
            assert_eq!(
                (parsed.window, parsed.theme),
                (None, Some(ThemeChoice::Dark)),
                "{window}"
            );
        }
        // A file that is not JSON, or not an object, keeps nothing; so does
        // a missing file. An unknown version is read field by field.
        for text in ["", "{", "not json", "[1,2]", "\"dark\""] {
            assert_eq!(Settings::parse(text), Settings::default(), "{text}");
        }
        assert_eq!(Settings::load(&temp_dir("missing")), Settings::default());
        assert_eq!(
            Settings::parse(r#"{"version":99,"theme":"light"}"#).theme,
            Some(ThemeChoice::Light)
        );
    }

    #[test]
    fn s002_r20_save_replaces_file_whole() {
        let dir = temp_dir("save");
        fs::write(
            dir.join(FILE_NAME),
            "old content that is longer than the new one ............",
        )
        .unwrap();
        let settings = Settings {
            theme: Some(ThemeChoice::Light),
            ..Settings::default()
        };
        settings.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), settings);
        assert!(
            !dir.join(format!("{FILE_NAME}.tmp")).exists(),
            "the temporary file is renamed away"
        );
        let text = fs::read_to_string(dir.join(FILE_NAME)).unwrap();
        assert!(text.contains("\"version\": 1"), "{text}");
        // A folder that cannot be created returns an error, not a panic.
        let blocked = dir.join("a-file");
        fs::write(&blocked, "x").unwrap();
        assert!(settings.save(&blocked.join("inside")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn s002_r20_choice_and_window_saves_keep_each_other() {
        let dark = Choices {
            theme: Some(ThemeChoice::Dark),
            ..Choices::default()
        };
        let english = Choices {
            language: Some(Language::En),
            ..Choices::default()
        };
        let moved = WindowPlace { x: 0, ..PLACE };
        let expected = Settings {
            theme: Some(ThemeChoice::Dark),
            language: Some(Language::En),
            window: Some(moved),
            ..Settings::default()
        };
        // Both orders, through the file: what is on disk keeps every field.
        let dir = temp_dir("both-saves");
        let shared = Mutex::new(Settings::load(&dir));
        save_choices(&shared, &dir, &dark).unwrap();
        save_window(&shared, &dir, moved).unwrap();
        save_choices(&shared, &dir, &english).unwrap();
        assert_eq!(Settings::load(&dir), expected);
        fs::remove_dir_all(&dir).unwrap();

        let dir = temp_dir("both-saves-window-first");
        let shared = Mutex::new(Settings::load(&dir));
        save_window(&shared, &dir, PLACE).unwrap();
        save_choices(&shared, &dir, &dark).unwrap();
        save_choices(&shared, &dir, &english).unwrap();
        save_window(&shared, &dir, moved).unwrap();
        assert_eq!(Settings::load(&dir), expected);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn s002_r21_override_replaces_the_folder() {
        let local = PathBuf::from("local-data");
        assert_eq!(settings_dir(None, local.clone()), local);
        assert_eq!(settings_dir(Some("".into()), local.clone()), local);
        assert_eq!(
            settings_dir(Some("elsewhere".into()), local),
            PathBuf::from("elsewhere")
        );
    }
}
