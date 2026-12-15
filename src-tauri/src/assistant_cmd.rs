//! Tauri side of the AI assistant: the API key in Windows Credential Manager (never in a file), the
//! conversation, and the local tools that read the app's own data.

use crate::{applog, AppState};
use poe_core::assistant::{self, Answer, LocalTools};
use poe_core::craft::Lang;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use tauri::{AppHandle, Manager};

const SERVICE: &str = "dev.poecompanion.app";
const ACCOUNT: &str = "anthropic-api-key";
/// Questions kept in the conversation; older ones are dropped.
const KEEP_QUESTIONS: usize = 8;

#[derive(Default)]
pub struct Assistant {
    pub history: tokio::sync::Mutex<Vec<Value>>,
    /// Links the assistant cited: open_link may open these too.
    pub sources: std::sync::RwLock<HashSet<String>>,
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())
}

fn read_key() -> Option<String> {
    if let Ok(k) = std::env::var("PC_ANTHROPIC_KEY") {
        return Some(k);
    }
    entry().ok()?.get_password().ok().filter(|k| !k.trim().is_empty())
}

#[derive(Serialize)]
pub struct KeyStatus {
    has_key: bool,
    /// The last 4 characters, so the user can tell which key it is.
    hint: Option<String>,
    model: &'static str,
}

#[tauri::command]
pub fn assistant_key_status() -> KeyStatus {
    let k = read_key();
    KeyStatus {
        has_key: k.is_some(),
        hint: k.map(|k| k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect()),
        model: assistant::MODEL,
    }
}

#[tauri::command]
pub fn assistant_set_key(key: String) -> Result<KeyStatus, String> {
    let key = key.trim();
    if !key.starts_with("sk-ant-") || key.len() < 20 {
        return Err("Bu bir Anthropic API anahtarına benzemiyor (sk-ant-… ile başlar).".into());
    }
    entry()?.set_password(key).map_err(|e| e.to_string())?;
    applog::info("assistant key saved");
    Ok(assistant_key_status())
}

#[tauri::command]
pub fn assistant_clear_key() -> Result<KeyStatus, String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(e.to_string()),
    }
    applog::info("assistant key removed");
    Ok(assistant_key_status())
}

#[tauri::command]
pub async fn assistant_reset(app: AppHandle) {
    app.state::<Assistant>().history.lock().await.clear();
}

/// Reads the app's own data for the model.
struct Local<'a> {
    st: &'a AppState,
}

impl LocalTools for Local<'_> {
    fn price_lookup(&self, names: &[String]) -> Value {
        let db = self.st.prices.read().unwrap();
        let div = db.divine_in_ex;
        let mut out = serde_json::Map::new();
        for n in names.iter().take(30) {
            let v = db.ex(n).map(|ex| json!({ "ex": (ex * 100.0).round() / 100.0, "div": if div > 0.0 { Some(((ex / div) * 1000.0).round() / 1000.0) } else { None } }));
            out.insert(n.clone(), v.unwrap_or(Value::Null));
        }
        json!({ "league": db.league, "updated_unix": db.updated_unix, "prices": out })
    }

    fn current_item(&self) -> Value {
        let Some(text) = self.st.last_text.read().unwrap().clone() else { return Value::Null };
        let Ok(a) = crate::analyze_str(&text, None, self.st) else { return Value::Null };
        let mut v = serde_json::to_value(&a).unwrap_or(Value::Null);
        // the model doesn't need the long lists; it can ask guide_search for routes
        if let Some(o) = v.as_object_mut() {
            o.remove("recipes");
            o.remove("suggestions");
            o.insert("copied_text".into(), Value::String(text));
        }
        if let Some(c) = v.get_mut("craft").and_then(Value::as_object_mut) {
            c.remove("routes");
            if let Some(steps) = c.get_mut("steps").and_then(Value::as_array_mut) {
                steps.truncate(6);
            }
        }
        v
    }

    fn guide_search(&self, query: &str) -> Value {
        Value::Array(self.st.guides.search(query, 6))
    }
}

#[tauri::command]
pub async fn assistant_ask(question: String, app: AppHandle) -> Result<Answer, String> {
    let st = app.state::<AppState>();
    let tr = st.settings.read().unwrap().lang == Lang::Tr;
    let key = read_key().unwrap_or_default();
    let q = question.trim();
    if q.is_empty() {
        return Err(String::new());
    }
    let asst = app.state::<Assistant>();
    let mut history = asst.history.lock().await;
    assistant::trim_history(&mut history, KEEP_QUESTIONS);
    let before = history.len();
    history.push(assistant::user_message(q, tr));
    let local = Local { st: &st };
    match assistant::ask(&key, &mut history, &local).await {
        Ok(a) => {
            asst.sources.write().unwrap().extend(a.sources.iter().map(|s| s.url.clone()));
            Ok(a)
        }
        Err(e) => {
            // a failed turn leaves no half exchange behind
            history.truncate(before);
            let msg = e.message(tr);
            applog::warn(&format!("assistant: {msg}"));
            Err(msg)
        }
    }
}
