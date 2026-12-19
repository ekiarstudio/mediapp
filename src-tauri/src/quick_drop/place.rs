//! The places files wait in (spec 018): Quick Drop, each tool, and a drop
//! on a pinned recipe. Each has its own files, reading and wait for the
//! engine, so stopping or clearing one never touches another (S018-R7, R33);
//! the readers, the batches and the question stay one for all.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Instant;

use mediapp_engine::workflow::UnavailableCode;
use mediapp_ffmpeg::{InputKind, Steps};
use serde::{Deserialize, Serialize};

use super::actions;
use super::cards::Outcome;
use super::reading::{FileState, WaitingFile, file_name};
use super::{QuickDrop, State, lossy_path};

/// The four tools (S018-R1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    Convert,
    Trim,
    Audio,
    Animate,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Convert, Tool::Trim, Tool::Audio, Tool::Animate];
}

/// Which place. Files are read in this order: a drop on a tile starts its
/// run as soon as they are read, so it goes first (S018-N2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceId {
    Tile(u64),
    Tool(Tool),
    QuickDrop,
}

/// A recipe as it was when files were dropped on it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToRun {
    pub name: String,
    pub steps: Steps,
}

/// One place's files and everything about reading them.
pub(crate) struct Place {
    /// Raised by Stop and Clear: answers and listings of an older one are
    /// dropped.
    pub(crate) generation: u64,
    pub(crate) revision: u64,
    pub(crate) files: Vec<WaitingFile>,
    pub(crate) keys: HashSet<OsString>,
    pub(crate) no_file_found: bool,
    /// Takes of this generation not yet listed (R16).
    pub(crate) listings: usize,
    pub(crate) reading_unavailable: Option<UnavailableCode>,
    /// True when the reason above comes from a program that stopped or did
    /// not start while reading: it stays until a file is read (R14).
    pub(crate) reading_failed: bool,
    /// Since when reading has waited for the engine.
    pub(crate) engine_wait_since: Option<Instant>,
    pub(crate) next_engine_ask: Instant,
    pub(crate) dirty: bool,
    pub(crate) last_notice: Option<Instant>,
    /// For a drop on a tile: what to run once every file is read.
    pub(crate) to_run: Option<ToRun>,
    /// True when the user picked the tile, not when files fell on it.
    pub(crate) picked: bool,
}

impl Place {
    pub(crate) fn new(to_run: Option<ToRun>) -> Place {
        Place {
            generation: 0,
            revision: 0,
            files: Vec::new(),
            keys: HashSet::new(),
            no_file_found: false,
            listings: 0,
            reading_unavailable: None,
            reading_failed: false,
            engine_wait_since: None,
            next_engine_ask: Instant::now(),
            dirty: false,
            last_notice: None,
            to_run,
            picked: false,
        }
    }

    /// True while any file is not read yet, or a take is still being listed:
    /// its files are not all there yet (R16).
    pub(crate) fn reading(&self) -> bool {
        self.listings > 0 || self.files.iter().any(|file| file.outcome().is_none())
    }

    /// How many files are being read now.
    pub(crate) fn being_read(&self) -> usize {
        self.files
            .iter()
            .filter(|file| matches!(file.state, FileState::Reading { .. }))
            .count()
    }

    /// Empties the place; nothing on disk is touched (R15, R19).
    pub(crate) fn empty(&mut self) {
        self.files.clear();
        self.keys.clear();
        self.no_file_found = false;
        self.changed();
    }

