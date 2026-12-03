use nexora_core::{
    ConcurrencyConfig, ConversionKind, JobManager, PlaylistInfo, VideoQualityOption,
    inspect_playlist, inspect_video_qualities,
    tools::{ToolsReport, inspect_tools_status, install_tools_with_winget},
};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

struct DesktopState {
    manager: JobManager,
}

#[tauri::command]
fn pick_media_file() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Seleccionar archivo multimedia para convertir")
        .add_filter(
            "Video / Audio",
            &["mp4", "webm", "mkv", "mov", "avi", "m4v", "mp3"],
        )
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn get_config(state: tauri::State<'_, DesktopState>) -> Result<ConcurrencyConfig, String> {
    Ok(state.manager.config().await)
}

#[tauri::command]
async fn set_limits(
    max_downloads: usize,
    max_conversions: usize,
    state: tauri::State<'_, DesktopState>,
) -> Result<ConcurrencyConfig, String> {
    state
        .manager
        .set_limits(max_downloads, max_conversions)
        .await;
    Ok(state.manager.config().await)
}

#[tauri::command]
async fn inspect_url_playlist(
    url: String,
    limit: Option<usize>,
) -> Result<Option<PlaylistInfo>, String> {
    inspect_playlist(&url, limit.unwrap_or(30)).await
}

#[tauri::command]
async fn inspect_url_qualities(url: String) -> Result<Vec<VideoQualityOption>, String> {
    inspect_video_qualities(&url).await
}

#[tauri::command]
fn enqueue_mp3(
    input: PathBuf,
    output: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    bitrate_kbps: Option<u16>,
    state: tauri::State<'_, DesktopState>,
) -> Result<Uuid, String> {
    let out = output.unwrap_or_else(|| {
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "salida".into());
        match output_dir {
            Some(dir) => dir.join(format!("{stem}.mp3")),
            None => nexora_core::settings::download_dir()
                .join("mp3")
                .join(format!("{stem}.mp3")),
        }
    });

    Ok(state.manager.enqueue(ConversionKind::Mp4ToMp3 {
        input,
        output: out,
        bitrate_kbps: bitrate_kbps.unwrap_or(192),
    }))
}

#[tauri::command]
fn enqueue_gif(
    input: PathBuf,
    output: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    fps: Option<u8>,
    width: Option<u16>,
    height: Option<u16>,
    start_sec: Option<f64>,
    duration_sec: Option<f64>,
    state: tauri::State<'_, DesktopState>,
) -> Result<Uuid, String> {
    let out = output.unwrap_or_else(|| {
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "salida".into());
        match output_dir {
            Some(dir) => dir.join(format!("{stem}.gif")),
            None => nexora_core::settings::download_dir()
                .join("gif")
                .join(format!("{stem}.gif")),
        }
    });

    let safe_fps = fps.map(|f| f.clamp(1, 240));
    let safe_width = width.filter(|&w| w > 0);
    let safe_height = height.filter(|&h| h > 0);

    Ok(state.manager.enqueue(ConversionKind::Mp4ToGif {
        input,
        output: out,
        fps: safe_fps,
        width: safe_width,
        height: safe_height,
        start_sec,
        duration_sec,
    }))
}

#[tauri::command]
fn enqueue_download(
    url: String,
    output_dir: Option<PathBuf>,
    convert_to_mp3: Option<bool>,
    quality_label: Option<String>,
    quality_selector: Option<String>,
    playlist_items: Option<Vec<usize>>,
    state: tauri::State<'_, DesktopState>,
) -> Result<Uuid, String> {
    Ok(state.manager.enqueue(ConversionKind::DownloadUrl {
        url,
        output_dir: output_dir.unwrap_or_else(nexora_core::settings::download_dir),
        convert_to_mp3: convert_to_mp3.unwrap_or(false),
        quality_label,
        quality_selector,
        playlist_items,
    }))
}

#[tauri::command]
fn cancel_job(job_id: Uuid, state: tauri::State<'_, DesktopState>) -> bool {
    state.manager.cancel(job_id)
}

#[tauri::command]
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Seleccionar carpeta de destino")
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn get_download_dir() -> String {
    nexora_core::settings::download_dir()
        .to_string_lossy()
        .to_string()
}

#[tauri::command]
fn pick_download_dir() -> Result<Option<String>, String> {
    let current = nexora_core::settings::download_dir();

    let mut dialog = rfd::FileDialog::new().set_title("Seleccionar carpeta de descargas");
    if current.exists() {
        dialog = dialog.set_directory(&current);
    }

    match dialog.pick_folder() {
        Some(folder) => {
            let saved = nexora_core::settings::set_download_dir(folder)?;
            Ok(Some(saved.to_string_lossy().to_string()))
        }
        None => Ok(None),
    }
}

#[tauri::command]
fn get_cookies_browser() -> Option<String> {
    nexora_core::settings::cookies_browser()
}

#[tauri::command]
fn set_cookies_browser(browser: Option<String>) -> Result<Option<String>, String> {
    nexora_core::settings::set_cookies_browser(browser)
}

#[tauri::command]
fn get_tools_status() -> ToolsReport {
    inspect_tools_status()
}

#[tauri::command]
async fn install_missing_tools(
    app: AppHandle,
    winget_ids: Vec<String>,
) -> Result<ToolsReport, String> {
    install_tools_with_winget(winget_ids, |ev| {
        let _ = app.emit("nexora:winget-progress", &ev);
    })
    .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let manager = JobManager::new(ConcurrencyConfig::default());
    let mut rx = manager.subscribe();

    tauri::Builder::default()
        .manage(DesktopState { manager })
        .setup(move |app| {
            let _ = inspect_tools_status();
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(event) = rx.recv().await {
                    let _ = handle.emit("nexora:job-event", &event);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pick_media_file,
            get_config,
            set_limits,
            inspect_url_playlist,
            inspect_url_qualities,
            enqueue_mp3,
            enqueue_gif,
            enqueue_download,
            cancel_job,
            get_download_dir,
            pick_download_dir,
            pick_folder,
            get_cookies_browser,
            set_cookies_browser,
            get_tools_status,
            install_missing_tools,
        ])
        .run(tauri::generate_context!())
        .expect("Error ejecutando Nexora Desktop");
}
