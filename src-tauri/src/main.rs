#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod applog;
mod assistant_cmd;
mod gamelog;
mod ocr;
mod selftest;
mod settings;
mod updater;
mod worn;

use poe_core::{advisor, craft, data, guide, moddb, parser, prices, trade};
use serde::Serialize;
use settings::Settings;
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// How often prices are refreshed from poe.ninja.
const REFRESH_EVERY: Duration = Duration::from_secs(15 * 60);
pub const REPO: &str = "https://github.com/bulutcan99/POECompanion";

struct AppState {
    prices: RwLock<prices::PriceDb>,
    last_error: RwLock<Option<String>>,
    recipes: Vec<data::Recipe>,
    families: Vec<data::Family>,
    mechanics: Vec<data::Mechanic>,
    data_warnings: Vec<String>,
    data_dir: Option<PathBuf>,
    moddb: moddb::ModDb,
    knowledge: craft::Knowledge,
    trade: trade::TradeStats,
    guides: guide::Guides,
    settings: RwLock<Settings>,
    /// Registered shortcuts: (item, mechanics)
    /// Item, mechanics and assistant shortcuts.
    /// The assistant's is optional: an old install's key may clash with it, or another app may hold it.
    hotkeys: RwLock<Option<Hotkeys>>,
    /// Last analysed item text, so a new target can re-run the analysis.
    last_text: RwLock<Option<String>>,
    /// The items the player wears, to compare a copied one with.
    worn: RwLock<worn::Worn>,
}

#[derive(Clone, Serialize)]
struct AnalysisEvent {
    analysis: Option<advisor::Analysis>,
    error: Option<String>,
}

fn analyze_str(text: &str, archetype: Option<&str>, state: &AppState) -> Result<advisor::Analysis, String> {
    let text = &poe_core::turkish::to_english(text);
    let item = parser::parse(text)?;
    *state.last_text.write().unwrap() = Some(text.to_string());
    let db = state.prices.read().map_err(|e| e.to_string())?;
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    let league = if db.league.is_empty() { "Standard".to_string() } else { db.league.clone() };
    let ex = advisor::Extras { craft: Some(&cx), archetype, trade: Some((&state.trade, league.as_str())) };
    let mut a = advisor::analyze(item, &db, &data::all_recipes(&state.recipes, &state.families, &db), &state.mechanics, &ex);
    let profile = poe_core::waystone::Profile { es: st.waystone_es, uncapped: st.waystone_uncapped };
    a.waystone = poe_core::waystone::check(text, st.lang, profile, &st.waystone_marks);
    if a.wearable {
        let w = state.worn.read().unwrap();
        a.compare = worn::against(&w, &a.item.item_class, text);
        a.swap = worn::swap(&w, &a.item.item_class, text);
        a.weapon = poe_core::compare::weapon_dps(text);
    }
    if a.waystone.is_some() {
        // gear advice (copy with Ctrl+Alt+C, craft steps, trade) doesn't apply to a Waystone
        a.warnings.clear();
        a.craft = None;
        a.suggestions.clear();
        a.trade_url = None;
    }
    Ok(a)
}

fn read_clipboard() -> Result<String, String> {
    arboard::Clipboard::new().and_then(|mut c| c.get_text()).map_err(|e| format!("Pano okunamadı / clipboard unreadable: {e}"))
}

fn status(state: &AppState) -> prices::PriceStatus {
    let db = state.prices.read().unwrap();
    prices::PriceStatus::from_db(&db, state.last_error.read().unwrap().clone())
}

#[tauri::command]
fn analyze_text(text: String, archetype: Option<String>, state: State<'_, AppState>) -> Result<advisor::Analysis, String> {
    analyze_str(&text, archetype.as_deref(), &state)
}

#[tauri::command]
fn analyze_clipboard(state: State<'_, AppState>) -> Result<advisor::Analysis, String> {
    analyze_str(&read_clipboard()?, None, &state)
}

/// Re-analyses the last item against another target (archetype).
#[tauri::command]
fn reanalyze(archetype: Option<String>, state: State<'_, AppState>) -> Result<advisor::Analysis, String> {
    let text = state.last_text.read().unwrap().clone().ok_or("Önce bir item analiz edin.")?;
    analyze_str(&text, archetype.as_deref(), &state)
}

#[tauri::command]
fn get_mechanics(state: State<'_, AppState>) -> Vec<data::MechanicView> {
    let db = state.prices.read().unwrap();
    data::build_views(&state.mechanics, &db)
}

