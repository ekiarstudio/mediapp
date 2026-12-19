//! The Mediapp desktop shell: one window, the user's kept choices and the
//! window's place (specs 001 and 002), the one job queue, and closing the
//! app while it works (spec 003), with the FFmpeg engine (spec 005), and
//! Quick Drop (spec 010), and the tools and recipes of spec 018.

pub mod closing;
pub mod quick_drop;
pub mod recipes;
pub mod sample;
pub mod settings;
pub mod window_place;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mediapp_engine::{Config, Log, Queue, Registry};
use mediapp_ffmpeg::{FfmpegEngine, Steps};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{
    AppHandle, DragDropEvent, LogicalSize, Manager, PhysicalPosition, PhysicalSize, RunEvent,
    Runtime, Theme, WebviewWindow, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;

use closing::{Answer, CloseAction, CloseNotice, Closing, Phase};
use quick_drop::batches::SlotView;
use quick_drop::place::{PlaceId, Tool};
use quick_drop::tools::{Check, DropPlace};
use quick_drop::{
    CancelTarget, DragEvent, Notice, Opener, Parts, Pickers, QuickDrop, Refusal, Snapshot,
};

use recipes::{Listed, Recipes};
use settings::{Choices, Colour, Language, Settings, ThemeChoice, WindowPlace};
use window_place::{FIRST_SIZE, Place, Rect, Screen};

/// The app's version. It comes from the workspace `Cargo.toml`, the only place
/// it is written (S001-R3).
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// How long the core waits for the interface before showing the window
/// anyway (the safety net approved with the plan for spec 002, D-039).
const READY_TIMEOUT: Duration = Duration::from_secs(10);

/// What the core keeps while the app runs.
struct Shell {
    dir: PathBuf,
    settings: Mutex<Settings>,
    ready: AtomicBool,
    /// The last place seen while neither maximised nor minimised; used
    /// where the system cannot report the normal place itself.
    last_normal: Mutex<Option<WindowPlace>>,
    /// The minimum size last given to the window, in scaled pixels.
    min_size: Mutex<Option<(f64, f64)>>,
}

/// Answers the interface with the app's version (S001-R1).
#[tauri::command]
fn app_version() -> String {
    version().to_owned()
}

/// The kept choices, each possibly absent (S002-R8, R12, R19).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShellState {
    theme: Option<ThemeChoice>,
    colour: Option<Colour>,
    language: Option<Language>,
}

#[tauri::command]
fn shell_state(shell: tauri::State<'_, Shell>) -> Result<ShellState, String> {
    let settings = shell.settings.lock().map_err(|error| error.to_string())?;
    Ok(ShellState {
        theme: settings.theme,
        colour: settings.colour,
        language: settings.language,
    })
}

/// Keeps the choices that are given. Async, so it never runs on the
/// window's thread. A failure is returned; the interface keeps the choice
/// for the session (S002-R20).
#[tauri::command]
async fn save_choices(choices: Choices, shell: tauri::State<'_, Shell>) -> Result<(), String> {
    settings::save_choices(&shell.settings, &shell.dir, &choices).map_err(|error| error.to_string())
}

/// Sets the title bar's theme from the choice, never from a resolved mode:
/// System gives the system's theme. Returns the mode now in effect, so the
/// interface can apply the look in one step (S002-R6, R10).
#[tauri::command]
fn set_title_bar_theme<R: Runtime>(
    window: WebviewWindow<R>,
    choice: ThemeChoice,
) -> Result<String, String> {
    let theme = match choice {
        ThemeChoice::System => None,
        ThemeChoice::Light => Some(Theme::Light),
        ThemeChoice::Dark => Some(Theme::Dark),
    };
    window.set_theme(theme).map_err(|error| error.to_string())?;
    let now = window.theme().map_err(|error| error.to_string())?;
    Ok(if now == Theme::Dark { "dark" } else { "light" }.to_owned())
}

/// Called by the interface once its first frame is drawn. The window title
/// becomes the text the page shows, so a test outside the app can see that
/// the page loaded and showed the right version (S001-R1); then the hidden
/// window is shown (S002-R17).
#[tauri::command]
fn app_ready<R: Runtime>(window: WebviewWindow<R>, text: String) -> Result<(), String> {
    // Debug builds only: lets a real-app test check the safety net.
    if cfg!(debug_assertions) && std::env::var_os("MEDIAPP_TEST_NO_READY").is_some() {
        return Ok(());
    }
    window.set_title(&text).map_err(|error| error.to_string())?;
    show(&window);
    Ok(())
}

