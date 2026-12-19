//! Running steps: a tool on its files (S018-R21 to R25), and a pinned
//! recipe on the files dropped on it or waiting on Quick Drop (R33, R34,
//! R36). Both submit one workflow for every file all the steps fit, the
//! same way a card does.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mediapp_engine::workflow::{Catalog, Literal, Number};
use mediapp_engine::{OutputRequest, StepContext, StepRun, Stop, Value, proposed_name};
use mediapp_ffmpeg::{EDIT, Fit, InputKind, JOIN, STILL, Steps};
use serde::{Deserialize, Serialize};

use super::batches::{Label, NotRun};
use super::cards::Outcome;
use super::place::{Place, PlaceId, ToRun, Tool};
use super::reading::{WaitingFile, file_name};
use super::{Drag, Notice, QuickDrop, Refusal, State, Take, actions};
use crate::recipes;

/// How long the page has to say where a drop fell before its files go to
/// Quick Drop (S018-R33).
pub(crate) const DROP_WAIT: Duration = Duration::from_secs(1);

/// The shortest time between two positions of a drag.
const POSITION_EVERY: Duration = Duration::from_millis(33);

/// Files dropped, until the page says where.
pub(crate) struct Held {
    number: u64,
    paths: Vec<PathBuf>,
    pub(crate) since: Instant,
}

/// Where the page found a drop fell.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DropPlace {
    QuickDrop,
    Tool(Tool),
    /// A pinned recipe, by its id.
    Recipe(String),
}

/// What is known of one file of a tool for the steps asked about.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileNote {
    pub id: u64,
    /// Why the steps do not run on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    /// It ends before the end of the Trim (R24).
    pub ends_early: bool,
}

/// What running the steps would do (R21).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub revision: u64,
    /// How many files it would run on.
    pub runs: usize,
    /// Only the files there is something to say about.
    pub files: Vec<FileNote>,
    /// The name of the sample's result, or of the join's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The duration of the sample's result in seconds (R15).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// The name proposed for a join, without its extension (R20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_name: Option<String>,
    /// The engine's reason when it cannot run now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<&'static str>,
}

/// What the steps do with each file, or why they do not run on it. One
/// image alone is nothing to join (R20).
fn sort_out(files: &[WaitingFile], steps: &Steps) -> Vec<Result<Fit, &'static str>> {
    let mut found: Vec<Result<Fit, &'static str>> = files
        .iter()
        .map(|file| match (file.outcome(), &file.info) {
            (Some(Outcome::Usable { .. }), Some(info)) => {
                steps.fit(info, &file.path).map_err(|misfit| misfit.name())
            }
            (Some(Outcome::NotUsable), _) => Err("not-usable"),
            _ => Err("cannot-read"),
        })
        .collect();
    if steps.join.is_some() && found.iter().filter(|fit| fit.is_ok()).count() < 2 {
        for fit in &mut found {
            if fit.is_ok() {
                *fit = Err("one-image");
            }
        }
    }
    found
}