#[tauri::command]
fn get_opportunities(state: State<'_, AppState>) -> Vec<advisor::RecipeResult> {
    let db = state.prices.read().unwrap();
    advisor::opportunities(&data::all_recipes(&state.recipes, &state.families, &db), &db)
}

#[derive(Serialize)]
struct ClassEntry {
    class: String,
    bases: Vec<(String, u32)>,
    archetypes: Vec<craft::ArchetypeRef>,
}

fn class_entries(state: &AppState) -> Vec<ClassEntry> {
    let lang = state.settings.read().unwrap().lang;
    state
        .moddb
        .bases_by_class()
        .into_iter()
        .filter_map(|(class, bases)| {
            let archetypes: Vec<craft::ArchetypeRef> = state
                .knowledge
                .archetypes_for(&class)
                .into_iter()
                .map(|a| craft::ArchetypeRef { id: a.id.clone(), name: a.name.get(lang), score: 0 })
                .collect();
            (!archetypes.is_empty()).then_some(ClassEntry { class, bases, archetypes })
        })
        .collect()
}

/// For the craft planner: classes that have a target, with their bases and targets.
#[tauri::command]
fn craft_classes(state: State<'_, AppState>) -> Vec<ClassEntry> {
    class_entries(&state)
}

#[tauri::command]
fn plan_base(base: String, ilvl: u32, archetype: Option<String>, state: State<'_, AppState>) -> Result<craft::BasePlan, String> {
    let db = state.prices.read().unwrap();
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    craft::plan_for_base(&base, ilvl.clamp(1, 100), archetype.as_deref(), &cx).ok_or_else(|| format!("Base bulunamadı: {base}"))
}

/// Route from a white base to the target item in `text` (Ctrl+C text, or text rebuilt from a screenshot).
#[tauri::command]
fn recipe_text(
    text: String,
    optional: Option<Vec<String>>,
    exclude: Option<Vec<String>>,
    fracture: Option<String>,
    state: State<'_, AppState>,
) -> Result<RecipeOut, String> {
    recipe_for(&text, &optional.unwrap_or_default(), &exclude.unwrap_or_default(), fracture.as_deref(), &state)
}

/// The craft route for an item text (also the assistant's craft_recipe tool).
/// `exclude`: currencies the player won't use (doesn't have, won't buy); the route goes around them where it can.
/// `fracture`: the target mod the starting base already has fractured.
fn recipe_for(text: &str, optional: &[String], exclude: &[String], fracture: Option<&str>, state: &AppState) -> Result<RecipeOut, String> {
    let mut item = parser::parse(&poe_core::turkish::to_english(text))?;
    if let Some(f) = fracture.and_then(|f| craft::start::with_fracture(&item, f)) {
        item = f;
    }
    let db = state.prices.read().map_err(|e| e.to_string())?;
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    let recipe = craft::recipe::recipe_without(&item, &cx, optional, exclude)
        .ok_or_else(|| "Base tanınmadı ya da bu item craft edilemez / unknown base or not a craftable item".to_string())?;
    // the finished item on trade: buying it is often cheaper than crafting it
    let lines: Vec<&str> = recipe
        .targets
        .iter()
        .filter(|t| t.kind != "optional" && t.kind != "unknown")
        .map(|t| t.text.lines().next().unwrap_or(""))
        .collect();
    let league = if db.league.is_empty() { "Standard".to_string() } else { db.league.clone() };
    let trade_url = Some(trade::search_lines(&recipe.base, &recipe.class, &lines, &league, &state.trade));
    let starts = craft::start::options(&item, &cx, optional, exclude, &recipe)
        .into_iter()
        .map(|s| StartOut { trade_url: trade::search_start(&recipe.base, &recipe.class, &s.search, &league, &state.trade), start: s })
        .collect();
    Ok(RecipeOut { recipe, trade_url, starts })
}

/// Rework tool: the mods on a rare item and what it could have instead.
#[tauri::command]
fn rework_slots(text: String, state: State<'_, AppState>) -> Result<craft::rework::Slots, String> {
    let item = parser::parse(&poe_core::turkish::to_english(&text))?;
    let db = state.prices.read().map_err(|e| e.to_string())?;
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    craft::rework::slots(&item, &cx)
}

