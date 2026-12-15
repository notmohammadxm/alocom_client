use serde::Serialize;
use std::{
    io,
    net::TcpListener as StdTcpListener,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, RwLock,
    },
    time::Duration,
};
use tauri::{
    webview::{PermissionKind, PermissionResponse, WebviewWindowBuilder},
    AppHandle, Manager, State, WebviewUrl,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    time::{sleep, Instant},
};
use url::Url;

#[derive(Clone, Copy, Default)]
struct NetworkLimits {
    download_kbps: u64,
    upload_kbps: u64,
    latency_ms: u64,
}

#[derive(Default)]
struct AppState {
    last_url: Mutex<Option<String>>,
    microphone_enabled: Arc<AtomicBool>,
    proxy_port: Mutex<Option<u16>>,
    network_limits: Arc<RwLock<NetworkLimits>>,
}

#[derive(Serialize)]
struct RuntimeInfo {
    os: String,
    arch: String,
    webview: String,
}

#[derive(Clone, Copy)]
enum Direction {
    Upload,
    Download,
}

#[tauri::command]
fn get_runtime_info() -> RuntimeInfo {
    RuntimeInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        webview: if cfg!(target_os = "windows") {
            "WebView2 (Chromium-based; Edge runtime)".to_string()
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
fn set_network_limits(
    state: State<'_, AppState>,
    download_kbps: u64,
    upload_kbps: u64,
    latency_ms: u64,
) -> Result<(), String> {
    let limits = NetworkLimits {
        download_kbps: download_kbps.min(100_000),
        upload_kbps: upload_kbps.min(100_000),
        latency_ms: latency_ms.min(5_000),
    };
    let mut current = state
        .network_limits
        .write()
        .map_err(|_| "قفل تنظیمات شبکه در دسترس نیست.")?;
    *current = limits;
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

    let proxy_port = state
        .proxy_port
        .lock()
        .map_err(|_| "وضعیت پراکسی در دسترس نیست.")?
        .ok_or_else(|| "پراکسی محلی هنوز راه‌اندازی نشده است.".to_string())?;
    let proxy_url = Url::parse(&format!("http://127.0.0.1:{proxy_port}"))
        .map_err(|e| format!("آدرس پراکسی نامعتبر است: {e}"))?;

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
            .proxy_url(proxy_url)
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
fn show_class_window(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("class")
        .ok_or_else(|| "هنوز پنجره کلاس باز نشده است.".to_string())?;
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())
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

async fn proxy_loop(
    listener: TcpListener,
    limits: Arc<RwLock<NetworkLimits>>,
) {
    loop {
        match listener.accept().await {
            Ok((client, _)) => {
                let current_limits = limits.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = handle_proxy_client(client, current_limits).await {
                        eprintln!("local network proxy: {error}");
                    }
                });
            }
            Err(error) => {
                eprintln!("local network proxy accept error: {error}");
                sleep(Duration::from_millis(250)).await;
            }
        }
    }
}

async fn handle_proxy_client(
    client: TcpStream,
    limits: Arc<RwLock<NetworkLimits>>,
) -> io::Result<()> {
    let mut reader = BufReader::new(client);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).await? == 0 {
        return Ok(());
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid proxy request line"));
    }
    let method = parts[0].to_ascii_uppercase();
    let target = parts[1].to_string();
    let version = parts[2].to_string();

    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await? == 0 {
            break;
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        headers.push(line);
    }

    let mut client = reader.into_inner();

    if method == "CONNECT" {
        let mut upstream = TcpStream::connect(&target).await?;
        client
            .write_all(b"HTTP/1.1 200 Connection Established\r\nProxy-Agent: alocom_client\r\n\r\n")
            .await?;
        relay_pair(client, upstream, limits).await;
        return Ok(());
    }

    let destination = Url::parse(&target)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "expected absolute HTTP proxy URL"))?;
    if destination.scheme() != "http" {
        client
            .write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
            .await?;
        return Ok(());
    }

    let host = destination
        .host_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "proxy URL has no host"))?;
    let port = destination.port_or_known_default().unwrap_or(80);
    let path = match destination.query() {
        Some(query) => format!("{}?{}", destination.path(), query),
        None => destination.path().to_string(),
    };

    let mut upstream = TcpStream::connect((host, port)).await?;
    let mut forwarded = format!("{method} {path} {version}\r\n");
    for header in headers {
        let lower = header.to_ascii_lowercase();
        if !lower.starts_with("proxy-connection:") && !lower.starts_with("proxy-authorization:") {
            forwarded.push_str(&header);
        }
    }
    forwarded.push_str("\r\n");
    upstream.write_all(forwarded.as_bytes()).await?;
    relay_pair(client, upstream, limits).await;
    Ok(())
}

async fn relay_pair(
    client: TcpStream,
    upstream: TcpStream,
    limits: Arc<RwLock<NetworkLimits>>,
) {
    let (client_read, client_write) = tokio::io::split(client);
    let (upstream_read, upstream_write) = tokio::io::split(upstream);

    let upload = relay_stream(client_read, upstream_write, limits.clone(), Direction::Upload);
    let download = relay_stream(upstream_read, client_write, limits, Direction::Download);

    tokio::select! {
        _ = upload => {},
        _ = download => {},
    }
}

async fn relay_stream<R, W>(
    mut reader: R,
    mut writer: W,
    limits: Arc<RwLock<NetworkLimits>>,
    direction: Direction,
) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut buffer = vec![0_u8; 16 * 1024];
    let mut next_rate_slot = Instant::now();

    loop {
        let count = reader.read(&mut buffer).await?;
        if count == 0 {
            break;
        }

        let current = *limits.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        if current.latency_ms > 0 {
            sleep(Duration::from_millis((current.latency_ms + 1) / 2)).await;
        }

        writer.write_all(&buffer[..count]).await?;

        let rate_kbps = match direction {
            Direction::Upload => current.upload_kbps,
            Direction::Download => current.download_kbps,
        };

        if rate_kbps > 0 {
            let bytes_per_second = rate_kbps as f64 * 1024.0 / 8.0;
            let chunk_duration = Duration::from_secs_f64(count as f64 / bytes_per_second);
            next_rate_slot += chunk_duration;
            let now = Instant::now();
            if next_rate_slot > now {
                sleep(next_rate_slot - now).await;
            } else {
                next_rate_slot = now;
            }
        }
    }

    writer.shutdown().await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            let listener = StdTcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let port = listener.local_addr()?.port();
            let limits = app.state::<AppState>().network_limits.clone();
            *app.state::<AppState>().proxy_port.lock().expect("proxy port mutex poisoned") = Some(port);

            tauri::async_runtime::spawn(async move {
                match TcpListener::from_std(listener) {
                    Ok(listener) => proxy_loop(listener, limits).await,
                    Err(error) => eprintln!("failed to start local network proxy: {error}"),
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_runtime_info,
            set_microphone_access,
            set_network_limits,
            open_class_window,
            show_class_window,
            set_class_audio,
            set_always_on_top,
            clear_class_session
        ])
        .run(tauri::generate_context!())
        .expect("error while running alocom_client");
}