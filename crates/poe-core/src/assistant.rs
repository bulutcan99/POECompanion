//! The optional AI assistant: a Claude agent that answers a player's questions.
//!
//! It runs only with the user's own Anthropic API key and only when they ask something. It can search the web
//! (a curated list of PoE sites, server-side tool) and call four local tools that read the app's own data:
//! live prices, the last analysed item, the craft route engine and the built-in guides. Rust has no official Anthropic SDK, so this
//! speaks the Messages API over HTTP.

use serde::Serialize;
use serde_json::{json, Value};

pub const MODEL: &str = "claude-opus-5-5";
const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2026-10-21";
/// Server-side refusal fallback ("default" routing).
const BETA: &str = "server-side-fallback-2026-07-01";
/// Cap on model turns per question (tool calls and pause_turn resumes).
const MAX_TURNS: usize = 8;

/// Sites the web search may use: the wiki, economy and guide sites, official news and videos.
/// A site that blocks Anthropic's crawler (reddit.com does) makes the API refuse the whole request, so none belongs here.
pub const SEARCH_DOMAINS: &[&str] =
    &["poe2wiki.net", "poe2db.tw", "poe.ninja", "pathofexile.com", "maxroll.gg", "mobalytics.gg", "poe-vault.com", "youtube.com"];

const SYSTEM_EN: &str = "You are the coach inside PoE Companion, a free desktop helper for Path of Exile 2 (version 1.0). \
Your job is to help newer players play like experienced ones: crafting, making currency, endgame and atlas progression, \
leveling, builds and judging loot.

How to answer:
- Answer in the user's language (Turkish or English, as they write). Keep game terms (item, mod, currency, skill names) in English.
- Be concrete and short: the answer first, then the steps. Use short lists. No filler.
- Game facts change between patches. For anything about the current meta, prices, builds or patch changes, search the web \
and prefer sources about PoE2 1.0; say when a source is older or unsure. Never present a guess as fact.
- For prices use the price_lookup tool (live poe.ninja prices the app already has) before searching.
- When the question is about the user's item, call current_item first.
- The starts field of craft_recipe lists what to buy to start from; worth_ex is the most to pay for it. Say which one to \
look at first; the Craft tab has a trade link for each.
- For how-do-I-craft questions, call craft_recipe and build the answer on its steps, odds and costs instead of \
guessing or copying a web guide. Its numbers come from the game data; quote them. Say the total is an average (luck moves it \
both ways) and, when a trade link is given, remind the user that buying the finished item may be cheaper.
- When the player's build is given, fit the advice to it (defences, damage type, budget); don't ask for it again.
- The app has built-in guides (farming, endgame, leveling, loot); call guide_search to use them and say so.
- Stay within GGG's rules: never suggest bots, macros that automate gameplay, memory reading or real-money trading.";

#[derive(Debug, Clone, Serialize, Default)]
pub struct Answer {
    pub text: String,
    pub sources: Vec<Source>,
    /// Tools the model used, for the "how I got this" line.
    pub used: Vec<String>,
    pub refused: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// The local tools the model can call. The app supplies the answers.
pub trait LocalTools: Sync {
    fn price_lookup(&self, names: &[String]) -> Value;
    fn current_item(&self) -> Value;
    fn guide_search(&self, query: &str) -> Value;
    /// The app's craft route for an item text ("" = the last copied item).
    fn craft_recipe(&self, item_text: &str) -> Value;
}

/// The sites a 400 answer names as closed to Anthropic's crawler ("...not accessible to our user agent: ['reddit.com']...").
fn blocked_sites(message: &str) -> Vec<&'static str> {
    let Some((_, rest)) = message.split_once("not accessible to our user agent") else { return Vec::new() };
    let list = rest.split(']').next().unwrap_or("");
    let named: Vec<&str> = list.split(['\'', '"']).collect();
    SEARCH_DOMAINS.iter().copied().filter(|d| named.contains(d)).collect()
}