/// Rework tool: the cheapest way from the item in `text` to one with the kept and the wanted mods. Off the main thread:
/// a hard wish takes a moment to solve.
#[tauri::command(async)]
fn rework_route(
    text: String,
    keep: Vec<usize>,
    want: Vec<String>,
    exclude: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<ReworkOut, String> {
    let item = parser::parse(&poe_core::turkish::to_english(&text))?;
    // a copy: a price refresh must not wait for the route
    let db = state.prices.read().map_err(|e| e.to_string())?.clone();
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    let route = craft::rework::route(&item, &cx, &keep, &want, &exclude.unwrap_or_default())?;
    let league = if db.league.is_empty() { "Standard".to_string() } else { db.league.clone() };
    let lines: Vec<&str> = route.targets.iter().map(|t| t.lines().next().unwrap_or("")).collect();
    let trade_url = Some(trade::search_lines(&route.base, &route.class, &lines, &league, &state.trade));
    Ok(ReworkOut { route, trade_url })
}

#[derive(Serialize)]
struct ReworkOut {
    #[serde(flatten)]
    route: craft::rework::Rework,
    trade_url: Option<String>,
}

/// A way to start the craft, with its trade search.
#[derive(Serialize)]
struct StartOut {
    #[serde(flatten)]
    start: craft::start::StartItem,
    trade_url: Option<String>,
}

#[derive(Serialize)]
struct RecipeOut {
    #[serde(flatten)]
    recipe: craft::recipe::Recipe,
    trade_url: Option<String>,
    starts: Vec<StartOut>,
}

#[derive(Serialize)]
struct OcrOut {
    /// Item text for the recipe box: rebuilt when a base was found, else the raw OCR lines to fix by hand.
    text: String,
    found: bool,
}

async fn ocr_to_text(img: image::RgbaImage, state: &AppState) -> Result<OcrOut, String> {
    let raws = tokio::task::spawn_blocking(move || ocr::recognize_passes(&img)).await.map_err(|e| e.to_string())??;
    Ok(match craft::recipe::item_text_from_ocr_passes(&raws, &state.moddb) {
        Some(text) => OcrOut { text, found: true },
        None => OcrOut { text: raws.into_iter().next().unwrap_or_default(), found: false },
    })
}

/// Reads a screenshot file the user picked or pasted (base64 PNG/JPEG/BMP/WebP).
#[tauri::command]
async fn ocr_image(data: String, state: State<'_, AppState>) -> Result<OcrOut, String> {
    use base64::Engine;
    let b64 = data.split_once(',').map_or(data.as_str(), |(_, b)| b);
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| format!("base64: {e}"))?;
    let img = ocr::decode(&bytes)?;
    ocr_to_text(img, &state).await
}

/// Reads the image on the clipboard (a screenshot taken with Win+Shift+S, for example).
#[tauri::command]
async fn ocr_clipboard(state: State<'_, AppState>) -> Result<OcrOut, String> {
    let img = arboard::Clipboard::new()
        .and_then(|mut c| c.get_image())
        .map_err(|_| "Panoda görüntü yok / no image on the clipboard".to_string())?;
    let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned()).ok_or("bad clipboard image")?;
    ocr_to_text(rgba, &state).await
}

#[tauri::command]
fn price_status(state: State<'_, AppState>) -> prices::PriceStatus {
    status(&state)
}

#[tauri::command]
fn data_info(state: State<'_, AppState>) -> serde_json::Value {
    serde_json::json!({
        "data_dir": state.data_dir.as_ref().map(|p| p.display().to_string()),
        "log_path": applog::path().map(|p| p.display().to_string()),
        "warnings": state.data_warnings,
        "bases": state.moddb.base_count(),
        "version": env!("CARGO_PKG_VERSION"),
        "repo": REPO,
    })
}

/// Text for bug reports: versions, Windows, data counts and the last log lines. No paths with the user name.
#[tauri::command]
fn diagnostics(state: State<'_, AppState>) -> String {
    let st = status(&state);
    let s = state.settings.read().unwrap().clone();
    let mut out = vec![
        format!("PoE Companion {}", env!("CARGO_PKG_VERSION")),
        format!("OS: {} {}", std::env::consts::OS, std::env::consts::ARCH),
        format!("Language: {:?}, league setting: {:?}", s.lang, s.league),
        format!("Prices: league={} entries={} error={:?}", st.league, st.count, st.error),
        format!("Mod DB bases: {}", state.moddb.base_count()),
        format!("Data warnings: {}", state.data_warnings.len()),
        String::new(),
        "Last log lines:".into(),
    ];
    out.extend(applog::tail(40));
    let text = out.join("\n");
    // hide the Windows user name if a path slipped into a log line
    match std::env::var("USERNAME") {
        Ok(u) if !u.is_empty() => text.replace(&u, "<user>"),
        _ => text,
    }
}

