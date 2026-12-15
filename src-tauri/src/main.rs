#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod advisor;
mod craft;
mod data;
mod moddb;
mod parser;
mod prices;
mod settings;
mod trade;

use serde::Serialize;
use settings::Settings;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Fiyat yenileme araligi.
const REFRESH_EVERY: Duration = Duration::from_secs(15 * 60);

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
    settings: RwLock<Settings>,
    /// Kayitli kisayollar: (item, mekanik)
    hotkeys: RwLock<Option<(Shortcut, Shortcut)>>,
    /// Son analiz edilen item metni (hedef degistirilince yeniden analiz icin).
    last_text: RwLock<Option<String>>,
    log_path: Option<PathBuf>,
}

impl AppState {
    fn log(&self, msg: &str) {
        let Some(p) = &self.log_path else { return };
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let _ = writeln!(f, "{ts} {msg}");
        }
    }
}

#[derive(Clone, Serialize)]
struct AnalysisEvent {
    analysis: Option<advisor::Analysis>,
    error: Option<String>,
}

fn analyze_str(text: &str, archetype: Option<&str>, state: &AppState) -> Result<advisor::Analysis, String> {
    let item = parser::parse(text)?;
    *state.last_text.write().unwrap() = Some(text.to_string());
    let db = state.prices.read().map_err(|e| e.to_string())?;
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    let league = if db.league.is_empty() { "Standard".to_string() } else { db.league.clone() };
    let ex = advisor::Extras { craft: Some(&cx), archetype, trade: Some((&state.trade, league.as_str())) };
    Ok(advisor::analyze(item, &db, &data::all_recipes(&state.recipes, &state.families, &db), &state.mechanics, &ex))
}

fn read_clipboard() -> Result<String, String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .map_err(|e| format!("Pano okunamadı: {e}"))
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

/// Son item'i baska bir hedefle (archetype) yeniden analiz eder.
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