fn tools(blocked: &[&str]) -> Value {
    let sites: Vec<&str> = SEARCH_DOMAINS.iter().copied().filter(|d| !blocked.contains(d)).collect();
    json!([
        {
            "type": "web_search_20260318",
            "name": "web_search",
            "max_uses": 5,
            "allowed_domains": sites
        },
        {
            "name": "price_lookup",
            "description": "Live prices from poe.ninja that the app has cached, in Exalted Orbs (ex) and Divine Orbs (div). Give exact item or currency names as the game writes them, e.g. 'Divine Orb', 'Omen of Sinistral Exaltation', 'Breach Splinter'. Returns null for names it doesn't know.",
            "strict": true,
            "input_schema": {
                "type": "object",
                "properties": { "names": { "type": "array", "items": { "type": "string" } } },
                "required": ["names"],
                "additionalProperties": false
            }
        },
        {
            "name": "current_item",
            "description": "The item the user last copied into the app, with the app's analysis: base, item level, mods with tier and roll, the sell/craft verdict, the next craft steps with odds and cost. Returns null when there is none.",
            "strict": true,
            "input_schema": { "type": "object", "properties": {}, "required": [], "additionalProperties": false }
        },
        {
            "name": "craft_recipe",
            "description": "The app's own craft route for a finished (target) item: every step in order (base, essences, omens, bones, exalts…) with the chance of each step, expected tries, expected cost in ex, what to do on a miss, the shopping list, the total average cost and a trade search link for buying the finished item instead. Odds come from the game's mod weights and match Craft of Exile. Pass item_text \"\" for the item the user last copied. Otherwise pass an item in the game's copy format, for example:\nItem Class: Gloves\nRarity: Rare\nDoom Grasp\nSecured Leather Bracers\n--------\nItem Level: 82\n--------\n+2 to Level of all Projectile Skills\n+(30-35)% to Fire Resistance\nUse real base names and real mod texts; ranges or exact values both work. Returns an error text when the base or mods are not recognised.",
            "strict": true,
            "input_schema": {
                "type": "object",
                "properties": { "item_text": { "type": "string" } },
                "required": ["item_text"],
                "additionalProperties": false
            }
        },
        {
            "name": "guide_search",
            "description": "Search the app's built-in, sourced guides for PoE2 1.0: farming strategies, endgame/atlas checklist, map mods to avoid, leveling per act, beginner builds, loot and item value rules. Returns the best matching entries with their sources.",
            "strict": true,
            "input_schema": {
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"],
                "additionalProperties": false
            }
        }
    ])
}

/// The request body. Kept deterministic (system and tools never change) so the prompt cache hits.
/// `blocked` leaves out search sites the API refused.
pub fn request_body(messages: &[Value], blocked: &[&str]) -> Value {
    json!({
        "model": MODEL,
        "max_tokens": 16000,
        "system": SYSTEM_EN,
        "tools": tools(blocked),
        "output_config": { "effort": "medium" },
        "cache_control": { "type": "ephemeral" },
        "fallbacks": "default",
        "messages": messages
    })
}

/// A user turn; the app's own notes (the UI language, the player's build as they described it) go first.
pub fn user_message(question: &str, lang_tr: bool, build: &str) -> Value {
    let mut note = String::from(if lang_tr { "(UI language: Turkish)" } else { "(UI language: English)" });
    let build = build.trim();
    if !build.is_empty() {
        let b: String = build.chars().take(400).collect();
        note.push_str(&format!("\n(The player's build, in their words: {b})"));
    }
    json!({ "role": "user", "content": [ { "type": "text", "text": format!("{note}\n\n{question}") } ] })
}

#[derive(Debug)]
pub enum AskError {
    NoKey,
    Auth,
    RateLimited,
    Overloaded,
    Http(String),
    Api(u16, String),
}

impl AskError {
    pub fn message(&self, tr: bool) -> String {
        match (self, tr) {
            (AskError::NoKey, true) => "Önce Ayarlar → AI asistan bölümüne API anahtarını gir.".into(),
            (AskError::NoKey, false) => "Add your API key in Settings → AI assistant first.".into(),
            (AskError::Auth, true) => "API anahtarı geçersiz ya da iptal edilmiş.".into(),
            (AskError::Auth, false) => "The API key is invalid or revoked.".into(),
            (AskError::RateLimited, true) => "Hız sınırına takıldın; biraz bekleyip tekrar dene.".into(),
            (AskError::RateLimited, false) => "Rate limited; wait a little and try again.".into(),
            (AskError::Overloaded, true) => "Claude şu an çok yoğun; birazdan tekrar dene.".into(),
            (AskError::Overloaded, false) => "Claude is overloaded right now; try again shortly.".into(),
            (AskError::Http(e), true) => format!("Bağlantı hatası: {e}"),
            (AskError::Http(e), false) => format!("Connection error: {e}"),
            (AskError::Api(s, m), _) => format!("API {s}: {m}"),
        }
    }
}

