use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    webview::{PermissionKind, PermissionResponse, WebviewWindowBuilder},
    AppHandle, Manager, State, WebviewUrl,
};
use url::Url;

#[derive(Default)]
struct AppState {
    last_url: Mutex<Option<String>>,
    microphone_enabled: Arc<AtomicBool>,
}

#[derive(Serialize)]
struct RuntimeInfo {
    os: String,
    arch: String,
    webview: String,
}

#[tauri::command]
fn get_runtime_info() -> RuntimeInfo {
    RuntimeInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        webview: if cfg!(target_os = "windows") {
            "WebView2".to_string()
        } else if cfg!(target_os = "linux") {
            "WebKitGTK".to_string()
        } else {
            "Native WebView".to_string()
        },
    }
}

#[tauri::command]
fn set_microphone_access(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    state.microphone_enabled.store(enabled, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn open_class_window(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    always_on_top: bool,
) -> Result<(), String> {
    let parsed = Url::parse(&url).map_err(|e| format!("لینک معتبر نیست: {e}"))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("فقط لینک‌های http و https مجاز هستند.".to_string());
    }
    if parsed.host_str().is_none() {
        return Err("آدرس میزبان در لینک وجود ندارد.".to_string());
    }

    let stored_url = parsed.to_string();
    if let Some(window) = app.get_webview_window("class") {
        window.navigate(parsed).map_err(|e| e.to_string())?;
        window.set_always_on_top(always_on_top).map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
    } else {
        let microphone_enabled = state.microphone_enabled.clone();
        WebviewWindowBuilder::new(&app, "class", WebviewUrl::External(parsed))
            .title("alocom_client — کلاس")
            .inner_size(1280.0, 820.0)
            .min_inner_size(720.0, 480.0)
            .resizable(true)
            .always_on_top(always_on_top)
            .initialization_script(include_str!("class_init.js"))
            .on_navigation(|target| {
                target.scheme() == "https" || target.scheme() == "http"
            })
            .on_permission_request(move |_, kind| match kind {
                PermissionKind::Microphone if microphone_enabled.load(Ordering::Relaxed) => {
                    PermissionResponse::Allow
                }
                PermissionKind::Microphone | PermissionKind::Camera => PermissionResponse::Deny,
                _ => PermissionResponse::Default,
            })
            .build()
            .map_err(|e| format!("ساخت پنجره کلاس ناموفق بود: {e}"))?;
    }

    let mut last = state.last_url.lock().map_err(|_| "قفل وضعیت برنامه در دسترس نیست.")?;
    *last = Some(stored_url);
    Ok(())
}

#[tauri::command]
fn set_class_audio(app: AppHandle, volume: f64, muted: bool) -> Result<(), String> {
    if !volume.is_finite() {
        return Err("مقدار صدا معتبر نیست.".to_string());
    }
    let level = volume.clamp(0.0, 1.0);
    let window = app
        .get_webview_window("class")
        .ok_or_else(|| "کلاس باز نیست؛ ابتدا لینک کلاس را باز کنید.".to_string())?;
    let script = format!(
        "if (typeof window.__alocomSetMedia === 'function') {{ window.__alocomSetMedia({level}, {muted}); }}"
    );
    window.eval(&script).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_always_on_top(app: AppHandle, enabled: bool) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("class") {
        window.set_always_on_top(enabled).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn clear_class_session(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("class") {
        window
            .clear_all_browsing_data()
            .map_err(|e| format!("پاک‌سازی داده‌های WebView ناموفق بود: {e}"))?;
        window.close().map_err(|e| e.to_string())?;
    }

    let mut last = state.last_url.lock().map_err(|_| "قفل وضعیت برنامه در دسترس نیست.")?;
    *last = None;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_runtime_info,
            set_microphone_access,
            open_class_window,
            set_class_audio,
            set_always_on_top,
            clear_class_session
        ])
        .run(tauri::generate_context!())
        .expect("error while running alocom_client");
}