/// The paths of the files that fit.
fn fitting(files: &[WaitingFile], fits: &[Result<Fit, &'static str>]) -> Vec<PathBuf> {
    files
        .iter()
        .zip(fits)
        .filter(|(_, fit)| fit.is_ok())
        .map(|(file, _)| file.path.clone())
        .collect()
}

/// The name of the first image a join takes, which names its result (R36).
fn first_name(sources: &[PathBuf]) -> Option<String> {
    sources
        .iter()
        .min_by(|one, other| actions::by_name(one, other))
        .and_then(|first| first.file_stem())
        .map(|stem| stem.to_string_lossy().into_owned())
}

fn ends_early(files: &[WaitingFile], fits: &[Result<Fit, &'static str>]) -> Vec<String> {
    files
        .iter()
        .zip(fits)
        .filter(|(_, fit)| fit.as_ref().is_ok_and(|fit| fit.ends_early))
        .map(|(file, _)| file_name(&file.path))
        .collect()
}

fn capability(steps: &Steps) -> &'static str {
    if steps.join.is_some() { JOIN } else { EDIT }
}

fn steps_refused(text: String) -> Refusal {
    Refusal {
        code: "steps".into(),
        text: Some(text),
    }
}

impl QuickDrop {
    fn engine_reason(&self, steps: &Steps) -> Option<&'static str> {
        self.queue
            .registry()
            .available(capability(steps))
            .err()
            .map(|unavailable| unavailable.code.name())
    }

    /// What running a tool's steps would do (S018-R21, R22, R24, R25).
    pub fn check(
        &self,
        tool: Tool,
        steps: &Steps,
        sample: Option<u64>,
        name: Option<&str>,
    ) -> Result<Check, Refusal> {
        steps.check().map_err(steps_refused)?;
        let unavailable = self.engine_reason(steps);
        let mut state = self.state();
        let Some(place) = state.place(PlaceId::Tool(tool)) else {
            return Err(Refusal::code("changed"));
        };
        let read = || place.files.iter().filter(|file| file.outcome().is_some());
        let fits = sort_out(&place.files, steps);
        let notes = place
            .files
            .iter()
            .zip(&fits)
            .filter(|(file, _)| file.outcome().is_some())
            .filter_map(|(file, fit)| {
                let note = FileNote {
                    id: file.id,
                    reason: fit.as_ref().err().copied(),
                    ends_early: fit.as_ref().is_ok_and(|fit| fit.ends_early),
                };
                (note.reason.is_some() || note.ends_early).then_some(note)
            })
            .collect();
        let sources = fitting(&place.files, &fits);
        let mut check = Check {
            revision: place.revision,
            runs: if steps.join.is_some() {
                sources.len().min(1)
            } else {
                sources.len()
            },
            files: notes,
            unavailable,
            ..Check::default()
        };
        if let Some(seconds) = steps.join {
            let mut images = sources;
            actions::sort_to_join(&mut images);
            check.suggested_name = first_name(&images);
            let named = name.or(check.suggested_name.as_deref());
            let format = steps.convert.as_ref().map_or("gif", |to| &to.format);
            check.name = images.first().zip(named).and_then(|(first, named)| {
                proposed_name(first, &OutputRequest::new(format).named(named))
            });
            check.duration = (!images.is_empty())
                .then(|| images.len() as f64 * (seconds * 100.0).round() / 100.0);
        } else if let Some(at) = sample.and_then(|id| place.files.iter().position(|f| f.id == id))
            && let Ok(fit) = &fits[at]
        {
            let request = OutputRequest::new(&fit.format);
            let suffix = steps.suffix();
            check.name = proposed_name(&place.files[at].path, &request.suffix(&suffix));
            check.duration = fit.duration;
        }
        debug_assert!(read().count() <= place.files.len());
        Ok(check)
    }

    /// Runs a tool's steps on every file they fit, as one batch; its files
    /// stay (S018-R22). Refused as a pick is (S010-R19 to R21).
    pub fn run_tool(
        &self,
        tool: Tool,
        steps: &Steps,
        revision: u64,
        name: Option<&str>,
    ) -> Result<u64, Refusal> {
        steps.check().map_err(steps_refused)?;
        if let Some(code) = self.engine_reason(steps) {
            return Err(Refusal::code(code));
        }
        let mut guard = self.state();
        let state = &mut *guard;
        let Some(place) = state.place(PlaceId::Tool(tool)) else {
            return Err(Refusal::code("changed"));
        };
        if place.reading() {
            return Err(Refusal::code("reading"));
        }
        if revision != place.revision {
            return Err(Refusal::code("changed"));
        }
        let fits = sort_out(&place.files, steps);
        let sources = fitting(&place.files, &fits);
        let label = Label {
            action: "steps",
            steps: Some(steps.clone()),
            ends_early: ends_early(&place.files, &fits),
            ..Label::default()
        };
        let id = self.start_steps(state, steps, sources, name, label)?;
        self.flush_outbox(state);
        drop(guard);
        self.wake();
        Ok(id)
    }

    fn start_steps(
        &self,
        state: &mut State,
        steps: &Steps,
        sources: Vec<PathBuf>,
        name: Option<&str>,
        label: Label,
    ) -> Result<u64, Refusal> {
        if sources.is_empty() {
            return Err(Refusal::code("nothing-fits"));
        }
        let named = name
            .map(str::to_owned)
            .or_else(|| first_name(&sources))
            .unwrap_or_default();
        let workflow = recipes::workflow("Steps", steps, &named);
        self.start_batch(state, &workflow, sources, label)
    }

    /// Runs a recipe on the waiting files it fits and takes those out
    /// (S018-R34). With none waiting it opens the picker, and the files
    /// chosen are run as if dropped on the tile.
    pub fn run_recipe(self: &Arc<Self>, recipe: ToRun, revision: u64) -> Result<(), Refusal> {
        let mut guard = self.state();
        let state = &mut *guard;
        let place = state.quick();
        if place.reading() {
            return Err(Refusal::code("reading"));
        }
        if place.files.is_empty() {
            drop(guard);
            let weak = Arc::downgrade(self);
            self.parts.pickers.files(Box::new(move |chosen| {
                if let (Some(quick_drop), Some(paths)) = (weak.upgrade(), chosen) {
                    quick_drop.take_for(recipe, paths, true);
                }
            }));
            return Ok(());
        }
        if revision != place.revision {
            return Err(Refusal::code("changed"));
        }
        if let Some(code) = self.engine_reason(&recipe.steps) {
            return Err(Refusal::code(code));
        }
        let fits = sort_out(&place.files, &recipe.steps);
        let sources = fitting(&place.files, &fits);
        let label = Label {
            action: "recipe",
            recipe: Some(recipe.name),
            ends_early: ends_early(&place.files, &fits),
            steps: Some(recipe.steps.clone()),
            picked: true,
            ..Label::default()
        };
        self.start_steps(state, &recipe.steps, sources.clone(), None, label)?;
        state.quick().take_out(|file| sources.contains(&file.path));
        self.flush_outbox(state);
        drop(guard);
        self.wake();
        Ok(())
    }

    /// Takes files for a recipe, to run it at once when they are read
    /// (S018-R33). Quick Drop's waiting files stay as they are.
    /// `picked` when the user picked the tile and chose the files.
    pub fn take_for(&self, recipe: ToRun, paths: Vec<PathBuf>, picked: bool) {
        if paths.is_empty() {
            return;
        }
        let place = {
            let mut state = self.state();
            state.next_tile += 1;
            let id = PlaceId::Tile(state.next_tile);
            let mut place = Place::new(Some(recipe));
            place.picked = picked;
            // Already being listed: an empty place would end at once.
            place.listings = 1;
            state.places.insert(id, place);
            id
        };
        let _ = self.takes.send(Take {
            place,
            generation: 0,
            paths,
        });
        self.wake();
    }

    /// Runs the recipe of every tile's place whose files are read, or says
    /// why nothing ran; the place goes away.
    pub(crate) fn run_tiles(&self, state: &mut State) {
        let ready: Vec<PlaceId> = state
            .places
            .iter()
            .filter(|(_, place)| {
                place.to_run.is_some() && (!place.reading() || place.reading_unavailable.is_some())
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ready {
            let Some(mut place) = state.places.remove(&id) else {
                continue;
            };
            let Some(recipe) = place.to_run.take() else {
                continue;
            };
            let reading = place.reading_unavailable.map(|code| code.name());
            let stopped = reading.or_else(|| self.engine_reason(&recipe.steps));
            place.stop_unread();
            let fits = sort_out(&place.files, &recipe.steps);
            let mut label = Label {
                action: "recipe",
                recipe: Some(recipe.name),
                steps: Some(recipe.steps.clone()),
                picked: place.picked,
                ends_early: ends_early(&place.files, &fits),
                not_run: place
                    .files
                    .iter()
                    .zip(&fits)
                    .filter_map(|(file, fit)| {
                        Some(NotRun {
                            name: file_name(&file.path),
                            path: file.path.clone(),
                            reason: fit.as_ref().err().copied()?,
                        })
                    })
                    .collect(),
                stopped: None,
            };
            let sources = fitting(&place.files, &fits);
            let refused = if let Some(code) = stopped {
                label.not_run.clear();
                Some(code.to_owned())
            } else if place.files.is_empty() {
                Some("no-file".to_owned())
            } else {
                self.start_steps(state, &recipe.steps, sources, None, label.clone())
                    .err()
                    .map(|refusal| refusal.code)
            };
            if let Some(code) = refused {
                label.ends_early.clear();
                label.stopped = Some(code);
                self.nothing_ran(state, label);
            }
        }
        self.flush_outbox(state);
    }

    /// Where a drag is over the window, in its pixels, so that the page can
    /// mark what is under it.
    pub fn drag_at(&self, x: f64, y: f64) {
        let now = Instant::now();
        let mut state = self.state();
        let due = state
            .last_position
            .is_none_or(|at| now.duration_since(at) >= POSITION_EVERY);
        if state.entered && due {
            state.last_position = Some(now);
            self.send(Notice::DragAt { x, y });
        }
    }

    /// Files dropped at a place of the window. The page is asked what is
    /// there; its answer is [`QuickDrop::drop_take`]. Refused while a
    /// question is open, as any drop (S010-R5).
    pub fn drop_at(&self, paths: Vec<PathBuf>, x: f64, y: f64) {
        let mut state = self.state();
        if paths.is_empty() || self.question_open(&state) {
            drop(state);
            self.drag(super::DragEvent::Drop(paths));
            return;
        }
        state.entered = false;
        state.next_drop += 1;
        let number = state.next_drop;
        let before = state.held.replace(Held {
            number,
            paths,
            since: Instant::now(),
        });
        // First what was dropped: the page looks for what is there before the
        // drop changes what it shows.
        self.send(Notice::Dropped { number, x, y });
        self.send(Notice::Drag(Drag::Drop));
        drop(state);
        // An earlier drop the page never answered is not lost.
        if let Some(held) = before {
            self.take(held.paths);
        }
        self.wake();
    }

    /// The page's answer to a drop. False when it came too late: the files
    /// went to Quick Drop. `recipe` is the one named, read by the caller;
    /// without it the files go to Quick Drop too.
    pub fn drop_take(&self, number: u64, place: DropPlace, recipe: Option<ToRun>) -> bool {
        let held = {
            let mut state = self.state();
            match &state.held {
                Some(held) if held.number == number => state.held.take(),
                _ => None,
            }
        };
        let Some(held) = held else {
            return false;
        };
        match (place, recipe) {
            (DropPlace::Tool(tool), _) => self.take_to(PlaceId::Tool(tool), held.paths),
            (DropPlace::Recipe(_), Some(recipe)) => self.take_for(recipe, held.paths, false),
            _ => self.take(held.paths),
        }
        true
    }

    /// The files of a drop the page has not answered in time.
    pub(crate) fn overdue_drop(&self, state: &mut State, now: Instant) -> Option<Vec<PathBuf>> {
        let since = state.held.as_ref()?.since;
        (now.saturating_duration_since(since) >= DROP_WAIT)
            .then(|| state.held.take().map(|held| held.paths))
            .flatten()
    }

    /// A usable file of a place, for the sample's server (S018-R8).
    pub fn sample(&self, id: u64) -> Option<PathBuf> {
        let state = self.state();
        let file = state.file(id)?;
        file.info.as_ref()?;
        Some(file.path.clone())
    }

    /// The picture of a tool's file at a moment, as a JPEG in base64
    /// (S018-R10). One runs at a time for each tool: a newer one stops it,
    /// and it answers `stale`.
    pub fn still(&self, tool: Tool, file: u64, at: f64) -> Result<String, Refusal> {
        let (cx, stop) = StepContext::outside_queue();
        let path = {
            let mut state = self.state();
            let path = state
                .file(file)
                .filter(|file| file.info.is_some())
                .map(|file| file.path.clone())
                .ok_or_else(|| Refusal::code("changed"))?;
            if let Some(older) = state.stills.insert(tool, stop) {
                older.stop();
            }
            path
        };
        let registry = self.queue.registry();
        registry
            .available(STILL)
            .map_err(|unavailable| Refusal::code(unavailable.code.name()))?;
        let engine = registry
            .engine(STILL)
            .cloned()
            .ok_or_else(|| Refusal::code("no-engine"))?;
        let at = Number::from_f64(at.max(0.0)).unwrap_or_else(|| 0.into());
        let step = StepRun {
            step: "still".into(),
            capability: STILL.into(),
            inputs: BTreeMap::from([("file".to_owned(), Value::File(path.clone()))]),
            settings: BTreeMap::from([("at".to_owned(), Literal::Number(at))]),
            source: Some(path),
            destination: None,
            is_final: false,
        };
        let answer = engine.run(&step, &cx);
        if cx.cancelled() {
            return Err(Refusal::code("stale"));
        }
        match answer.map(|mut outputs| outputs.remove("picture")) {
            Ok(Some(Value::Text(picture))) => Ok(picture),
            Ok(_) => Err(Refusal::code("cannot-read")),
            Err(error) => Err(Refusal {
                code: super::batches::reason_code(error.reason).into(),
                text: Some(error.to_string()),
            }),
        }
    }
}

/// The still of each tool running now.
pub(crate) type Stills = BTreeMap<Tool, Stop>;

/// The tool a recipe's steps belong to (S018-R30).
pub fn tool_of(steps: &Steps) -> Tool {
    let animates = steps.convert.as_ref().is_some_and(|convert| {
        matches!(convert.format.as_str(), "gif" | "webp") && steps.takes != Some(InputKind::Image)
    });
    if steps.trim.is_some() || steps.crop.is_some() {
        Tool::Trim
    } else if steps.speed.is_some() || steps.mute {
        Tool::Audio
    } else if steps.join.is_some() || animates {
        Tool::Animate
    } else {
        Tool::Convert
    }
}

#[cfg(test)]
mod tests {
    use mediapp_engine::workflow::UnavailableCode;
    use mediapp_ffmpeg::Convert;

    use super::super::DragEvent;
    use super::super::test_support::*;
    use super::*;

    fn to(format: &str) -> Steps {
        Steps {
            convert: Some(Convert {
                format: format.into(),
                quality: Default::default(),
                rate: None,
                side: None,
            }),
            ..Steps::default()
        }
    }

    fn recipe(name: &str, steps: Steps) -> ToRun {
        ToRun {
            name: name.into(),
            steps,
        }
    }

    /// A tool's files once all are read.
    fn fill(h: &Harness, tool: Tool, paths: &[PathBuf]) -> super::super::place::Files {
        h.quick_drop.take_to(PlaceId::Tool(tool), paths.to_vec());
        wait_for(bound(10_000), "the tool's files read", || {
            h.quick_drop
                .snapshot()
                .tools
                .into_iter()
                .find(|files| files.tool == tool && !files.reading && files.total > 0)
        })
    }

    fn only_batch(h: &Harness) -> super::super::BatchView {
        wait_for(bound(10_000), "the batch ending", || {
            let batches = h.quick_drop.snapshot().batches;
            batches
                .into_iter()
                .next_back()
                .filter(|batch| batch.summary.is_some())
        })
    }

    #[test]
    fn s018_r21_name_before_running_is_the_result() {
        let h = harness(config());
        let dir = temp_dir("s018-r21");
        let paths = files(&dir, &["a.mp4", "b.mp4", "c.png", "text.txt"]);
        let filled = fill(&h, Tool::Audio, &paths);
        let steps = Steps {
            speed: Some(1.5),
            mute: true,
            ..Steps::default()
        };
        let sample = filled.files[0].id;
        let check = h
            .quick_drop
            .check(Tool::Audio, &steps, Some(sample), None)
            .unwrap();
        assert_eq!(check.name.as_deref(), Some("a_speed_1.5x_muted.mp4"));
        assert_eq!(check.runs, 2);
        let reasons: Vec<_> = check.files.iter().map(|note| note.reason).collect();
        assert_eq!(reasons, [Some("wrong-kind"), Some("not-usable")]);

        let id = h
            .quick_drop
            .run_tool(Tool::Audio, &steps, check.revision, None)
            .unwrap();
        let ended = h.batch_ended(id);
        assert_eq!(ended.label.action, "steps");
        assert_eq!(ended.label.steps, Some(steps.clone()));
        assert_eq!(
            ended.slots[0].result_name.as_deref(),
            Some("a_speed_1.5x_muted.mp4")
        );
        // The files stay, and the same steps run again (R22), under the name
        // that is free now.
        let now = h
            .quick_drop
            .check(Tool::Audio, &steps, Some(sample), None)
            .unwrap();
        assert_eq!(now.name.as_deref(), Some("a_speed_1.5x_muted (2).mp4"));
        let again = h
            .quick_drop
            .run_tool(Tool::Audio, &steps, check.revision, None)
            .unwrap();
        assert_eq!(
            h.batch_ended(again).slots[0].result_name.as_deref(),
            Some("a_speed_1.5x_muted (2).mp4")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r22_run_refused_as_a_pick_is() {
        let h = harness(config());
        let dir = temp_dir("s018-r22");
        let paths = files(&dir, &["a.png"]);
        let filled = fill(&h, Tool::Convert, &paths);
        let run = |steps: &Steps, revision| {
            h.quick_drop
                .run_tool(Tool::Convert, steps, revision, None)
                .map_err(|refusal| refusal.code)
        };
        assert_eq!(run(&to("mp4"), filled.revision), Err("nothing-fits".into()));
        assert_eq!(run(&to("webp"), filled.revision + 1), Err("changed".into()));
        assert_eq!(run(&Steps::default(), filled.revision), Err("steps".into()));
        h.convert.set_available(Some(UnavailableCode::Missing));
        assert_eq!(run(&to("webp"), filled.revision), Err("missing".into()));
        assert!(h.quick_drop.snapshot().batches.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r20_one_image_is_nothing_to_join() {
        let h = harness(config());
        let dir = temp_dir("s018-r20");
        let mut steps = to("gif");
        steps.join = Some(0.2);
        let filled = fill(
            &h,
            Tool::Animate,
            &files(&dir, &["photo10.png", "clip.mp4"]),
        );
        let check = |sample| {
            h.quick_drop
                .check(Tool::Animate, &steps, Some(sample), None)
                .unwrap()
        };
        let alone = check(filled.files[0].id);
        assert_eq!(alone.runs, 0);
        let mut reasons: Vec<_> = alone.files.iter().filter_map(|note| note.reason).collect();
        reasons.sort_unstable();
        assert_eq!(reasons, ["one-image", "wrong-kind"]);
        let more = files(&dir, &["photo2.png"]);
        h.quick_drop.take_to(PlaceId::Tool(Tool::Animate), more);
        let both = wait_for(bound(5_000), "two images", || {
            let check = check(filled.files[0].id);
            (check.runs == 1).then_some(check)
        });
        assert_eq!(both.suggested_name.as_deref(), Some("photo2"));
        assert_eq!(both.name.as_deref(), Some("photo2.gif"));
        assert_eq!(both.duration, Some(0.4));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r33_drop_on_a_tile_runs_at_once() {
        let h = harness(config());
        let dir = temp_dir("s018-r33");
        let waiting = files(&dir, &["w.png"]);
        h.take_and_read(&waiting);
        let mut images = to("webp");
        images.takes = Some(InputKind::Image);
        let dropped = files(&dir, &["a.png", "b.mp4", "text.txt"]);
        h.quick_drop.drag(DragEvent::Enter(dropped.clone()));
        h.quick_drop.drop_at(dropped, 10.0, 20.0);
        let number = h
            .all(|notice| match notice {
                Notice::Dropped { number, x, y } if (*x, *y) == (10.0, 20.0) => Some(*number),
                _ => None,
            })
            .pop()
            .expect("the page is asked");
        assert!(h.quick_drop.drop_take(
            number,
            DropPlace::Recipe("1".into()),
            Some(recipe("Photos", images)),
        ));
        let batch = only_batch(&h);
        assert_eq!(batch.label.recipe.as_deref(), Some("Photos"));
        assert_eq!(batch.slots.len(), 1);
        assert_eq!(batch.slots[0].result_name.as_deref(), Some("a.webp"));
        let left: Vec<_> = batch
            .label
            .not_run
            .iter()
            .map(|file| (file.name.as_str(), file.reason))
            .collect();
        assert_eq!(left, [("b.mp4", "wrong-kind"), ("text.txt", "not-usable")]);
        // The waiting files stay, and a second answer finds nothing.
        assert_eq!(h.quick_drop.snapshot().waiting.total, 1);
        assert!(!h.quick_drop.drop_take(number, DropPlace::QuickDrop, None));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r33_unanswered_drop_goes_to_quick_drop() {
        let h = harness(config());
        let dir = temp_dir("s018-r33-late");
        let paths = files(&dir, &["a.mp4", "b.mp4"]);
        // Another drop arrives before the first is answered, then nothing.
        h.quick_drop.drop_at(vec![paths[0].clone()], 1.0, 1.0);
        h.quick_drop.drop_at(vec![paths[1].clone()], 2.0, 2.0);
        assert_eq!(h.read_all(2).total, 2);
        // A question open refuses the drop, as any.
        h.close_open
            .store(true, std::sync::atomic::Ordering::SeqCst);
        h.quick_drop.drop_at(files(&dir, &["c.mp4"]), 3.0, 3.0);
        std::thread::sleep(DROP_WAIT + Duration::from_millis(300));
        assert_eq!(h.quick_drop.snapshot().waiting.total, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r6_drop_goes_to_the_tool_on_screen() {
        let h = harness(config());
        let dir = temp_dir("s018-r6");
        h.quick_drop.drop_at(files(&dir, &["a.mp4"]), 1.0, 1.0);
        assert!(h.quick_drop.drop_take(1, DropPlace::Tool(Tool::Trim), None));
        wait_for(bound(5_000), "the tool has the file", || {
            let snapshot = h.quick_drop.snapshot();
            (snapshot.tools[1].total == 1 && snapshot.waiting.total == 0).then_some(())
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r33_clear_elsewhere_does_not_stop_it() {
        let h = harness(config());
        let dir = temp_dir("s018-r33-clear");
        let paths = files(&dir, &["slow.mp4"]);
        h.quick_drop
            .take_for(recipe("Films", to("webm")), paths, false);
        std::thread::sleep(Duration::from_millis(50));
        h.quick_drop.clear_waiting();
        h.quick_drop.stop_reading();
        assert_eq!(only_batch(&h).summary.unwrap().done, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r33_nothing_fits_or_no_engine_said() {
        let h = harness(config());
        let dir = temp_dir("s018-r33-none");
        let paths = files(&dir, &["a.png"]);
        h.quick_drop
            .take_for(recipe("Films", to("mp4")), paths.clone(), false);
        let batch = only_batch(&h);
        assert_eq!(batch.total, 0);
        assert_eq!(batch.label.stopped.as_deref(), Some("nothing-fits"));
        assert_eq!(batch.label.not_run[0].reason, "format");
        // An empty folder.
        let empty = dir.join("empty");
        std::fs::create_dir(&empty).unwrap();
        h.quick_drop
            .take_for(recipe("Films", to("mp4")), vec![empty], false);
        wait_for(bound(5_000), "no file said", || {
            let batches = h.quick_drop.snapshot().batches;
            (batches.last()?.label.stopped.as_deref() == Some("no-file")).then_some(())
        });
        for (at, set) in [
            |h: &Harness| h.convert.set_available(Some(UnavailableCode::Missing)),
            |h: &Harness| h.probe.set_available(Some(UnavailableCode::Missing)),
        ]
        .iter()
        .enumerate()
        {
            set(&h);
            h.quick_drop
                .take_for(recipe("Photos", to("webp")), paths.clone(), false);
            wait_for(bound(5_000), "the engine's reason", || {
                let batches = h.quick_drop.snapshot().batches;
                let last = batches.last()?;
                (batches.len() == 3 + at && last.label.stopped.as_deref() == Some("missing"))
                    .then_some(())
            });
        }
        // They are cleared as any batch that has ended (R23).
        assert_eq!(h.quick_drop.clear_ended().len(), 4);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r34_pick_with_and_without_waiting_files() {
        let h = harness(config());
        let dir = temp_dir("s018-r34");
        let paths = files(&dir, &["a.png", "b.mp4", "c.png"]);
        // None waiting: the picker, and the files chosen run at once.
        h.pickers
            .files
            .lock()
            .unwrap()
            .push_back(Some(vec![paths[0].clone()]));
        let mut images = to("webp");
        images.takes = Some(InputKind::Image);
        let photos = recipe("Photos", images);
        h.quick_drop.run_recipe(photos.clone(), 0).unwrap();
        let chosen = only_batch(&h);
        assert_eq!(chosen.slots.len(), 1);
        // Picked, so it gets the focus (S010-R37).
        assert!(chosen.label.picked);

        let waiting = h.take_and_read(&paths);
        h.quick_drop
            .run_recipe(photos.clone(), waiting.revision)
            .unwrap();
        let snapshot = h.quick_drop.snapshot();
        assert_eq!(snapshot.batches.last().unwrap().total, 2);
        assert!(snapshot.batches.last().unwrap().label.picked);
        // Only the files it ran on are gone.
        assert_eq!(snapshot.waiting.total, 1);
        let refused = h
            .quick_drop
            .run_recipe(photos, snapshot.waiting.revision)
            .unwrap_err();
        assert_eq!(refused.code, "nothing-fits");
        assert_eq!(h.quick_drop.snapshot().batches.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r36_join_named_after_the_first() {
        let h = harness(config());
        let dir = temp_dir("s018-r36");
        let mut steps = to("gif");
        steps.join = Some(0.5);
        h.quick_drop.take_for(
            recipe("Frames", steps),
            files(&dir, &["frame10.png", "frame9.png"]),
            false,
        );
        let batch = only_batch(&h);
        assert_eq!(batch.slots[0].result_name.as_deref(), Some("frame9.gif"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r23_one_list_of_batches() {
        let h = harness(config());
        let dir = temp_dir("s018-r23");
        let paths = files(&dir, &["a.png"]);
        let filled = fill(&h, Tool::Convert, &paths);
        let tool = h
            .quick_drop
            .run_tool(Tool::Convert, &to("webp"), filled.revision, None)
            .unwrap();
        let waiting = h.take_and_read(&paths);
        let card = h.quick_drop.pick("jpg", waiting.revision, None).unwrap();
        h.batch_ended(tool);
        h.batch_ended(card);
        let ids: Vec<u64> = h
            .quick_drop
            .snapshot()
            .batches
            .iter()
            .map(|batch| batch.id)
            .collect();
        assert_eq!(ids, [tool, card]);
        assert_eq!(h.quick_drop.clear_ended(), [tool, card]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_n2_batch_of_20_within_one_second() {
        let h = harness(config());
        let dir = temp_dir("s018-n2");
        let names: Vec<String> = (0..20).map(|at| format!("{at}.png")).collect();
        let paths = files(&dir, &names.iter().map(String::as_str).collect::<Vec<_>>());
        let asked = Instant::now();
        h.quick_drop
            .take_for(recipe("Photos", to("webp")), paths, false);
        wait_for(bound(5_000), "the batch", || {
            let batches = h.quick_drop.snapshot().batches;
            (batches.first()?.total == 20).then_some(())
        });
        assert!(asked.elapsed() < bound(1_000), "{:?}", asked.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s018_r30_tool_of_a_recipe() {
        let mut steps = to("gif");
        steps.takes = Some(InputKind::Video);
        assert_eq!(tool_of(&steps), Tool::Animate);
        assert_eq!(tool_of(&to("mp4")), Tool::Convert);
        steps.takes = Some(InputKind::Image);
        assert_eq!(tool_of(&steps), Tool::Convert);
        steps.join = Some(0.5);
        assert_eq!(tool_of(&steps), Tool::Animate);
        steps.join = None;
        steps.mute = true;
        assert_eq!(tool_of(&steps), Tool::Audio);
        steps.trim = Some(mediapp_ffmpeg::Trim {
            start: 1.0,
            end: None,
        });
        assert_eq!(tool_of(&steps), Tool::Trim);
    }
}