#[tauri::command]
fn open_log_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = applog::path().and_then(|p| p.parent().map(|d| d.to_path_buf())).ok_or("Log klasörü yok.")?;
    app.opener().open_path(dir.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
async fn save_settings(new: Settings, app: AppHandle) -> Result<Settings, String> {
    // Validate the shortcuts first; on an error nothing changes.
    let keys = parse_hotkeys(&new, true)?;
    let state = app.state::<AppState>();
    let old = state.settings.read().unwrap().clone();
    register_hotkeys(&app, keys)?;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(new.always_on_top);
    }
    if let Some(d) = &state.data_dir {
        settings::save(d, &new)?;
    }
    *state.settings.write().unwrap() = new.clone();
    applog::info("settings saved");
    if old.league != new.league {
        do_refresh(&app).await;
    }
    Ok(new)
}

/// The Waystone check's build profile, saved without touching the shortcuts.
#[tauri::command]
fn set_waystone_profile(es: bool, uncapped: bool, state: State<'_, AppState>) -> Result<Settings, String> {
    let mut s = state.settings.write().unwrap();
    s.waystone_es = es;
    s.waystone_uncapped = uncapped;
    if let Some(d) = &state.data_dir {
        settings::save(d, &s)?;
    }
    Ok(s.clone())
}

/// Marks a Waystone modifier as "deadly" or "ok" for this player; anything else takes the mark away.
#[tauri::command]
fn mark_waystone_mod(id: String, mark: String, state: State<'_, AppState>) -> Result<Settings, String> {
    let mut s = state.settings.write().unwrap();
    if poe_core::waystone::is_mark(&id, &mark) {
        s.waystone_marks.insert(id, mark);
    } else {
        s.waystone_marks.remove(&id);
    }
    if let Some(d) = &state.data_dir {
        settings::save(d, &s)?;
    }
    Ok(s.clone())
}

/// The modifiers the Waystone search builder offers.
#[tauri::command]
fn waystone_options(state: State<'_, AppState>) -> Vec<poe_core::waystone::SearchOption> {
    let s = state.settings.read().unwrap().clone();
    let profile = poe_core::waystone::Profile { es: s.waystone_es, uncapped: s.waystone_uncapped };
    poe_core::waystone::search_options(profile, &s.waystone_marks)
}

/// Saves the last analysed item as the one worn in its slot.
#[tauri::command]
fn wear_last(state: State<'_, AppState>) -> Result<Vec<worn::WornItem>, String> {
    let text = state.last_text.read().unwrap().clone().ok_or("Önce bir item analiz edin.")?;
    let mut w = state.worn.write().unwrap();
    worn::wear(&mut w, &text)?;
    worn::save(state.data_dir.as_deref(), &w)?;
    Ok(worn::list(&w))
}

/// The resistances of the worn items and the slots with nothing saved.
#[tauri::command]
fn gear_totals(state: State<'_, AppState>) -> poe_core::gear::Totals {
    worn::totals(&state.worn.read().unwrap())
}

#[tauri::command]
fn worn_items(state: State<'_, AppState>) -> Vec<worn::WornItem> {
    let w = state.worn.read().unwrap();
    worn::list(&w)
}

#[tauri::command]
fn remove_worn(class: String, index: usize, state: State<'_, AppState>) -> Result<Vec<worn::WornItem>, String> {
    let mut w = state.worn.write().unwrap();
    worn::remove(&mut w, &class, index);
    worn::save(state.data_dir.as_deref(), &w)?;
    Ok(worn::list(&w))
}

#[derive(Serialize)]
struct GameProgress {
    on: bool,
    /// The game's log file was found.
    found: bool,
    place: Option<poe_core::gamelog::Place>,
}

/// The act the player is in, from the end of the game's log. Reads nothing while the setting is off.
#[tauri::command]
async fn game_progress(app: AppHandle) -> GameProgress {
    if !app.state::<AppState>().settings.read().unwrap().game_log {
        return GameProgress { on: false, found: false, place: None };
    }
    GameProgress { on: true, found: gamelog::find().is_some(), place: gamelog::place() }
}

