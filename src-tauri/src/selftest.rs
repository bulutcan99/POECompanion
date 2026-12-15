//! Smoke test for CI: `PC_SELFTEST=<folder>` starts the real app, waits for the page, runs
//! tests/smoke/pages.js inside it (every tab, a sample item, the planner) and writes the result to
//! `<folder>/result.json`, then exits. No price download, no shortcuts, no update check.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Listener, Manager};

const SCRIPT: &str = include_str!("../../tests/smoke/pages.js");
const TIMEOUT: Duration = Duration::from_secs(90);

pub fn run(app: AppHandle, out: PathBuf) {
    let _ = std::fs::create_dir_all(&out);
    let result = out.join("result.json");
    let _ = std::fs::remove_file(&result);

    // the page reports back through an event; the result is written here and the app exits
    let done_app = app.clone();
    let done_file = result.clone();
    app.listen("selftest-done", move |ev| {
        let _ = std::fs::write(&done_file, ev.payload());
        crate::applog::info("selftest finished");
        done_app.exit(0);
    });

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if let Some(w) = app.get_webview_window("main") {
            if let Err(e) = w.eval(SCRIPT) {
                let _ = std::fs::write(&result, format!("{{\"ok\":false,\"errors\":[\"eval: {e}\"]}}"));
                app.exit(2);
                return;
            }
        }
        let start = Instant::now();
        while start.elapsed() < TIMEOUT {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if result.exists() {
                return;
            }
        }
        let _ = std::fs::write(&result, "{\"ok\":false,\"errors\":[\"timeout\"]}");
        app.exit(3);
    });
}
