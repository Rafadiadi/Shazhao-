#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window around the page: starts it, passes its calls to the core, and
//! keeps the program up to date.

use serde_json::Value;
use shazhao_core::Core;
use std::sync::Arc;
use tauri::{ipc::Channel, webview::NewWindowResponse, AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

const TITLE: &str = "Shāzhāo 杀招";

fn main() {
    tauri::Builder::default()
        // Two copies would overwrite each other's data.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") { let _ = window.unminimize(); let _ = window.set_focus(); }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![call, app_info, set_auto_update, check_update, open_games])
        .setup(|app| {
            app.manage(Arc::new(Core::new(app.path().app_data_dir()?, app.path().document_dir()?)));
            let handle = app.handle().clone();
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default());
            #[cfg(feature = "inspect")]
            let window = window.additional_browser_args("--remote-debugging-port=9334");
            window
                .title(TITLE)
                .inner_size(1360.0, 860.0)
                .min_inner_size(400.0, 600.0)
                // Links to other sites open in the normal browser.
                .on_new_window(move |url, _| {
                    if matches!(url.scheme(), "https" | "http") { let _ = handle.opener().open_url(url.as_str(), None::<&str>); }
                    NewWindowResponse::Deny
                })
                .build()?;
            let handle = app.handle().clone();
            // Offline or without a published version there is simply no update.
            tauri::async_runtime::spawn(async move {
                if auto_update(&handle) { if let Err(error) = update(&handle).await { eprintln!("update: {error}"); } }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Shāzhāo could not start");
}

#[tauri::command]
async fn call(core: State<'_, Arc<Core>>, name: String, args: Value, progress: Channel<f64>) -> Result<Value, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.call(&name, args, &|x| { let _ = progress.send(x); })).await.map_err(|e| e.to_string())?
}

// The choice lives outside the page, because the check runs before it loads.
fn opt_out(app: &AppHandle) -> Option<std::path::PathBuf> { app.path().app_config_dir().ok().map(|folder| folder.join("no-auto-update")) }

fn auto_update(app: &AppHandle) -> bool { !opt_out(app).is_some_and(|file| file.exists()) }

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo { version: String, auto_update: bool }

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo { AppInfo { version: app.package_info().version.to_string(), auto_update: auto_update(&app) } }

#[tauri::command]
fn set_auto_update(app: AppHandle, enabled: bool) -> Result<(), String> {
    let file = opt_out(&app).ok_or("error-save|-")?;
    let work = || if !enabled { std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&file, "")) } else if file.exists() { std::fs::remove_file(&file) } else { Ok(()) };
    work().map_err(|e| format!("error-save|{e}"))
}

#[tauri::command]
fn open_games(app: AppHandle, core: State<'_, Arc<Core>>) -> Result<(), String> {
    let folder = core.games_folder();
    std::fs::create_dir_all(&folder).map_err(|e| format!("error-folder|{e}"))?;
    app.opener().open_path(folder.display().to_string(), None::<&str>).map_err(|e| format!("error-folder|{e}"))
}

/// The few sentences Windows shows itself, outside the page.
struct Words { ask: [&'static str; 2], title: &'static str, yes: &'static str, later: &'static str, loading: &'static str, installing: &'static str, failed: &'static str, failed_title: &'static str }

fn words(app: &AppHandle) -> Words {
    let mut language = app.state::<Arc<Core>>().language();
    if language.is_empty() { language = sys_locale::get_locale().unwrap_or_default(); }
    if language.starts_with("id") || language.starts_with("ms") {
        Words { ask: ["sudah tersedia. Unduh dan pasang sekarang?", "Aplikasi ditutup sebentar saat memasang, lalu terbuka lagi. Partai dan latihanmu tetap tersimpan."], title: "Versi baru", yes: "Perbarui", later: "Nanti", loading: "mengunduh pembaruan", installing: "memasang pembaruan", failed: "Pembaruan gagal diunduh. Versi ini tetap bisa dipakai. Coba lagi lewat Pengaturan.", failed_title: "Pembaruan gagal" }
    } else {
        Words { ask: ["is available. Download and install it now?", "The app closes for a moment while it installs, then opens again. Your games and exercises are kept."], title: "New version", yes: "Update", later: "Later", loading: "downloading update", installing: "installing update", failed: "The update could not be downloaded. This version still works. Try again from Settings.", failed_title: "Update failed" }
    }
}

/// True when a newer version exists and the player chose to wait.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<bool, String> { update(&app).await.map_err(|e| e.to_string()) }

/// Asks first, because installing closes the app. Games are already on disk.
async fn update(app: &AppHandle) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let Some(update) = app.updater()?.check().await? else { return Ok(false) };
    let words = words(app);
    let (answer, answered) = std::sync::mpsc::channel();
    let news = update.body.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(|x| format!("{x}\n\n")).unwrap_or_default();
    app.dialog()
        .message(format!("Shāzhāo {} {}\n\n{news}{}", update.version, words.ask[0], words.ask[1]))
        .title(words.title)
        .buttons(MessageDialogButtons::OkCancelCustom(words.yes.into(), words.later.into()))
        .show(move |yes| { let _ = answer.send(yes); });
    if !tauri::async_runtime::spawn_blocking(move || answered.recv().unwrap_or(false)).await? { return Ok(true); }
    let window = app.get_webview_window("main");
    let title = |text: &str| { if let Some(window) = &window { let _ = window.set_title(text); } };
    let (mut received, mut shown) = (0u64, u64::MAX);
    let result = update.download_and_install(|chunk, total| {
        received += chunk as u64;
        let percent = total.map_or(0, |total| received * 100 / total.max(1));
        if percent != shown { shown = percent; title(&format!("{TITLE} ({} {percent}%)", words.loading)); }
    }, || title(&format!("{TITLE} ({})", words.installing))).await;
    if let Err(error) = result {
        title(TITLE);
        app.dialog().message(words.failed).title(words.failed_title).show(|_| {});
        return Err(error.into());
    }
    app.restart();
}