    /// Takes out the files that match.
    pub(crate) fn take_out(&mut self, out: impl Fn(&WaitingFile) -> bool) {
        let keys = &mut self.keys;
        let mut stopped = false;
        self.files.retain(|file| {
            if !out(file) {
                return true;
            }
            if let FileState::Reading { stop, .. } = &file.state {
                stop.stop();
            }
            keys.remove(&file.key);
            stopped = true;
            false
        });
        if stopped {
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.dirty = true;
    }

    /// Stops every file being read and takes every unread file out, with
    /// its key, and forgets the listings going on (R12).
    pub(crate) fn stop_unread(&mut self) {
        self.take_out(|file| file.outcome().is_none());
        self.generation += 1;
        self.listings = 0;
        self.reading_unavailable = None;
        self.reading_failed = false;
        self.engine_wait_since = None;
        self.dirty = true;
    }
}

/// A file of a tool, as the interface shows it (S018-R5, R8).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub id: u64,
    pub name: String,
    #[serde(serialize_with = "lossy_path")]
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<InputKind>,
    /// Why it cannot be used: `cannot-read` or `not-usable`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<&'static str>,
    /// The picture as shown: upright, with square pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// When the first picture is shown, from the file's start, in seconds.
    pub start: f64,
    /// From the first picture to the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// The frames a second the result would have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    pub sound: bool,
    /// A video whose picture moves: what Trim, Crop, Speed and Mute fit.
    pub moves: bool,
    /// The formats it can be made into (S005-R5).
    pub formats: Vec<&'static str>,
}

impl FileView {
    fn of(file: &WaitingFile) -> Option<FileView> {
        let outcome = file.outcome()?;
        let info = file.info.as_deref();
        let kind = match outcome {
            Outcome::Usable { kind, .. } => Some(*kind),
            _ => None,
        };
        let size = info.and_then(|info| info.shown_size());
        Some(FileView {
            id: file.id,
            name: file_name(&file.path),
            path: file.path.clone(),
            kind,
            problem: match outcome {
                Outcome::Usable { .. } => None,
                Outcome::CannotRead => Some("cannot-read"),
                Outcome::NotUsable => Some("not-usable"),
            },
            width: size.map(|size| size.0),
            height: size.map(|size| size.1),
            start: info.and_then(|info| info.start).unwrap_or(0.0),
            duration: info.and_then(mediapp_ffmpeg::length),
            rate: info.and_then(mediapp_ffmpeg::picture_rate),
            sound: info.is_some_and(|info| info.has_sound()),
            moves: info.is_some_and(mediapp_ffmpeg::moves),
            formats: info.map(mediapp_ffmpeg::formats).unwrap_or_default(),
        })
    }
}

/// A tool's files, as the interface shows them.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    pub tool: Tool,
    /// Raised whenever the files change; a run names it.
    pub revision: u64,
    pub read: usize,
    pub total: usize,
    pub reading: bool,
    pub no_file_found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_unavailable: Option<&'static str>,
    /// The files read, by name. With many, only once all are read.
    pub files: Vec<FileView>,
}

/// With more files than this, a tool's list waits until all are read, so
/// that it is not sent whole ten times a second.
const FEW: usize = 200;

impl Files {
    pub(crate) fn of(tool: Tool, place: &Place) -> Files {
        let reading = place.reading();
        let mut files: Vec<FileView> = if reading && place.files.len() > FEW {
            Vec::new()
        } else {
            place.files.iter().filter_map(FileView::of).collect()
        };
        files.sort_by(|one, other| actions::by_name(&one.path, &other.path));
        Files {
            tool,
            revision: place.revision,
            read: place
                .files
                .iter()
                .filter(|file| file.outcome().is_some())
                .count(),
            total: place.files.len(),
            reading,
            no_file_found: place.no_file_found,
            reading_unavailable: place.reading_unavailable.map(UnavailableCode::name),
            files,
        }
    }
}

impl State {
    /// Quick Drop's own waiting files; that place is always there.
    pub(crate) fn quick(&mut self) -> &mut Place {
        self.places
            .entry(PlaceId::QuickDrop)
            .or_insert_with(|| Place::new(None))
    }

    /// The place, if it is still there: a tile's goes away once run.
    pub(crate) fn place(&mut self, id: PlaceId) -> Option<&mut Place> {
        self.places.get_mut(&id)
    }