async fn post(client: &reqwest::Client, key: &str, body: &Value) -> Result<Value, AskError> {
    let res = client
        .post(API_URL)
        .header("x-api-key", key)
        .header("anthropic-version", API_VERSION)
        .header("anthropic-beta", BETA)
        .json(body)
        .send()
        .await
        .map_err(|e| AskError::Http(e.to_string()))?;
    let status = res.status().as_u16();
    let v: Value = res.json().await.map_err(|e| AskError::Http(e.to_string()))?;
    match status {
        200 => Ok(v),
        401 | 403 => Err(AskError::Auth),
        429 => Err(AskError::RateLimited),
        529 => Err(AskError::Overloaded),
        s => Err(AskError::Api(s, v["error"]["message"].as_str().unwrap_or("").chars().take(300).collect())),
    }
}

fn run_tool(name: &str, input: &Value, local: &dyn LocalTools) -> Value {
    match name {
        "price_lookup" => {
            let names: Vec<String> =
                input["names"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default();
            local.price_lookup(&names)
        }
        "current_item" => local.current_item(),
        "guide_search" => local.guide_search(input["query"].as_str().unwrap_or("")),
        "craft_recipe" => local.craft_recipe(input["item_text"].as_str().unwrap_or("")),
        other => json!({ "error": format!("unknown tool {other}") }),
    }
}

/// The web searches of one model turn, as "web: <query>".
fn report_searches(content: &[Value], progress: &(dyn Fn(&str) + Sync)) {
    for b in content.iter().filter(|b| b["type"] == "server_tool_use") {
        if let Some(q) = b["input"]["query"].as_str() {
            progress(&format!("web: {q}"));
        }
    }
}

/// Text and web sources of one assistant message.
fn collect(content: &[Value], out: &mut Answer) {
    for b in content {
        match b["type"].as_str() {
            Some("text") => {
                out.text.push_str(b["text"].as_str().unwrap_or(""));
                for c in b["citations"].as_array().into_iter().flatten() {
                    if let Some(url) = c["url"].as_str() {
                        let s = Source { title: c["title"].as_str().unwrap_or(url).to_string(), url: url.to_string() };
                        if !out.sources.contains(&s) {
                            out.sources.push(s);
                        }
                    }
                }
            }
            Some("server_tool_use") => {
                if let Some(q) = b["input"]["query"].as_str() {
                    out.used.push(format!("web: {q}"));
                }
            }
            _ => {}
        }
    }
}

/// Runs one question to its answer. `history` holds the whole conversation (full content blocks, so thinking,
/// search results and fallback blocks are sent back unchanged) and grows with this turn.
/// `progress` hears each tool the model used, between model turns (for the "searching…" line while it works).
pub async fn ask(
    key: &str,
    history: &mut Vec<Value>,
    local: &dyn LocalTools,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<Answer, AskError> {
    if key.trim().is_empty() {
        return Err(AskError::NoKey);
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(240))
        .user_agent(concat!("poe-companion/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AskError::Http(e.to_string()))?;
    let mut answer = Answer::default();
    let mut blocked: Vec<&str> = Vec::new();
    for _ in 0..MAX_TURNS {
        let resp = match post(&client, key, &request_body(history, &blocked)).await {
            // a site closed its doors since this version came out: search the others
            Err(AskError::Api(400, m)) if blocked.is_empty() && !blocked_sites(&m).is_empty() => {
                blocked = blocked_sites(&m);
                post(&client, key, &request_body(history, &blocked)).await?
            }
            r => r?,
        };
        let content = resp["content"].as_array().cloned().unwrap_or_default();
        history.push(json!({ "role": "assistant", "content": content }));
        match resp["stop_reason"].as_str() {
            // the server paused its own tool loop: send the history back as is and it resumes
            Some("pause_turn") => {
                report_searches(&content, progress);
                continue;
            }
            Some("tool_use") => {
                report_searches(&content, progress);
                collect(&content, &mut answer);
                let results: Vec<Value> = content
                    .iter()
                    .filter(|b| b["type"] == "tool_use")
                    .map(|b| {
                        let name = b["name"].as_str().unwrap_or("");
                        progress(name);
                        answer.used.push(name.to_string());
                        let out = run_tool(name, &b["input"], local);
                        json!({ "type": "tool_result", "tool_use_id": b["id"], "content": out.to_string() })
                    })
                    .collect();
                history.push(json!({ "role": "user", "content": results }));
            }
            Some("refusal") => {
                answer.refused = true;
                collect(&content, &mut answer);
                return Ok(answer);
            }
            _ => {
                collect(&content, &mut answer);
                return Ok(answer);
            }
        }
    }
    answer.text.push_str("\n\n(…)");
    Ok(answer)
}

/// Drops the oldest exchanges when the conversation gets long, cutting only at a user question so tool calls
/// and their results stay together.
pub fn trim_history(history: &mut Vec<Value>, keep_questions: usize) {
    let starts: Vec<usize> = history
        .iter()
        .enumerate()
        .filter(|(_, m)| m["role"] == "user" && m["content"].as_array().is_some_and(|c| c.iter().any(|b| b["type"] == "text")))
        .map(|(i, _)| i)
        .collect();
    if starts.len() > keep_questions {
        let cut = starts[starts.len() - keep_questions];
        history.drain(..cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;
    impl LocalTools for Fake {
        fn price_lookup(&self, names: &[String]) -> Value {
            json!({ "n": names.len() })
        }
        fn current_item(&self) -> Value {
            Value::Null
        }
        fn guide_search(&self, q: &str) -> Value {
            json!({ "q": q })
        }
        fn craft_recipe(&self, t: &str) -> Value {
            json!({ "t": t })
        }
    }

    #[test]
    fn body_is_stable_and_has_tools() {
        let m = vec![user_message("hi", false, "")];
        let a = request_body(&m, &[]).to_string();
        assert_eq!(a, request_body(&m, &[]).to_string());
        let b = request_body(&m, &[]);
        assert_eq!(b["model"], MODEL);
        let names: Vec<&str> = b["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["web_search", "price_lookup", "current_item", "craft_recipe", "guide_search"]);
        assert!(b.get("thinking").is_none() && b.get("temperature").is_none());
    }

    #[test]
    fn a_site_that_blocks_the_crawler_is_left_out() {
        let msg = |d: &str| {
            format!("The following domains are not accessible to our user agent: [{d}]. Read more: https://support.anthropic.com/")
        };
        assert_eq!(blocked_sites(&msg("'youtube.com', 'maxroll.gg'")), ["maxroll.gg", "youtube.com"]);
        assert!(blocked_sites("messages: youtube.com is not a role").is_empty());
        let sites = request_body(&[], &["youtube.com"])["tools"][0]["allowed_domains"].clone();
        assert_eq!(sites.as_array().unwrap().len(), SEARCH_DOMAINS.len() - 1);
        assert!(!sites.to_string().contains("youtube.com"));
        assert!(!SEARCH_DOMAINS.contains(&"reddit.com"));
    }

    #[test]
    fn tools_dispatch() {
        assert_eq!(run_tool("price_lookup", &json!({"names":["a","b"]}), &Fake)["n"], 2);
        assert_eq!(run_tool("guide_search", &json!({"query":"breach"}), &Fake)["q"], "breach");
        assert_eq!(run_tool("craft_recipe", &json!({"item_text":""}), &Fake)["t"], "");
        assert!(run_tool("nope", &json!({}), &Fake)["error"].is_string());
    }

    #[test]
    fn collects_text_and_unique_citations() {
        let content = vec![
            json!({"type":"server_tool_use","input":{"query":"breach farm 1.0"}}),
            json!({"type":"text","text":"Run Breach. ","citations":[{"url":"https://x/a","title":"A"},{"url":"https://x/a","title":"A"}]}),
            json!({"type":"text","text":"Done."}),
        ];
        let mut a = Answer::default();
        collect(&content, &mut a);
        assert_eq!(a.text, "Run Breach. Done.");
        assert_eq!(a.sources.len(), 1);
        assert_eq!(a.used, ["web: breach farm 1.0"]);
    }

    #[test]
    fn trim_keeps_whole_exchanges() {
        let mut h = vec![
            user_message("q1", true, ""),
            json!({"role":"assistant","content":[{"type":"tool_use","id":"t","name":"current_item","input":{}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"t","content":"null"}]}),
            json!({"role":"assistant","content":[{"type":"text","text":"a1"}]}),
            user_message("q2", true, "Gas Arrow Infiltrator"),
            json!({"role":"assistant","content":[{"type":"text","text":"a2"}]}),
        ];
        trim_history(&mut h, 1);
        assert_eq!(h.len(), 2);
        assert!(h[0]["content"][0]["text"].as_str().unwrap().ends_with("q2"));
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn reports_web_searches() {
        let seen = Mutex::new(Vec::new());
        let content =
            vec![json!({"type":"server_tool_use","name":"web_search","input":{"query":"breach 1.0"}}), json!({"type":"text","text":"x"})];
        report_searches(&content, &|s: &str| seen.lock().unwrap().push(s.to_string()));
        assert_eq!(*seen.lock().unwrap(), ["web: breach 1.0"]);
    }
}
