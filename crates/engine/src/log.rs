//! The engine's log on this computer: failed jobs and files that could not
//! be removed, one JSON line per entry (S003-R23, R24). Nothing of it leaves
//! the computer.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::queue::Failure;

/// The log's file name inside its folder.
pub const LOG_FILE: &str = "engine.log";
/// The earlier part of the log, kept when the log is full.
pub const OLD_LOG_FILE: &str = "engine.log.1";
/// The log file is started again before a write would take it past this, so
/// the two files stay under 2 MB together.
pub const LOG_LIMIT: u64 = 1_000_000;
/// An engine's text is cut at this many bytes.
pub const TEXT_LIMIT: usize = 64 * 1024;
/// What a secret value is replaced by.
pub const SECRET: &str = "<secret>";
/// Put after a text that was cut.
pub const CUT: &str = " [cut]";

/// One log per running app; entries are appended, so a second copy of the
/// app writing the same log loses nothing.
#[derive(Debug)]
pub struct Log {
    folder: PathBuf,
    writing: Mutex<()>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    time: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    capability: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    not_removed: Option<String>,
    text: String,
}

impl Log {
    /// A log in this folder, which is created when the first entry is
    /// written.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Log {
            folder: folder.into(),
            writing: Mutex::new(()),
        }
    }

    /// The log file.
    pub fn path(&self) -> PathBuf {
        self.folder.join(LOG_FILE)
    }

    /// Writes a failed job: the capability, the step, the file paths and the
    /// engine's own text, with every secret value replaced (S003-R23).
    pub fn failure(
        &self,
        failure: &Failure,
        files: &[PathBuf],
        secrets: &[String],
    ) -> io::Result<()> {
        self.write(Entry {
            time: now(),
            capability: Some(hide(&failure.capability, secrets)),
            step: Some(hide(&failure.step, secrets)),
            reason: Some(format!("{:?}", failure.reason)),
            files: listed(files, secrets),
            not_removed: None,
            text: cut(hide(&failure.text, secrets)),
        })
    }

    /// Writes a file of a job that could not be removed (S003-R24).
    pub fn not_removed(&self, path: &Path, text: &str, secrets: &[String]) -> io::Result<()> {
        self.write(Entry {
            time: now(),
            capability: None,
            step: None,
            reason: None,
            files: Vec::new(),
            not_removed: Some(shown(path, secrets)),
            text: cut(hide(text, secrets)),
        })
    }

    fn write(&self, entry: Entry) -> io::Result<()> {
        let mut line = serde_json::to_string(&entry).map_err(io::Error::other)?;
        line.push('\n');
        let _writing = self
            .writing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        fs::create_dir_all(&self.folder)?;
        let path = self.path();
        let size = fs::metadata(&path).map_or(0, |metadata| metadata.len());
        if size > 0 && size + line.len() as u64 > LOG_LIMIT {
            fs::rename(&path, self.folder.join(OLD_LOG_FILE))?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        file.write_all(line.as_bytes())
    }
}

/// Replaces every secret value in a text, longest first, so a secret that
/// contains another is never left partly visible.
fn hide(text: &str, secrets: &[String]) -> String {
    let mut secrets: Vec<&String> = secrets.iter().filter(|secret| !secret.is_empty()).collect();
    secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    secrets.into_iter().fold(text.to_owned(), |text, secret| {
        text.replace(secret.as_str(), SECRET)
    })
}

/// The file paths of an entry, up to [`TEXT_LIMIT`] bytes in all, then a
/// line saying how many more there were, so one entry never fills the log.
fn listed(files: &[PathBuf], secrets: &[String]) -> Vec<String> {
    let mut listed = Vec::new();
    let mut size = 0;
    for (index, path) in files.iter().enumerate() {
        let shown = shown(path, secrets);
        size += shown.len();
        if size > TEXT_LIMIT {
            listed.push(format!("... and {} more", files.len() - index));
            break;
        }
        listed.push(shown);
    }
    listed
}

fn shown(path: &Path, secrets: &[String]) -> String {
    hide(&path.to_string_lossy(), secrets)
}

/// Cuts a text at [`TEXT_LIMIT`] bytes, on a character boundary.
fn cut(mut text: String) -> String {
    if text.len() > TEXT_LIMIT {
        let mut end = TEXT_LIMIT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str(CUT);
    }
    text
}

/// The time now in UTC, as `2026-12-14T10:20:30.456Z`.
fn now() -> String {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = since.as_secs();
    let (year, month, day) = civil_date((seconds / 86_400) as i64);
    let time = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60,
        since.subsec_millis()
    )
}

/// The date of a day counted from 1970-01-01 (Howard Hinnant's algorithm).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s003_r23_secret_inside_another_is_hidden_whole() {
        let secrets = ["abc".to_owned(), "abcdef".to_owned()];
        assert_eq!(
            hide("token abcdef, key abc", &secrets),
            "token <secret>, key <secret>"
        );
    }

    #[test]
    fn s003_r23_long_file_list_stays_bounded() {
        let files: Vec<PathBuf> = (0..30_000)
            .map(|index| PathBuf::from(format!("C:/photos/holiday/picture-{index:05}.png")))
            .collect();
        let listed = listed(&files, &[]);
        let size: usize = listed.iter().map(String::len).sum();
        assert!(size <= TEXT_LIMIT + 64, "{size}");
        assert!(listed.last().unwrap().starts_with("... and "));
    }
}
