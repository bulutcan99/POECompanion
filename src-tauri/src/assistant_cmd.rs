//! Tauri side of the AI assistant: the API key in Windows Credential Manager (never in a file), the
//! conversation, and the local tools that read the app's own data.

use crate::{applog, AppState};
use poe_core::assistant::{self, Answer, LocalTools};
use poe_core::craft::Lang;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use tauri::{AppHandle, Emitter, Manager};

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

    fn craft_recipe(&self, item_text: &str) -> Value {
        let text = if item_text.trim().is_empty() {
            match self.st.last_text.read().unwrap().clone() {
                Some(t) => t,
                None => return json!({ "error": "no copied item; pass item_text" }),
            }
        } else {
            item_text.to_string()
        };
        match crate::recipe_for(&text, &[], &[], None, self.st) {
            Ok(r) => slim_recipe(serde_json::to_value(&r).unwrap_or(Value::Null), self.st.prices.read().unwrap().divine_in_ex),
            Err(e) => json!({ "error": e }),
        }
    }
}

/// The route without what the model doesn't need, with the total also in div.
fn slim_recipe(mut v: Value, div: f64) -> Value {
    if let Some(o) = v.as_object_mut() {
        if let Some(t) = o.get("total_ex").and_then(Value::as_f64) {
            o.insert("total_ex".into(), json!((t * 10.0).round() / 10.0));
            if div > 0.0 {
                o.insert("total_div".into(), json!(((t / div) * 100.0).round() / 100.0));
            }
        }
        for s in o.get_mut("starts").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            s.remove("trade_url");
        }
        if let Some(s) = o.get_mut("shopping").and_then(Value::as_array_mut) {
            s.truncate(15);
        }
        if let Some(ts) = o.get_mut("targets").and_then(Value::as_array_mut) {
            for t in ts.iter_mut().filter_map(Value::as_object_mut) {
                t.retain(|k, _| matches!(k.as_str(), "text" | "kind" | "affix" | "tier" | "tiers" | "level" | "via"));
            }
        }
    }
    v
}

#[tauri::command]
pub async fn assistant_ask(question: String, app: AppHandle) -> Result<Answer, String> {
    let st = app.state::<AppState>();
    let (tr, build) = {
        let s = st.settings.read().unwrap();
        (s.lang == Lang::Tr, s.assistant_build.clone())
    };
    let key = read_key().unwrap_or_default();
    let q = question.trim();
    if q.is_empty() {
        return Err(String::new());
    }
    let asst = app.state::<Assistant>();
    let mut history = asst.history.lock().await;
    assistant::trim_history(&mut history, KEEP_QUESTIONS);
    let before = history.len();
    history.push(assistant::user_message(q, tr, &build));
    let local = Local { st: &st };
    let app2 = app.clone();
    let progress = move |step: &str| {
        let _ = app2.emit("assistant-progress", step);
    };
    match assistant::ask(&key, &mut history, &local, &progress).await {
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

#[cfg(test)]
mod tests {
    use super::slim_recipe;
    use serde_json::json;

    #[test]
    fn slim_recipe_rounds_and_trims() {
        let v = json!({
            "base": "Secured Leather Bracers",
            "total_ex": 8699.3218,
            "shopping": (0..20).map(|i| json!({"item": i})).collect::<Vec<_>>(),
            "targets": [{"text": "+2 to Level of all Projectile Skills", "kind": "normal", "family": "Marksman:x", "tier": 1, "tiers": 2}],
            "steps": [{"title": "Base"}]
        });
        let s = slim_recipe(v, 180.0);
        assert_eq!(s["total_ex"], 8699.3);
        assert_eq!(s["total_div"], 48.33);
        assert_eq!(s["shopping"].as_array().unwrap().len(), 15);
        assert!(s["targets"][0].get("family").is_none() && s["targets"][0]["tier"] == 1);
        assert_eq!(s["steps"][0]["title"], "Base");
    }
}