/// Craft planlayicisi icin: hedefi olan siniflar, base'leri ve hedefleri.
#[tauri::command]
fn craft_classes(state: State<'_, AppState>) -> Vec<ClassEntry> {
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

#[tauri::command]
fn plan_base(base: String, ilvl: u32, archetype: Option<String>, state: State<'_, AppState>) -> Result<craft::BasePlan, String> {
    let db = state.prices.read().unwrap();
    let st = state.settings.read().unwrap().clone();
    let cx = craft::Ctx { db: &state.moddb, k: &state.knowledge, prices: &db, lang: st.lang, league: st.league_mechanics };
    craft::plan_for_base(&base, ilvl.clamp(1, 100), archetype.as_deref(), &cx).ok_or_else(|| format!("Base bulunamadı: {base}"))
}

#[tauri::command]
fn price_status(state: State<'_, AppState>) -> prices::PriceStatus {
    status(&state)
}

#[tauri::command]
fn data_info(state: State<'_, AppState>) -> serde_json::Value {
    serde_json::json!({
        "data_dir": state.data_dir.as_ref().map(|p| p.display().to_string()),
        "log_path": state.log_path.as_ref().map(|p| p.display().to_string()),
        "warnings": state.data_warnings,
        "bases": state.moddb.base_count(),
        "version": env!("CARGO_PKG_VERSION"),
    })
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
async fn save_settings(new: Settings, app: AppHandle) -> Result<Settings, String> {
    // Kisayollari once dogrula; hata varsa hicbir sey degismez.
    let item = settings::parse_hotkey(&new.hotkey_item)?;
    let mech = settings::parse_hotkey(&new.hotkey_mechanics)?;
    if item == mech {
        return Err("İki kısayol aynı olamaz.".into());
    }
    let state = app.state::<AppState>();
    let old = state.settings.read().unwrap().clone();
    register_hotkeys(&app, item, mech)?;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(new.always_on_top);
    }
    if let Some(d) = &state.data_dir {
        settings::save(d, &new)?;
    }
    *state.settings.write().unwrap() = new.clone();
    state.log("ayarlar kaydedildi");
    if old.league != new.league {
        do_refresh(&app).await;
    }
    Ok(new)
}

#[tauri::command]
async fn list_leagues() -> Result<Vec<String>, String> {
    prices::leagues().await
}

#[tauri::command]
async fn refresh_prices(app: AppHandle) -> prices::PriceStatus {
    do_refresh(&app).await
}

/// Yalnizca resmi trade sitesi ve poe.ninja linklerini tarayicida acar.
#[tauri::command]
fn open_link(url: String, app: AppHandle) -> Result<(), String> {
    let allowed = ["https://www.pathofexile.com/trade2/", "https://poe.ninja/", "https://www.poe2wiki.net/", "https://github.com/"];
    if !allowed.iter().any(|p| url.starts_with(p)) {
        return Err("Bu adres açılamaz.".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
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
            state.log(&format!("fiyatlar guncellendi: {} ({} kalem)", db.league, db.entries.len()));
            *state.prices.write().unwrap() = db;
            *state.last_error.write().unwrap() = None;
        }
        Err(e) => {
            state.log(&format!("fiyat hatasi: {e}"));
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

/// Item kisayolu: oyunda Ctrl+C ile kopyalanan item'i panodan BIR KEZ okuyup analiz eder.
fn on_item_hotkey(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ev = match read_clipboard().and_then(|t| analyze_str(&t, None, &state)) {
        Ok(a) => AnalysisEvent { analysis: Some(a), error: None },
        Err(e) => AnalysisEvent { analysis: None, error: Some(e) },
    };
    let _ = app.emit("analysis", ev);
    show_main(app);
}

fn register_hotkeys(app: &AppHandle, item: Shortcut, mech: Shortcut) -> Result<(), String> {
    let gs = app.global_shortcut();
    let state = app.state::<AppState>();
    let prev = *state.hotkeys.read().unwrap();
    if let Some((a, b)) = prev {
        let _ = gs.unregister(a);
        let _ = gs.unregister(b);
    }
    let mut errors = Vec::new();
    for k in [item, mech] {
        if let Err(e) = gs.register(k) {
            errors.push(format!("{k}: {e}"));
        }
    }
    if !errors.is_empty() {
        // Eski kisayollari geri yukle
        let _ = gs.unregister(item);
        let _ = gs.unregister(mech);
        if let Some((a, b)) = prev {
            let _ = gs.register(a);
            let _ = gs.register(b);
        }
        return Err(format!("Kısayol kaydedilemedi (başka bir uygulama kullanıyor olabilir): {}", errors.join("; ")));
    }
    *state.hotkeys.write().unwrap() = Some((item, mech));
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let keys = *app.state::<AppState>().hotkeys.read().unwrap();
                    let Some((item, mech)) = keys else { return };
                    if shortcut == &item {
                        on_item_hotkey(app);
                    } else if shortcut == &mech {
                        let _ = app.emit("open-tab", "mechanics");
                        show_main(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            // Kullanici veri klasoru: recipes.json / mechanics.json koyarak varsayilanlari ezebilir.
            let data_dir = app.path().app_config_dir().ok();
            if let Some(d) = &data_dir {
                let _ = std::fs::create_dir_all(d);
            }
            let log_path = app.path().app_log_dir().ok().and_then(|d| {
                std::fs::create_dir_all(&d).ok()?;
                let p = d.join("exile-rehber.log");
                // Buyuyen log'u sinirla
                if std::fs::metadata(&p).map(|m| m.len() > 1_000_000).unwrap_or(false) {
                    let _ = std::fs::remove_file(&p);
                }
                Some(p)
            });
            let (recipes, w1) = data::load_recipes(data_dir.as_deref());
            let (mechanics, w2) = data::load_mechanics(data_dir.as_deref());
            let (families, w3) = data::load_families(data_dir.as_deref());
            let cached = cache_path(app.handle()).and_then(|p| prices::load_cache(&p)).unwrap_or_default();
            let settings = settings::load(data_dir.as_deref());
            let moddb = moddb::ModDb::load_default().map_err(|e| format!("moddb: {e}"))?;
            let knowledge = craft::Knowledge::load()?;
            let trade = trade::TradeStats::load()?;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_always_on_top(settings.always_on_top);
            }
            let (hk_item, hk_mech) = (settings.hotkey_item.clone(), settings.hotkey_mechanics.clone());
            app.manage(AppState {
                prices: RwLock::new(cached),
                last_error: RwLock::new(None),
                recipes,
                families,
                mechanics,
                data_warnings: [w1, w2, w3].into_iter().flatten().collect(),
                data_dir,
                moddb,
                knowledge,
                trade,
                settings: RwLock::new(settings),
                hotkeys: RwLock::new(None),
                last_text: RwLock::new(None),
                log_path,
            });
            let state = app.state::<AppState>();
            state.log(&format!("basladi v{}", env!("CARGO_PKG_VERSION")));

            // Kayitli kisayollar gecersizse varsayilana don.
            let handle = app.handle().clone();
            let parsed = settings::parse_hotkey(&hk_item).and_then(|a| settings::parse_hotkey(&hk_mech).map(|b| (a, b)));
            let res = parsed.and_then(|(a, b)| register_hotkeys(&handle, a, b));
            if let Err(e) = res {
                state.log(&format!("kisayol hatasi: {e}"));
                let d = Settings::default();
                if let (Ok(a), Ok(b)) = (settings::parse_hotkey(&d.hotkey_item), settings::parse_hotkey(&d.hotkey_mechanics)) {
                    if let Err(e2) = register_hotkeys(&handle, a, b) {
                        state.log(&format!("varsayilan kisayol da kaydedilemedi: {e2}"));
                    }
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
            reanalyze,
            get_mechanics,
            get_opportunities,
            craft_classes,
            plan_base,
            price_status,
            data_info,
            get_settings,
            save_settings,
            list_leagues,
            refresh_prices,
            open_link,
            hide_window
        ])
        .run(tauri::generate_context!())
        .expect("uygulama başlatılamadı");
}