#[tauri::command]
fn set_game_log(on: bool, state: State<'_, AppState>) -> Result<Settings, String> {
    let mut s = state.settings.write().unwrap();
    s.game_log = on;
    if let Some(d) = &state.data_dir {
        settings::save(d, &s)?;
    }
    Ok(s.clone())
}

/// The build the assistant should know, saved without touching the shortcuts.
#[tauri::command]
fn set_assistant_build(build: String, state: State<'_, AppState>) -> Result<Settings, String> {
    let mut s = state.settings.write().unwrap();
    s.assistant_build = build.trim().chars().take(400).collect();
    if let Some(d) = &state.data_dir {
        settings::save(d, &s)?;
    }
    Ok(s.clone())
}

/// The "What's new" card: returns this version's changelog section once after an install or update.
#[tauri::command]
fn whats_new(state: State<'_, AppState>) -> Option<String> {
    let ver = env!("CARGO_PKG_VERSION");
    let mut s = state.settings.write().unwrap();
    if s.last_seen_version == ver {
        return None;
    }
    let first_run = s.last_seen_version.is_empty();
    s.last_seen_version = ver.to_string();
    if let Some(d) = &state.data_dir {
        let _ = settings::save(d, &s);
    }
    // a fresh install sees the onboarding card instead
    (!first_run).then(|| changelog_section(ver)).flatten()
}

const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

fn changelog_section(ver: &str) -> Option<String> {
    let head = format!("## {ver}");
    let mut lines = CHANGELOG.lines().skip_while(|l| !(l.starts_with(&head) && l[head.len()..].chars().next().is_none_or(|c| c == ' ')));
    lines.next()?;
    let body: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_string()).filter(|s| !s.is_empty())
}

#[tauri::command]
fn update_status(app: AppHandle) -> updater::UpdateStatus {
    updater::status(&app)
}

#[tauri::command]
async fn check_update(app: AppHandle) -> updater::UpdateStatus {
    updater::check(&app).await
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

#[tauri::command]
async fn list_leagues() -> Result<Vec<String>, String> {
    prices::leagues().await
}

#[tauri::command]
async fn refresh_prices(app: AppHandle) -> prices::PriceStatus {
    do_refresh(&app).await
}

/// Opens only the official trade site, poe.ninja, the wiki and this project's GitHub pages in the browser.
/// Source URLs named in the bundled data (craft routes, mechanics, recipes): the UI links them.
fn data_urls() -> &'static std::collections::HashSet<String> {
    static URLS: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    URLS.get_or_init(|| {
        let files = [
            include_str!("../../data/routes.json"),
            include_str!("../../data/mechanics.json"),
            include_str!("../../data/recipe_families.json"),
            include_str!("../../data/recipes.json"),
        ];
        files
            .iter()
            .flat_map(|f| f.split('"').filter(|s| s.starts_with("https://") && !s.contains(char::is_whitespace)))
            .map(String::from)
            .collect()
    })
}

