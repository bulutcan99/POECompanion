//! Updates from GitHub Releases. The app checks `latest.json` a few seconds after it starts and then every hour.
//! A new version is only announced; nothing is downloaded until the user clicks Update. The download's
//! signature is checked against the public key in tauri.conf.json before it is installed.
//! Nothing about the user is sent: it is one GET request for a public file.

use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Serialize, Default)]
pub struct UpdateStatus {
    /// disabled | idle | checking | latest | available | downloading | error
    pub state: &'static str,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub percent: u8,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Updater {
    status: Mutex<UpdateStatus>,
    pending: Mutex<Option<Update>>,
}

/// Off in development builds (no signed feed to compare with) and in the self-test.
fn disabled() -> bool {
    (cfg!(debug_assertions) && std::env::var("PC_UPDATE_FORCE").is_err()) || std::env::var("PC_SELFTEST").is_ok()
}

fn set(app: &AppHandle, f: impl FnOnce(&mut UpdateStatus)) {
    let up = app.state::<Updater>();
    let s = {
        let mut st = up.status.lock().unwrap();
        f(&mut st);
        st.clone()
    };
    let _ = app.emit("update-status", &s);
}

pub fn status(app: &AppHandle) -> UpdateStatus {
    app.state::<Updater>().status.lock().unwrap().clone()
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(200).collect()
}

pub fn init(app: &AppHandle) {
    app.manage(Updater::default());
    if disabled() {
        set(app, |s| s.state = "disabled");
        return;
    }
    set(app, |s| s.state = "idle");
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            check(&app).await;
            let wait = if status(&app).state == "error" { RETRY_AFTER } else { CHECK_EVERY };
            tokio::time::sleep(wait).await;
        }
    });
}

pub async fn check(app: &AppHandle) -> UpdateStatus {
    if disabled() || matches!(status(app).state, "checking" | "downloading") {
        return status(app);
    }
    set(app, |s| {
        s.state = "checking";
        s.error = None;
    });
    let res = async { app.updater()?.check().await }.await;
    match res {
        Ok(Some(u)) => {
            let (v, n) = (u.version.clone(), u.body.clone());
            *app.state::<Updater>().pending.lock().unwrap() = Some(u);
            set(app, |s| {
                s.state = "available";
                s.version = Some(v);
                s.notes = n;
            });
        }
        Ok(None) => set(app, |s| s.state = "latest"),
        Err(e) => set(app, |s| {
            s.state = "error";
            s.error = Some(first_line(&e.to_string()));
        }),
    }
    status(app)
}

/// Downloads (signature checked), installs and restarts.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let Some(u) = app.state::<Updater>().pending.lock().unwrap().clone() else {
        return Err("No update to install.".into());
    };
    set(app, |s| {
        s.state = "downloading";
        s.percent = 0;
    });
    let progress_app = app.clone();
    let mut got: u64 = 0;
    let res = u
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                if let Some(t) = total.filter(|t| *t > 0) {
                    let pct = ((got as f64 / t as f64) * 100.0).min(100.0) as u8;
                    set(&progress_app, |s| s.percent = pct);
                }
            },
            || {},
        )
        .await;
    match res {
        Ok(()) => {
            app.restart();
        }
        Err(e) => {
            let msg = first_line(&e.to_string());
            set(app, |s| {
                s.state = "error";
                s.error = Some(msg.clone());
            });
            Err(msg)
        }
    }
}
