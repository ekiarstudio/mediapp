//! The Mediapp desktop shell (spec 001): one window, two commands.

use tauri::{Runtime, WebviewWindow};

/// The app's version. It comes from the workspace `Cargo.toml`, the only place
/// it is written (S001-R3).
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Answers the interface with the app's version (S001-R1).
#[tauri::command]
fn app_version() -> String {
    version().to_owned()
}

/// Called by the interface once it has rendered. The window title becomes
/// the text the page shows, so a test outside the app can see that the page
/// loaded and showed the right version.
#[tauri::command]
fn app_ready<R: Runtime>(window: WebviewWindow<R>, text: String) -> Result<(), String> {
    window.set_title(&text).map_err(|error| error.to_string())
}

/// Adds the app's commands to a builder, so tests use the same list as the
/// app.
pub fn with_commands<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![app_version, app_ready])
}

/// Starts the app. It exits when its window is closed (S001-R2).
pub fn run() {
    with_commands(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("the app could not start");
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
}