#[tauri::command]
fn open_link(url: String, app: AppHandle) -> Result<(), String> {
    let allowed = [
        "https://www.pathofexile.com/trade2/",
        "https://poe.ninja/",
        "https://www.poe2wiki.net/",
        "https://poe2db.tw/us/",
        "https://github.com/bulutcan99/POECompanion",
    ];
    let cited = url.starts_with("https://")
        && (data_urls().contains(&url)
            || app.state::<assistant_cmd::Assistant>().sources.read().unwrap().contains(&url)
            || app.state::<AppState>().guides.has_url(&url));
    if !cited && !allowed.iter().any(|p| url.starts_with(p)) {
        return Err("Bu adres açılamaz.".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Live prices (in ex) for the given names; unknown names are left out.
#[tauri::command]
fn prices_for(names: Vec<String>, state: State<'_, AppState>) -> std::collections::HashMap<String, f64> {
    let db = state.prices.read().unwrap();
    names.into_iter().filter_map(|n| db.ex(&n).map(|v| (n, v))).collect()
}

/// One built-in guide (farming, endgame, leveling, loot) as JSON, for the Guide tab.
#[tauri::command]
fn get_guide(topic: String, state: State<'_, AppState>) -> Option<serde_json::Value> {
    state.guides.get(&topic).cloned()
}

#[tauri::command]
fn hide_window(window: tauri::WebviewWindow) {
    let _ = window.hide();
}

fn cache_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("prices-cache.json"))
}

async fn do_refresh(app: &AppHandle) -> prices::PriceStatus {
    let league = {
        let state = app.state::<AppState>();
        let l = state.settings.read().unwrap().league.clone();
        (!l.trim().is_empty()).then_some(l)
    };
    let result = prices::fetch_all(league).await;
    let state = app.state::<AppState>();
    match result {
        Ok(db) => {
            if let Some(p) = cache_path(app) {
                let _ = prices::save_cache(&p, &db);
            }
            applog::info(&format!("prices updated: {} ({} entries)", db.league, db.entries.len()));
            *state.prices.write().unwrap() = db;
            *state.last_error.write().unwrap() = None;
        }
        Err(e) => {
            applog::warn(&format!("price refresh failed: {e}"));
            *state.last_error.write().unwrap() = Some(e);
        }
    }
    let st = status(&state);
    let _ = app.emit("prices-updated", &st);
    st
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Item shortcut: reads the item copied in game (Ctrl+C) from the clipboard ONCE and analyses it.
fn on_item_hotkey(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ev = match read_clipboard().and_then(|t| analyze_str(&t, None, &state)) {
        Ok(a) => AnalysisEvent { analysis: Some(a), error: None },
        Err(e) => AnalysisEvent { analysis: None, error: Some(e) },
    };
    let _ = app.emit("analysis", ev);
    show_main(app);
}

/// Assistant shortcut: reads the clipboard ONCE; an item copied in game becomes the assistant's current item.
fn on_assistant_hotkey(app: &AppHandle) {
    let state = app.state::<AppState>();
    let base = read_clipboard().ok().and_then(|t| {
        let t = poe_core::turkish::to_english(&t);
        let item = parser::parse(&t).ok()?;
        *state.last_text.write().unwrap() = Some(t);
        Some(item.base_type.clone())
    });
    let _ = app.emit("assistant-open", base);
    show_main(app);
}

/// Item, mechanics and (optional) assistant shortcuts.
type Hotkeys = (Shortcut, Shortcut, Option<Shortcut>);

/// The shortcuts of the settings, all different. With `with_ai` false the assistant's is left out (startup
/// fallback, so a clash or a taken key there never costs the item shortcut).
fn parse_hotkeys(s: &Settings, with_ai: bool) -> Result<Hotkeys, String> {
    let item = settings::parse_hotkey(&s.hotkey_item)?;
    let mech = settings::parse_hotkey(&s.hotkey_mechanics)?;
    let ai = if with_ai && !s.hotkey_assistant.trim().is_empty() { Some(settings::parse_hotkey(&s.hotkey_assistant)?) } else { None };
    if item == mech || ai.is_some_and(|a| a == item || a == mech) {
        return Err("Kısayollar birbirinden farklı olmalı / shortcuts must differ.".into());
    }
    Ok((item, mech, ai))
}

#[derive(Serialize)]
struct HotkeyStatus {
    /// "item" | "mechanics" | "assistant"
    id: &'static str,
    combo: String,
    ok: bool,
}

/// Which of the saved shortcuts are really registered: another program may hold one, and startup then falls back.
fn hotkey_statuses(s: &Settings, active: Option<Hotkeys>) -> Vec<HotkeyStatus> {
    let (item, mech, ai) = match active {
        Some((item, mech, ai)) => (Some(item), Some(mech), ai),
        None => (None, None, None),
    };
    [("item", &s.hotkey_item, item), ("mechanics", &s.hotkey_mechanics, mech), ("assistant", &s.hotkey_assistant, ai)]
        .into_iter()
        // the assistant's shortcut is optional: an empty one isn't broken
        .filter(|(id, combo, _)| *id != "assistant" || !combo.trim().is_empty())
        .map(|(id, combo, key)| HotkeyStatus { id, combo: combo.clone(), ok: key.is_some() && settings::parse_hotkey(combo).ok() == key })
        .collect()
}

#[tauri::command]
fn hotkey_status(state: State<'_, AppState>) -> Vec<HotkeyStatus> {
    let active = *state.hotkeys.read().unwrap();
    let s = state.settings.read().unwrap().clone();
    hotkey_statuses(&s, active)
}

fn hotkey_list(h: &Hotkeys) -> Vec<Shortcut> {
    [Some(h.0), Some(h.1), h.2].into_iter().flatten().collect()
}

fn register_hotkeys(app: &AppHandle, keys: Hotkeys) -> Result<(), String> {
    let gs = app.global_shortcut();
    let state = app.state::<AppState>();
    let prev = *state.hotkeys.read().unwrap();
    for k in prev.iter().flat_map(hotkey_list) {
        let _ = gs.unregister(k);
    }
    let mut errors = Vec::new();
    for k in hotkey_list(&keys) {
        if let Err(e) = gs.register(k) {
            errors.push(format!("{k}: {e}"));
        }
    }
    if !errors.is_empty() {
        // put the old shortcuts back
        for k in hotkey_list(&keys) {
            let _ = gs.unregister(k);
        }
        for k in prev.iter().flat_map(hotkey_list) {
            let _ = gs.register(k);
        }
        return Err(format!("Kısayol kaydedilemedi (başka bir uygulama kullanıyor olabilir): {}", errors.join("; ")));
    }
    *state.hotkeys.write().unwrap() = Some(keys);
    Ok(())
}

fn main() {
    let selftest = std::env::var("PC_SELFTEST").ok();
    tauri::Builder::default()
        // a second start brings the open window forward instead of opening another copy
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let keys = *app.state::<AppState>().hotkeys.read().unwrap();
                    let Some((item, mech, ai)) = keys else { return };
                    if shortcut == &item {
                        on_item_hotkey(app);
                    } else if shortcut == &mech {
                        let _ = app.emit("open-tab", "mechanics");
                        show_main(app);
                    } else if ai.as_ref() == Some(shortcut) {
                        on_assistant_hotkey(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            // User data folder: recipes.json / mechanics.json placed here override the built-in ones.
            let data_dir = match std::env::var("PC_USERDATA") {
                Ok(d) => Some(PathBuf::from(d)),
                Err(_) => app.path().app_config_dir().ok(),
            };
            if let Some(d) = &data_dir {
                let _ = std::fs::create_dir_all(d);
            }
            applog::init(app.path().app_log_dir().ok());
            applog::info(&format!("started v{}", env!("CARGO_PKG_VERSION")));
            let (recipes, w1) = data::load_recipes(data_dir.as_deref());
            let (mechanics, w2) = data::load_mechanics(data_dir.as_deref());
            let (families, w3) = data::load_families(data_dir.as_deref());
            let cached = cache_path(app.handle()).and_then(|p| prices::load_cache(&p)).unwrap_or_default();
            let settings = settings::load(data_dir.as_deref());
            let moddb = moddb::ModDb::load_default().map_err(|e| format!("moddb: {e}"))?;
            let knowledge = craft::Knowledge::load()?;
            let trade = trade::TradeStats::load()?;
            let guides = guide::Guides::load()?;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_always_on_top(settings.always_on_top);
            }
            let hk_settings = settings.clone();
            let worn = worn::load(data_dir.as_deref());
            let warnings: Vec<String> = [w1, w2, w3].into_iter().flatten().collect();
            for w in &warnings {
                applog::warn(w);
            }
            app.manage(AppState {
                prices: RwLock::new(cached),
                last_error: RwLock::new(None),
                recipes,
                families,
                mechanics,
                data_warnings: warnings,
                data_dir,
                moddb,
                knowledge,
                trade,
                guides,
                settings: RwLock::new(settings),
                hotkeys: RwLock::new(None),
                last_text: RwLock::new(None),
                worn: RwLock::new(worn),
            });
            updater::init(app.handle());
            app.manage(assistant_cmd::Assistant::default());

            if let Some(out) = &selftest {
                selftest::run(app.handle().clone(), PathBuf::from(out));
                return Ok(());
            }

            // Fall back to the defaults when the saved shortcuts can't be registered.
            let handle = app.handle().clone();
            // all three; else the saved ones without the assistant's (an old install's key may clash with its default,
            // or another app holds it), so the item shortcut keeps working; else the defaults
            let attempts = [(&hk_settings, true), (&hk_settings, false), (&Settings::default(), false)];
            for (i, (s, ai)) in attempts.into_iter().enumerate() {
                match parse_hotkeys(s, ai).and_then(|k| register_hotkeys(&handle, k)) {
                    Ok(()) => break,
                    Err(e) if i < 2 => applog::warn(&format!("shortcut error: {e}")),
                    Err(e) => applog::error(&format!("default shortcuts failed too: {e}")),
                }
            }

            tauri::async_runtime::spawn(async move {
                loop {
                    do_refresh(&handle).await;
                    tokio::time::sleep(REFRESH_EVERY).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            analyze_text,
            analyze_clipboard,
            recipe_text,
            rework_slots,
            rework_route,
            set_waystone_profile,
            mark_waystone_mod,
            waystone_options,
            wear_last,
            worn_items,
            gear_totals,
            remove_worn,
            game_progress,
            set_game_log,
            set_assistant_build,
            ocr_image,
            ocr_clipboard,
            reanalyze,
            get_mechanics,
            get_opportunities,
            craft_classes,
            plan_base,
            price_status,
            data_info,
            diagnostics,
            open_log_dir,
            get_settings,
            save_settings,
            hotkey_status,
            whats_new,
            update_status,
            check_update,
            install_update,
            list_leagues,
            refresh_prices,
            open_link,
            hide_window,
            get_guide,
            prices_for,
            assistant_cmd::assistant_key_status,
            assistant_cmd::assistant_set_key,
            assistant_cmd::assistant_clear_key,
            assistant_cmd::assistant_reset,
            assistant_cmd::assistant_ask
        ])
        .run(tauri::generate_context!())
        .expect("failed to start PoE Companion");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An old install whose item key is the assistant's default: startup can still parse the rest without it.
    #[test]
    fn assistant_shortcut_clash_leaves_the_others() {
        let s = Settings { hotkey_item: "Ctrl+Shift+X".into(), ..Settings::default() };
        assert!(parse_hotkeys(&s, true).is_err());
        let (item, _, ai) = parse_hotkeys(&s, false).unwrap();
        assert_eq!(item, settings::parse_hotkey("Ctrl+Shift+X").unwrap());
        assert!(ai.is_none());
        assert!(parse_hotkeys(&Settings::default(), true).unwrap().2.is_some());
    }

    #[test]
    fn hotkey_status_names_the_ones_not_registered() {
        let s = Settings::default();
        let bad = |s: &Settings, active| hotkey_statuses(s, active).into_iter().filter(|h| !h.ok).map(|h| h.id).collect::<Vec<_>>();
        assert!(bad(&s, Some(parse_hotkeys(&s, true).unwrap())).is_empty());
        assert_eq!(bad(&s, Some(parse_hotkeys(&s, false).unwrap())), ["assistant"]);
        assert_eq!(bad(&s, None), ["item", "mechanics", "assistant"]);
        // startup fell back to the default item shortcut: the saved one doesn't work
        let own = Settings { hotkey_item: "Ctrl+Alt+Q".into(), ..Settings::default() };
        assert_eq!(bad(&own, Some(parse_hotkeys(&s, true).unwrap())), ["item"]);
        // no assistant shortcut set: nothing to warn about
        let none = Settings { hotkey_assistant: String::new(), ..Settings::default() };
        assert!(bad(&none, Some(parse_hotkeys(&none, true).unwrap())).is_empty());
    }

    /// OCR on a real tooltip screenshot: OCR_IMG=path cargo test -p poe-companion ocr_reads -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ocr_reads_a_tooltip() {
        let path = std::env::var("OCR_IMG").expect("OCR_IMG");
        let img = ocr::decode(&std::fs::read(path).unwrap()).unwrap();
        let raws = ocr::recognize_passes(&img).unwrap();
        for raw in &raws {
            eprintln!("RAW:\n{raw}");
        }
        let db = moddb::ModDb::load_default().unwrap();
        for raw in &raws {
            eprintln!("PASS:\n{}", craft::recipe::item_text_from_ocr(raw, &db).unwrap_or_default());
        }
        let text = craft::recipe::item_text_from_ocr_passes(&raws, &db).expect("base found");
        eprintln!("ITEM:\n{text}");
        let k = craft::Knowledge::load().unwrap();
        let p = prices::PriceDb::default();
        let cx = craft::Ctx { db: &db, k: &k, prices: &p, lang: craft::Lang::En, league: true };
        let r = craft::recipe::recipe(&parser::parse(&text).unwrap(), &cx).expect("recipe");
        for s in &r.steps {
            eprintln!("STEP {} | p={:?} | {}", s.title, s.p, s.detail);
        }
        for n in &r.notes {
            eprintln!("NOTE {n}");
        }
    }

    #[test]
    fn changelog_has_this_version() {
        let s = changelog_section(env!("CARGO_PKG_VERSION")).expect("CHANGELOG.md needs a section for this version");
        assert!(s.len() > 20);
    }
}