fn show<R: Runtime>(window: &WebviewWindow<R>) {
    if let Some(shell) = window.try_state::<Shell>() {
        shell.ready.store(true, Ordering::SeqCst);
    }
    let _ = window.show();
    let _ = window.set_focus();
}

/// Registers the channel the core opens and updates the close question on
/// (S003-R25). App commands need no capability file; events would.
#[tauri::command]
fn close_watch(channel: Channel<CloseNotice>, closing: tauri::State<'_, Arc<Closing>>) {
    closing.watch(move |notice| {
        if let Err(error) = channel.send(notice) {
            eprintln!("The close question could not be sent: {error}");
        }
    });
}

/// The interface reports the close question on screen (S003-R26).
#[tauri::command]
fn close_question_shown(closing: tauri::State<'_, Arc<Closing>>) {
    closing.question_shown(Instant::now());
}

/// The user's answer to the close question: `quit` or `keep` (S003-R25,
/// R26).
#[tauri::command]
fn close_answer<R: Runtime>(
    app: AppHandle<R>,
    answer: Answer,
    closing: tauri::State<'_, Arc<Closing>>,
) {
    if closing.answer(answer, Instant::now()) == CloseAction::Quit {
        quit(app, Arc::clone(&closing));
    }
}

/// Cancels every job and ends every engine program off the window's
/// thread, then exits; within 3 seconds in all (S003-R26).
fn quit<R: Runtime>(app: AppHandle<R>, closing: Arc<Closing>) {
    let spawned = std::thread::Builder::new()
        .name("mediapp-quit".into())
        .spawn(move || {
            closing.shut_down(closing::QUIT_WAIT);
            app.exit(0);
        });
    if let Err(error) = spawned {
        eprintln!("Quitting could not start its thread: {error}");
    }
}

/// Restores, shows and focuses the window, so the close question is seen
/// (S003-R25).
fn bring_forward<R: Runtime>(window: &WebviewWindow<R>) {
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    let _ = window.show();
    let _ = window.set_focus();
}

// Quick Drop's commands (spec 010). Each is async, so it never runs on the
// window's thread (S010-N2); they take job and batch ids, never paths, so
// the page can only open the results of its own jobs (R29).