    /// A file of any place, by its id.
    pub(crate) fn file(&self, id: u64) -> Option<&WaitingFile> {
        self.places
            .values()
            .flat_map(|place| &place.files)
            .find(|file| file.id == id)
    }
}

impl QuickDrop {
    /// Takes one file out of a tool (S018-R5).
    pub fn remove_file(&self, tool: Tool, file: u64) {
        if let Some(place) = self.state().place(PlaceId::Tool(tool)) {
            place.take_out(|candidate| candidate.id == file);
        }
        self.wake();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use super::super::test_support::*;
    use super::super::{DragEvent, Notice};
    use super::*;

    fn files_of(h: &Harness, tool: Tool) -> Files {
        h.quick_drop
            .snapshot()
            .tools
            .into_iter()
            .find(|files| files.tool == tool)
            .unwrap()
    }

    fn read_in(h: &Harness, tool: Tool, total: usize) -> Files {
        wait_for(bound(10_000), "the tool's files read", || {
            let files = files_of(h, tool);
            (files.total == total && !files.reading).then_some(files)
        })
    }

    #[test]
    fn s018_r5_tool_files_read_and_taken_out() {
        let h = harness(config());
        let dir = temp_dir("s018-r5");
        let paths = files(&dir, &["clip10.mp4", "clip2.mp4", "text.txt", "a.png"]);
        h.quick_drop.take_to(PlaceId::Tool(Tool::Trim), paths);
        let read = read_in(&h, Tool::Trim, 4);
        // By name, as the interface needs to choose the sample.
        let names: Vec<&str> = read.files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["a.png", "clip2.mp4", "clip10.mp4", "text.txt"]);
        assert_eq!(read.files[0].kind, Some(InputKind::Image));
        assert!(read.files[1].moves && read.files[1].sound);
        assert_eq!(read.files[3].problem, Some("not-usable"));
        // A file is taken once, and one taken out can be added again.
        h.quick_drop
            .take_to(PlaceId::Tool(Tool::Trim), vec![dir.join("a.png")]);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(files_of(&h, Tool::Trim).total, 4);
        h.quick_drop.remove_file(Tool::Trim, read.files[0].id);
        assert_eq!(files_of(&h, Tool::Trim).total, 3);
        h.quick_drop
            .take_to(PlaceId::Tool(Tool::Trim), vec![dir.join("a.png")]);
        read_in(&h, Tool::Trim, 4);
        assert!(
            h.all(|notice| matches!(notice, Notice::Files(_)).then_some(()))
                .len()
                > 1
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r7_places_do_not_touch_each_other() {
        let h = harness(config());
        h.probe.slow_ms.store(400, Ordering::SeqCst);
        let dir = temp_dir("s018-r7");
        let paths = files(&dir, &["slow1.mp4", "slow2.mp4"]);
        h.quick_drop
            .take_to(PlaceId::Tool(Tool::Convert), paths.clone());
        h.quick_drop
            .take_to(PlaceId::Tool(Tool::Audio), paths.clone());
        h.quick_drop.drag(DragEvent::Drop(paths));
        wait_for(bound(3_000), "every place filled", || {
            let snapshot = h.quick_drop.snapshot();
            (snapshot.waiting.total == 2
                && snapshot
                    .tools
                    .iter()
                    .filter(|files| files.total == 2)
                    .count()
                    == 2)
                .then_some(())
        });
        // Clearing two places does not stop the reading of the third.
        h.quick_drop.clear_waiting();
        h.quick_drop.clear_place(PlaceId::Tool(Tool::Audio));
        let read = read_in(&h, Tool::Convert, 2);
        assert!(read.files.iter().all(|file| file.problem.is_none()));
        assert_eq!(h.quick_drop.snapshot().waiting.total, 0);
        assert_eq!(files_of(&h, Tool::Audio).total, 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