/// Registers Quick Drop's channel and answers its whole state (N3, R33).
#[tauri::command]
async fn quick_drop_watch(
    channel: Channel<Notice>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<Snapshot, String> {
    Ok(quick_drop.watch(move |notice| {
        if let Err(error) = channel.send(notice) {
            eprintln!("A Quick Drop notice could not be sent: {error}");
        }
    }))
}

/// Opens the system's picker for several files (R2).
#[tauri::command]
async fn quick_drop_choose(quick_drop: tauri::State<'_, Arc<QuickDrop>>) -> Result<(), String> {
    quick_drop.inner().choose();
    Ok(())
}

/// Stops the reading; the unread files leave the waiting files (R12).
#[tauri::command]
async fn quick_drop_stop_reading(
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.stop_reading();
    Ok(())
}

/// Stops the reading and forgets the waiting files (R15).
#[tauri::command]
async fn quick_drop_clear_waiting(
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.clear_waiting();
    Ok(())
}

/// Starts a card's action as one batch, or answers why not (R19 to R21).
#[tauri::command]
async fn quick_drop_pick(
    action: String,
    revision: u64,
    name: Option<String>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<u64, Refusal> {
    quick_drop.pick(&action, revision, name.as_deref())
}

/// Cancels one job, a batch, or every Quick Drop job (R28).
#[tauri::command]
async fn quick_drop_cancel(
    target: CancelTarget,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.cancel(target);
    Ok(())
}

/// Retries a slot's current failed or cancelled job (R31).
#[tauri::command]
async fn quick_drop_retry(
    job: u64,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<Option<SlotView>, String> {
    Ok(quick_drop.retry(job))
}

/// Opens a job's result with the system's default app (R29, R30).
#[tauri::command]
async fn quick_drop_open(
    job: u64,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), Refusal> {
    quick_drop.open(job)
}

/// Shows a job's result selected in its folder (R29, R30, N6).
#[tauri::command]
async fn quick_drop_show(
    job: u64,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), Refusal> {
    quick_drop.show(job)
}

/// Forgets the batches that have ended (R34).
#[tauri::command]
async fn quick_drop_clear_ended(
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<Vec<u64>, String> {
    Ok(quick_drop.clear_ended())
}

/// Opens the folder picker for the open destination question (R22, R23).
#[tauri::command]
async fn destination_choose(
    batch: u64,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.inner().destination_choose(batch);
    Ok(())
}

/// Declines the open destination question (R24).
#[tauri::command]
async fn destination_decline(
    batch: u64,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.destination_decline(batch);
    Ok(())
}

// The tools and recipes of spec 018. Files are named by the ids the core
// gave, recipes by the name of their file, checked by the store.

/// Opens the system's picker for a tool's files (S018-R5).
#[tauri::command]
async fn tool_choose(
    tool: Tool,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.inner().choose_to(PlaceId::Tool(tool));
    Ok(())
}

/// Stops the reading of a tool's files; the unread ones leave it.
#[tauri::command]
async fn tool_stop_reading(
    tool: Tool,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    quick_drop.stop_reading_in(PlaceId::Tool(tool));
    Ok(())
}

/// Takes one file, or every file, out of a tool (S018-R5).
#[tauri::command]
async fn tool_remove(
    tool: Tool,
    file: Option<u64>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), String> {
    match file {
        Some(file) => quick_drop.remove_file(tool, file),
        None => quick_drop.clear_place(PlaceId::Tool(tool)),
    }
    Ok(())
}

/// What running the steps would do (S018-R21).
#[tauri::command]
async fn tool_check(
    tool: Tool,
    steps: Steps,
    sample: Option<u64>,
    name: Option<String>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<Check, Refusal> {
    quick_drop.check(tool, &steps, sample, name.as_deref())
}

/// Runs the steps on every file they fit, as one batch (S018-R22).
#[tauri::command]
async fn tool_run(
    tool: Tool,
    steps: Steps,
    revision: u64,
    name: Option<String>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<u64, Refusal> {
    quick_drop.run_tool(tool, &steps, revision, name.as_deref())
}

/// The still picture of a moment, on a thread that may wait (S018-R10).
#[tauri::command]
async fn tool_still(
    tool: Tool,
    file: u64,
    at: f64,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<String, Refusal> {
    let quick_drop = Arc::clone(&quick_drop);
    tauri::async_runtime::spawn_blocking(move || quick_drop.still(tool, file, at))
        .await
        .unwrap_or_else(|_| Err(Refusal::code("other")))
}

/// The page says where a drop fell (S018-R6, R33). False when it was too
/// late.
#[tauri::command]
async fn drop_take(
    number: u64,
    place: DropPlace,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<bool, Refusal> {
    let recipe = match &place {
        DropPlace::Recipe(id) => Some(recipes.to_run(id)),
        _ => None,
    };
    let (recipe, refused) = match recipe {
        Some(Err(refusal)) => (None, Some(refusal)),
        other => (other.and_then(Result::ok), None),
    };
    let taken = quick_drop.drop_take(number, place, recipe);
    refused.map_or(Ok(taken), Err)
}

/// Every recipe, the examples made first if there is no store (S018-R28,
/// R35).
#[tauri::command]
async fn recipes_list(
    language: Language,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<Listed, Refusal> {
    recipes.list(language)
}

/// Keeps a new recipe (S018-R26).
#[tauri::command]
async fn recipe_add(
    name: String,
    steps: Steps,
    pin: bool,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<(String, Listed), Refusal> {
    recipes.add(&name, &steps, pin)
}

/// Gives a recipe another name or other steps (S018-R29, R30).
#[tauri::command]
async fn recipe_change(
    id: String,
    name: Option<String>,
    steps: Option<Steps>,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<Listed, Refusal> {
    recipes.change(&id, name.as_deref(), steps.as_ref())
}

/// Pins or unpins a recipe (S018-R29).
#[tauri::command]
async fn recipe_pin(
    id: String,
    pin: bool,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<Listed, Refusal> {
    recipes.pin(&id, pin)
}

/// Puts the pinned recipes in order (S018-R32).
#[tauri::command]
async fn recipes_order(
    ids: Vec<String>,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<Listed, Refusal> {
    recipes.order(&ids)
}

/// Deletes a recipe, never a file made with it (S018-R29).
#[tauri::command]
async fn recipe_delete(
    id: String,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<Listed, Refusal> {
    recipes.delete(&id)
}

/// Shows a recipe's file in its folder (S018-R31).
#[tauri::command]
async fn recipe_show(
    id: String,
    recipes: tauri::State<'_, Arc<Recipes>>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), Refusal> {
    quick_drop.show_file(&recipes.file(&id)?)
}

/// Runs a recipe on the waiting files, or on files chosen (S018-R34).
#[tauri::command]
async fn recipe_run(
    id: String,
    revision: u64,
    recipes: tauri::State<'_, Arc<Recipes>>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
) -> Result<(), Refusal> {
    quick_drop
        .inner()
        .run_recipe(recipes.to_run(&id)?, revision)
}

/// For the real-app tests only: takes the paths it is given as a drop
/// does, because a test cannot fill the system's file dialog reliably
/// (S010 T1 (b)). Compiled only with the `test-steps` feature and in unit
/// tests, never in a release build (S003-R30).
#[cfg(any(test, feature = "test-steps"))]
#[tauri::command]
async fn quick_drop_test_add(
    paths: Vec<PathBuf>,
    place: Option<DropPlace>,
    quick_drop: tauri::State<'_, Arc<QuickDrop>>,
    recipes: tauri::State<'_, Arc<Recipes>>,
) -> Result<(), Refusal> {
    match place {
        Some(DropPlace::Tool(tool)) => quick_drop.take_to(PlaceId::Tool(tool), paths),
        Some(DropPlace::Recipe(id)) => quick_drop.take_for(recipes.to_run(&id)?, paths, false),
        _ => quick_drop.take(paths),
    }
    Ok(())
}

/// The app's command list, with any extra commands at its end.
macro_rules! app_commands {
    ($($extra:ident),*) => {
        tauri::generate_handler![
            app_version,
            app_ready,
            shell_state,
            save_choices,
            set_title_bar_theme,
            close_watch,
            close_question_shown,
            close_answer,
            quick_drop_watch,
            quick_drop_choose,
            quick_drop_stop_reading,
            quick_drop_clear_waiting,
            quick_drop_pick,
            quick_drop_cancel,
            quick_drop_retry,
            quick_drop_open,
            quick_drop_show,
            quick_drop_clear_ended,
            destination_choose,
            destination_decline,
            tool_choose,
            tool_stop_reading,
            tool_remove,
            tool_check,
            tool_run,
            tool_still,
            drop_take,
            recipes_list,
            recipe_add,
            recipe_change,
            recipe_pin,
            recipes_order,
            recipe_delete,
            recipe_show,
            recipe_run
            $(, $extra)*
        ]
    };
}

/// Adds the app's commands to a builder, so tests use the same list as the
/// app.
pub fn with_commands<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    #[cfg(any(test, feature = "test-steps"))]
    let builder = builder.invoke_handler(app_commands!(quick_drop_test_add));
    #[cfg(not(any(test, feature = "test-steps")))]
    let builder = builder.invoke_handler(app_commands!());
    builder
}

/// The system's pickers of `tauri-plugin-dialog`, parented to the main
/// window, so they are modal and the window takes no drop meanwhile (R2,
/// R23).
struct DialogPickers<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> DialogPickers<R> {
    fn dialog(&self) -> tauri_plugin_dialog::FileDialogBuilder<R> {
        let dialog = self.app.dialog().file();
        match self.app.get_webview_window("main") {
            Some(window) => dialog.set_parent(&window),
            None => dialog,
        }
    }
}

impl<R: Runtime> Pickers for DialogPickers<R> {
    fn files(&self, done: Box<dyn FnOnce(Option<Vec<PathBuf>>) + Send>) {
        self.dialog().pick_files(move |chosen| {
            done(chosen.map(|paths| {
                paths
                    .into_iter()
                    .filter_map(|path| path.into_path().ok())
                    .collect()
            }));
        });
    }

    fn folder(&self, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
        self.dialog()
            .pick_folder(move |chosen| done(chosen.and_then(|path| path.into_path().ok())));
    }
}

/// Opens and shows results with `tauri-plugin-opener` (R29, N6).
struct SystemOpener;

impl Opener for SystemOpener {
    fn open(&self, path: &Path) -> Result<(), String> {
        tauri_plugin_opener::open_path(path, None::<&str>).map_err(|error| error.to_string())
    }

    fn reveal(&self, path: &Path) -> Result<(), String> {
        tauri_plugin_opener::reveal_item_in_dir(path).map_err(|error| error.to_string())
    }
}

/// True while the close question of S003-R25 is open or the app is
/// quitting: a drop is refused then (S010-R5).
fn close_question_open(closing: &Closing) -> bool {
    matches!(closing.phase(), Phase::Asking { .. } | Phase::Quitting)
}

/// The window's drag events, as Quick Drop takes them (R3 to R5).
fn drag_event(event: &DragDropEvent) -> Option<DragEvent> {
    match event {
        DragDropEvent::Enter { paths, .. } => Some(DragEvent::Enter(paths.clone())),
        DragDropEvent::Over { .. } => Some(DragEvent::Over),
        DragDropEvent::Drop { paths, .. } => Some(DragEvent::Drop(paths.clone())),
        DragDropEvent::Leave => Some(DragEvent::Leave),
        _ => None,
    }
}

/// Gives a drag event to Quick Drop, with its place in the window, so that
/// the page can say what is there (S018-R33).
fn take_drag(quick_drop: &QuickDrop, event: &DragDropEvent) {
    if let DragDropEvent::Drop { paths, position } = event {
        quick_drop.drop_at(paths.clone(), position.x, position.y);
        return;
    }
    if let Some(event) = drag_event(event) {
        quick_drop.drag(event);
    }
    if let DragDropEvent::Enter { position, .. } | DragDropEvent::Over { position } = event {
        quick_drop.drag_at(position.x, position.y);
    }
}

/// The connected screens' usable areas, their full areas, and which one is
/// the main screen.
fn screens<R: Runtime>(window: &WebviewWindow<R>) -> (Vec<Screen>, Vec<Rect>, usize) {
    let monitors = window.available_monitors().unwrap_or_default();
    let primary = window.primary_monitor().ok().flatten();
    let main = primary
        .and_then(|primary| {
            monitors
                .iter()
                .position(|m| m.position() == primary.position())
        })
        .unwrap_or(0);
    let screens = monitors
        .iter()
        .map(|m| {
            let area = m.work_area();
            Screen {
                work: Rect {
                    x: area.position.x,
                    y: area.position.y,
                    width: area.size.width as i32,
                    height: area.size.height as i32,
                },
                scale: m.scale_factor(),
            }
        })
        .collect();
    let full = monitors
        .iter()
        .map(|m| Rect {
            x: m.position().x,
            y: m.position().y,
            width: m.size().width as i32,
            height: m.size().height as i32,
        })
        .collect();
    (screens, full, main)
}

/// Puts the hidden window at its place and sets its minimum size
/// (S002-R22 to R26).
fn place_window<R: Runtime>(window: &WebviewWindow<R>, kept: Option<&WindowPlace>) {
    let (screens, _, main) = screens(window);
    let (place, maximise) = window_place::open_place(kept, &screens, main);
    // The frame around the content, so outer sizes become inner sizes. It
    // depends on the scale of the screen the window is on, so it is
    // measured where the size is set.
    let frame = |window: &WebviewWindow<R>| match (window.outer_size(), window.inner_size()) {
        (Ok(outer), Ok(inner)) => (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        ),
        _ => (0, 0),
    };
    match place {
        Place::First => {
            // Reduced to fit a small main screen (R22), frame included.
            let size = match screens.get(main) {
                Some(screen) => {
                    let frame = frame(window);
                    let scale = window.scale_factor().unwrap_or(1.0);
                    window_place::first_size(
                        screen,
                        (f64::from(frame.0) / scale, f64::from(frame.1) / scale),
                    )
                }
                None => FIRST_SIZE,
            };
            let _ = window.set_size(LogicalSize::new(size.0, size.1));
            let _ = window.center();
        }
        Place::Centred { width, height } => {
            let frame = frame(window);
            let scale = window.scale_factor().unwrap_or(1.0);
            let inner = LogicalSize::new(
                (width - f64::from(frame.0) / scale).max(1.0),
                (height - f64::from(frame.1) / scale).max(1.0),
            );
            let _ = window.set_size(inner);
            let _ = window.center();
        }
        Place::At(rect) => {
            // Move first: on a screen with another scale the frame differs.
            let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
            let frame = frame(window);
            let _ = window.set_size(PhysicalSize::new(
                (rect.width as u32).saturating_sub(frame.0).max(1),
                (rect.height as u32).saturating_sub(frame.1).max(1),
            ));
        }
    }
    update_min_size(window);
    if maximise {
        let _ = window.maximize();
    }
}

/// 800 by 560, or the usable area of the window's screen when smaller.
///
/// Set only while the window is in its normal state, and only when the
/// value changes: tao resizes the window to apply a minimum, which would
/// take a maximised or minimised window out of that state.
fn update_min_size<R: Runtime>(window: &WebviewWindow<R>) {
    if window.is_maximized().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
        return;
    }
    if let Ok(Some(monitor)) = window.current_monitor() {
        let area = monitor.work_area();
        let screen = Screen {
            work: Rect {
                x: 0,
                y: 0,
                width: area.size.width as i32,
                height: area.size.height as i32,
            },
            scale: monitor.scale_factor(),
        };
        let min = window_place::min_size(&screen);
        let Some(shell) = window.try_state::<Shell>() else {
            return;
        };
        let Ok(mut applied) = shell.min_size.lock() else {
            return;
        };
        if *applied != Some(min) {
            *applied = Some(min);
            let _ = window.set_min_size(Some(LogicalSize::new(min.0, min.1)));
        }
    }
}

/// The window's normal place as it closes (S002-R23).
fn normal_place<R: Runtime>(window: &WebviewWindow<R>, shell: &Shell) -> Option<WindowPlace> {
    let maximized = window.is_maximized().unwrap_or(false);
    #[cfg(windows)]
    {
        if let Some(place) = windows_normal_place(window, maximized) {
            return Some(place);
        }
    }
    let minimized = window.is_minimized().unwrap_or(false);
    if !maximized && !minimized {
        return current_place(window);
    }
    let last = *shell.last_normal.lock().ok()?;
    last.map(|place| WindowPlace { maximized, ..place })
}

fn current_place<R: Runtime>(window: &WebviewWindow<R>) -> Option<WindowPlace> {
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    let scale = window.scale_factor().ok()?;
    Some(WindowPlace {
        x: position.x,
        y: position.y,
        width: f64::from(size.width) / scale,
        height: f64::from(size.height) / scale,
        maximized: false,
    })
}

/// On Windows the system keeps every window's restored rectangle, also
/// while it is maximised or minimised. Reading it avoids the move event a
/// maximise sends before the window reports itself maximised.
#[cfg(windows)]
fn windows_normal_place<R: Runtime>(
    window: &WebviewWindow<R>,
    maximized: bool,
) -> Option<WindowPlace> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct WindowPlacement {
        length: u32,
        flags: u32,
        show_cmd: u32,
        min_position: Point,
        max_position: Point,
        normal_position: WinRect,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowPlacement(hwnd: *mut std::ffi::c_void, placement: *mut WindowPlacement) -> i32;
    }
    const WPF_RESTORETOMAXIMIZED: u32 = 0x2;
    const SW_SHOWMINIMIZED: u32 = 2;

    let hwnd = window.hwnd().ok()?;
    let mut placement = WindowPlacement {
        length: std::mem::size_of::<WindowPlacement>() as u32,
        flags: 0,
        show_cmd: 0,
        min_position: Point { x: 0, y: 0 },
        max_position: Point { x: 0, y: 0 },
        normal_position: WinRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
    };
    // SAFETY: the handle belongs to this live window, and the structure has
    // the layout and length the function expects.
    if unsafe { GetWindowPlacement(hwnd.0, &mut placement) } == 0 {
        return None;
    }
    let maximized = maximized
        || (placement.show_cmd == SW_SHOWMINIMIZED
            && placement.flags & WPF_RESTORETOMAXIMIZED != 0);
    let normal = placement.normal_position;
    let rect = Rect {
        x: normal.left,
        y: normal.top,
        width: normal.right - normal.left,
        height: normal.bottom - normal.top,
    };
    let (screens, full, _) = screens(window);
    let (rect, scale) = window_place::from_workspace(rect, &full, &screens);
    Some(WindowPlace {
        x: rect.x,
        y: rect.y,
        width: f64::from(rect.width) / scale,
        height: f64::from(rect.height) / scale,
        maximized,
    })
}

fn on_window_event<R: Runtime>(window: &tauri::Window<R>, event: &WindowEvent) {
    let Some(webview) = window.get_webview_window(window.label()) else {
        return;
    };
    let Some(shell) = webview.try_state::<Shell>() else {
        return;
    };
    match event {
        WindowEvent::Moved(_)
        | WindowEvent::Resized(_)
        | WindowEvent::ScaleFactorChanged { .. } => {
            // Also on Resized: a window restored from maximised gets the
            // minimum it skipped meanwhile.
            update_min_size(&webview);
            let maximized = webview.is_maximized().unwrap_or(false);
            let minimized = webview.is_minimized().unwrap_or(false);
            if !maximized
                && !minimized
                && let Some(place) = current_place(&webview)
                && let Ok(mut last) = shell.last_normal.lock()
            {
                *last = Some(place);
            }
        }
        WindowEvent::DragDrop(event) => {
            if let Some(quick_drop) = webview.try_state::<Arc<QuickDrop>>() {
                take_drag(&quick_drop, event);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            if let Some(place) = normal_place(&webview, &shell)
                && let Err(error) = settings::save_window(&shell.settings, &shell.dir, place)
            {
                eprintln!("The window place could not be saved: {error}");
            }
            // With jobs waiting or running, the user is asked first
            // (S003-R25 to R27).
            if let Some(closing) = webview.try_state::<Arc<Closing>>() {
                match closing.close_requested(Instant::now(), || bring_forward(&webview)) {
                    CloseAction::Close => {}
                    CloseAction::Quit => {
                        api.prevent_close();
                        quit(webview.app_handle().clone(), Arc::clone(&closing));
                    }
                    CloseAction::Ask(_) | CloseAction::BringForward | CloseAction::Nothing => {
                        api.prevent_close();
                    }
                }
            }
        }
        _ => {}
    }
}

/// The registry of every engine the app has. The FFmpeg engine checks its
/// programs on a thread of its own, so this never waits (S005-R3).
pub fn engines() -> Registry {
    let mut registry = Registry::new();
    registry.register(Arc::new(FfmpegEngine::start()));
    registry
}

/// The folder of the engine's log, inside the settings folder, so that
/// `MEDIAPP_CONFIG_DIR` moves it too (S003-R23).
const LOG_FOLDER: &str = "logs";

/// Starts the app. It exits when its window is closed (S001-R2), after
/// asking when jobs are waiting or running (S003-R25).
pub fn run() {
    let app = with_commands(tauri::Builder::default())
        // Used from the app's own commands only: no capability file grants
        // the page any of their commands (S010 plan).
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // A tool's sample, by the file's id (S018-R8), off the window's
        // thread.
        .register_asynchronous_uri_scheme_protocol(sample::SCHEME, |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let path = sample::id_of(request.uri().path())
                    .and_then(|id| app.try_state::<Arc<QuickDrop>>()?.sample(id));
                let range = request
                    .headers()
                    .get(tauri::http::header::RANGE)
                    .and_then(|range| range.to_str().ok());
                responder.respond(sample::answer(path.as_deref(), range));
            });
        })
        .setup(|app| {
            let local = app.path().app_local_data_dir()?;
            let dir = settings::settings_dir(std::env::var_os(settings::DIR_OVERRIDE), local);
            // The one job queue (article IV), with every engine.
            let queue = Arc::new(Queue::start(
                engines(),
                Config {
                    log: Some(Arc::new(Log::new(dir.join(LOG_FOLDER)))),
                    ..Config::default()
                },
            ));
            let closing = Closing::new(Arc::clone(&queue));
            closing.follow();
            // Quick Drop, on the same queue (spec 010).
            let asked = Arc::clone(&closing);
            let quick_drop = QuickDrop::start(
                queue,
                quick_drop::Config::default(),
                Parts {
                    close_open: Box::new(move || close_question_open(&asked)),
                    pickers: Arc::new(DialogPickers {
                        app: app.handle().clone(),
                    }),
                    opener: Arc::new(SystemOpener),
                },
            );
            app.manage(closing);
            app.manage(quick_drop);
            app.manage(Arc::new(Recipes::new(dir.clone())));
            let settings = Settings::load(&dir);
            let kept = settings.window;
            // The title bar starts in the kept theme (S002-R10); this also
            // sets the page's light or dark query before its first frame.
            let title_bar = match settings.theme {
                Some(ThemeChoice::Light) => Some(Theme::Light),
                Some(ThemeChoice::Dark) => Some(Theme::Dark),
                _ => None,
            };
            app.manage(Shell {
                dir,
                settings: Mutex::new(settings),
                ready: AtomicBool::new(false),
                last_normal: Mutex::new(None),
                min_size: Mutex::new(None),
            });
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_theme(title_bar);
                place_window(&window, kept.as_ref());
                // The safety net: never leave an invisible app running.
                std::thread::spawn(move || {
                    std::thread::sleep(READY_TIMEOUT);
                    let ready = window
                        .try_state::<Shell>()
                        .is_some_and(|shell| shell.ready.load(Ordering::SeqCst));
                    if !ready {
                        eprintln!("The interface did not report ready; showing the window anyway.");
                        show(&window);
                    }
                });
            }
            Ok(())
        })
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
        .expect("the app could not start");
    app.run(|app, event| {
        // Every exit passes here, the end of the session included: every
        // job is cancelled and its files removed, without asking (S003-R29,
        // R31).
        if let RunEvent::Exit = event
            && let Some(closing) = app.try_state::<Arc<Closing>>()
        {
            closing.on_exit();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};
    use tauri::webview::InvokeRequest;

    /// Reads `version` from `[workspace.package]` in the root Cargo.toml.
    fn workspace_version() -> String {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml");
        let text = std::fs::read_to_string(path).expect("root Cargo.toml");
        let mut in_section = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                // A header may carry a comment and spaces inside its brackets.
                let header = line.split('#').next().unwrap_or_default();
                let header: String = header.chars().filter(|c| !c.is_whitespace()).collect();
                in_section = header == "[workspace.package]";
            } else if in_section
                && let Some(value) = ["version", "\"version\"", "'version'"]
                    .iter()
                    .find_map(|key| line.strip_prefix(key))
                && let Some(value) = value.trim_start().strip_prefix('=')
            {
                // The value is the text between the first pair of quotes, so
                // a trailing comment is not part of it.
                let value = value.trim_start();
                let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'');
                let quote = quote.expect("version is a quoted string");
                let rest = &value[1..];
                let end = rest.find(quote).expect("version string is closed");
                return rest[..end].to_owned();
            }
        }
        panic!("no version in [workspace.package]");
    }

    // The address Tauri serves the app's own page from: the request must come
    // from it, or the call is treated as coming from an outside page and
    // refused. Windows (and Android) use a different one from macOS and
    // Linux, as Tauri's own tests state (`tauri_protocol_is_local`).
    const APP_ORIGIN: &str = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };

    #[test]
    fn s001_r1_version_command_returns_workspace_version() {
        let app = with_commands(mock_builder())
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock window");
        let response = get_ipc_response(
            &webview,
            InvokeRequest {
                cmd: "app_version".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: APP_ORIGIN.parse().expect("url"),
                body: tauri::ipc::InvokeBody::default(),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_owned(),
            },
        )
        .expect("app_version answers");
        let answer: String = response.deserialize().expect("a string");
        assert_eq!(answer, workspace_version());
    }

    #[test]
    fn s005_r5_app_registers_ffmpeg_engine() {
        let started = Instant::now();
        let registry = engines();
        // The programs are checked in the background: starting never waits.
        assert!(started.elapsed() < Duration::from_secs(1));
        let ids: Vec<&str> = registry.capability_ids().collect();
        assert_eq!(
            ids,
            [
                "media.convert",
                "media.crop",
                "media.edit",
                "media.join",
                "media.mute",
                "media.probe",
                "media.speed",
                "media.still"
            ]
        );
    }

    #[test]
    fn s002_r21_choices_kept_in_local_user_folder() {
        // The app's local data folder is not the roaming config folder.
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let local = app.path().app_local_data_dir().expect("local data folder");
        let roaming = app.path().app_config_dir().expect("config folder");
        if cfg!(windows) {
            assert_ne!(local, roaming);
            let local_root = std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA");
            assert!(local.starts_with(local_root), "{local:?}");
        }
        assert_eq!(settings::settings_dir(None, local.clone()), local);
    }
}
