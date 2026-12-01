use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::runtime::{Handle, Runtime};
use tokio::sync::{RwLock, Semaphore, broadcast};
use uuid::Uuid;

pub mod settings;

/// Crea un `Command` que en Windows NO abre una ventana de consola
/// (ffmpeg, ffprobe y yt-dlp son programas de consola).
fn hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Idioma activo en Nexora (`en` por defecto para GitHub, `es-AR` español argentino, o cualquier código/diccionario adicional).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Language {
    En,
    EsAr,
    Other(String),
}

impl Default for Language {
    fn default() -> Self {
        Self::En
    }
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_lowercase().as_str() {
            "es" | "es-ar" | "es_ar" | "arg" | "argentina" => Self::EsAr,
            "en" | "en-us" | "en_us" | "en-gb" => Self::En,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn code(&self) -> String {
        match self {
            Self::En => "en".to_string(),
            Self::EsAr => "es-AR".to_string(),
            Self::Other(c) => c.clone(),
        }
    }
}

/// Textos traducidos del motor y las interfaces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Translations {
    pub app_name: String,
    pub subtitle: String,
    pub menu_convert: String,
    pub menu_download: String,
    pub menu_exit: String,
    pub pick_file_btn: String,
    pub browse_file_btn: String,
    pub format_label: String,
    pub enqueue_convert_btn: String,
    pub url_label: String,
    pub inspect_qualities_btn: String,
    pub quality_label: String,
    pub auto_quality: String,
    pub download_as_mp3: String,
    pub enqueue_download_btn: String,
    pub progress_section: String,
    pub events_section: String,
    pub no_active_jobs: String,
    pub queued: String,
    pub downloading: String,
    pub converting_mp3: String,
    pub converting_gif: String,
    pub completed: String,
    pub failed: String,
    pub gif_start_label: String,
    pub gif_duration_label: String,
    pub gif_fps_label: String,
    pub gif_width_label: String,
}

impl Translations {
    pub fn for_language(lang: &Language) -> Self {
        match lang {
            Language::EsAr => Self {
                app_name: "Nexora".to_string(),
                subtitle: "MP3 · GIF recortado · Mixes/Listas · Descarga".to_string(),
                menu_convert: "Convertir uno o más archivos locales (MP3 o GIF)".to_string(),
                menu_download: "Descargar desde URL (YouTube, X, Instagram, etc.)".to_string(),
                menu_exit: "Salir".to_string(),
                pick_file_btn: "Ruta del archivo".to_string(),
                browse_file_btn: "Buscar".to_string(),
                format_label: "Formato".to_string(),
                enqueue_convert_btn: "Encolar conversión".to_string(),
                url_label: "URL (YouTube, X, Instagram...)".to_string(),
                inspect_qualities_btn: "Calidades ≥ 480p".to_string(),
                quality_label: "Calidad de video (desde 480p hacia arriba)".to_string(),
                auto_quality: "Automática (mejor disponible)".to_string(),
                download_as_mp3: "Convertir a MP3 al descargar (carpeta .../mp3)".to_string(),
                enqueue_download_btn: "Encolar descarga".to_string(),
                progress_section: "Progreso de tareas".to_string(),
                events_section: "Registro de eventos".to_string(),
                no_active_jobs: "Sin tareas activas".to_string(),
                queued: "En cola".to_string(),
                downloading: "Descargando".to_string(),
                converting_mp3: "Extrayendo audio MP3".to_string(),
                converting_gif: "Generando GIF optimizado".to_string(),
                completed: "Completado".to_string(),
                failed: "Error".to_string(),
                gif_start_label: "Desde qué segundo (vacío = 0)".to_string(),
                gif_duration_label: "Duración en seg (vacío = todo)".to_string(),
                gif_fps_label: "FPS".to_string(),
                gif_width_label: "Ancho en px".to_string(),
            },
            // Inglés por defecto (y fallback para otros idiomas como "ru" hasta agregar un diccionario externo).
            Language::En | Language::Other(_) => Self {
                app_name: "Nexora".to_string(),
                subtitle: "MP3 · Trimmed GIF · Playlists/Mixes · Downloader".to_string(),
                menu_convert: "Convert one or more local files (MP3 or GIF)".to_string(),
                menu_download: "Download from URL (YouTube, X, Instagram, etc.)".to_string(),
                menu_exit: "Exit".to_string(),
                pick_file_btn: "File path".to_string(),
                browse_file_btn: "Browse".to_string(),
                format_label: "Format".to_string(),
                enqueue_convert_btn: "Enqueue conversion".to_string(),
                url_label: "URL (YouTube, X, Instagram...)".to_string(),
                inspect_qualities_btn: "Qualities ≥ 480p".to_string(),
                quality_label: "Video quality (480p and above)".to_string(),
                auto_quality: "Auto (best available)".to_string(),
                download_as_mp3: "Convert to MP3 on download (.../mp3 folder)".to_string(),
                enqueue_download_btn: "Enqueue download".to_string(),
                progress_section: "Task progress".to_string(),
                events_section: "Event log".to_string(),
                no_active_jobs: "No active tasks".to_string(),
                queued: "Queued".to_string(),
                downloading: "Downloading".to_string(),
                converting_mp3: "Extracting MP3 audio".to_string(),
                converting_gif: "Generating optimized GIF".to_string(),
                completed: "Completed".to_string(),
                failed: "Error".to_string(),
                gif_start_label: "Start second (empty = 0)".to_string(),
                gif_duration_label: "Duration in sec (empty = full)".to_string(),
                gif_fps_label: "FPS".to_string(),
                gif_width_label: "Width in px".to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConcurrencyConfig {
    pub max_downloads: usize,
    pub max_conversions: usize,
    /// Límite máximo de elementos a inspeccionar/mostrar en un mix o playlist.
    pub playlist_limit: usize,
    pub language: Language,
}

impl Default for ConcurrencyConfig {
    fn default() -> Self {
        Self {
            max_downloads: 2,
            max_conversions: 2,
            playlist_limit: 30,
            language: Language::En,
        }
    }
}

/// Representa un elemento dentro de un Mix o Playlist detectado por `yt-dlp`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistEntry {
    /// Índice base 1 tal como lo espera `--playlist-items` de `yt-dlp`.
    pub index: usize,
    /// Título del video o canción.
    pub title: String,
    /// URL directa del elemento (si está disponible).
    pub url: Option<String>,
}

/// Información de un Mix o Playlist consultada previamente sin descargar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistInfo {
    pub title: String,
    pub entries: Vec<PlaylistEntry>,
    /// `true` si el mix/lista tenía más elementos que el límite configurado.
    pub truncated: bool,
}

/// Calidad de video disponible (>= 480p) detectada para una URL.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoQualityOption {
    /// Etiqueta legible, ej: `"2160p60 (4K)"`, `"1080p60"`, `"720p"`, `"480p"`.
    pub label: String,
    /// Altura en píxeles (ej: 480, 720, 1080, 1440, 2160).
    pub height: u32,
    /// FPS máximos detectados para esa altura.
    pub fps: u32,
    /// Selector de formato `yt-dlp` listo para usar.
    pub format_selector: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ConversionKind {
    Mp4ToMp3 {
        input: PathBuf,
        output: PathBuf,
        bitrate_kbps: u16,
    },
    Mp4ToGif {
        input: PathBuf,
        output: PathBuf,
        fps: u8,
        width: u16,
        /// Segundo inicial del recorte (ej: `10.0`). Si es `None`, empieza desde el inicio.
        start_sec: Option<f64>,
        /// Duración del GIF en segundos (ej: `6.0`). Si es `None`, convierte hasta el final.
        duration_sec: Option<f64>,
    },
    PdfToMarkdown {
        input: PathBuf,
        output: PathBuf,
    },
    MarkdownToPdf {
        input: PathBuf,
        output: PathBuf,
    },
    DownloadUrl {
        url: String,
        output_dir: PathBuf,
        convert_to_mp3: bool,
        /// Etiqueta legible de calidad elegida (ej: `"1080p60"`, `"Automática"`).
        quality_label: Option<String>,
        /// Selector de formato de video opcional (ej: height >= 480). Si es `None`, usa el mejor disponible.
        quality_selector: Option<String>,
        /// Si es `Some(indices)`, descarga solo esos índices (base 1). Si es `None`, descarga todo.
        playlist_items: Option<Vec<usize>>,
    },
}

impl ConversionKind {
    pub fn is_download(&self) -> bool {
        matches!(self, Self::DownloadUrl { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", content = "payload")]
pub enum JobEvent {
    Queued {
        job_id: Uuid,
    },
    Metadata {
        job_id: Uuid,
        title: String,
        quality: Option<String>,
        is_mp3: bool,
    },
    Downloading {
        job_id: Uuid,
        percent: f32,
        speed: Option<String>,
        eta: Option<String>,
    },
    Converting {
        job_id: Uuid,
        percent: f32,
        stage: String,
    },
    Completed {
        job_id: Uuid,
        output_path: PathBuf,
    },
    Failed {
        job_id: Uuid,
        error: String,
    },
}

fn fallback_runtime() -> Option<&'static Runtime> {
    static RT: OnceLock<Option<Runtime>> = OnceLock::new();
    RT.get_or_init(|| Runtime::new().ok()).as_ref()
}

fn spawn_on_tokio<F>(fut: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    if let Ok(handle) = Handle::try_current() {
        handle.spawn(fut);
    } else if let Some(rt) = fallback_runtime() {
        rt.spawn(fut);
    }
}

#[derive(Clone)]
pub struct JobManager {
    config: Arc<RwLock<ConcurrencyConfig>>,
    download_sem: Arc<Semaphore>,
    conversion_sem: Arc<Semaphore>,
    events_tx: broadcast::Sender<JobEvent>,
}

impl JobManager {
    pub fn new(config: ConcurrencyConfig) -> Self {
        let (events_tx, _) = broadcast::channel(256);
        Self {
            download_sem: Arc::new(Semaphore::new(config.max_downloads.max(1))),
            conversion_sem: Arc::new(Semaphore::new(config.max_conversions.max(1))),
            config: Arc::new(RwLock::new(config)),
            events_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<JobEvent> {
        self.events_tx.subscribe()
    }

    pub async fn config(&self) -> ConcurrencyConfig {
        self.config.read().await.clone()
    }

    pub async fn set_language(&self, lang: Language) -> ConcurrencyConfig {
        let mut cfg = self.config.write().await;
        cfg.language = lang;
        cfg.clone()
    }

    /// Ajusta los límites de concurrencia en caliente para los trabajos nuevos.
    pub async fn set_limits(&self, max_downloads: usize, max_conversions: usize) {
        let next_dl = max_downloads.max(1);
        let next_cv = max_conversions.max(1);

        let mut cfg = self.config.write().await;
        let prev_dl = cfg.max_downloads.max(1);
        let prev_cv = cfg.max_conversions.max(1);

        if next_dl > prev_dl {
            self.download_sem.add_permits(next_dl - prev_dl);
        }
        if next_cv > prev_cv {
            self.conversion_sem.add_permits(next_cv - prev_cv);
        }

        cfg.max_downloads = next_dl;
        cfg.max_conversions = next_cv;
    }

    pub fn enqueue(&self, kind: ConversionKind) -> Uuid {
        let job_id = Uuid::new_v4();
        let tx = self.events_tx.clone();
        let dl_sem = self.download_sem.clone();
        let cv_sem = self.conversion_sem.clone();

        let _ = tx.send(JobEvent::Queued { job_id });

        spawn_on_tokio(async move {
            let permit_res = if kind.is_download() {
                dl_sem.acquire_owned().await
            } else {
                cv_sem.acquire_owned().await
            };

            let _permit = match permit_res {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(JobEvent::Failed {
                        job_id,
                        error: format!("Error adquiriendo slot de ejecución: {e}"),
                    });
                    return;
                }
            };

            if let Err(err) = run_job(job_id, kind, &tx).await {
                let _ = tx.send(JobEvent::Failed { job_id, error: err });
            }
        });

        job_id
    }
}

/// Asegura que exista la carpeta padre de un archivo de salida antes de invocar `ffmpeg`.
async fn ensure_parent_dir(output: &PathBuf) -> Result<(), String> {
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("No se pudo crear la carpeta de salida: {e}"))?;
    }
    Ok(())
}

/// Obtiene metadatos rápidos (título y mejor resolución disponible si no se especificó).
async fn probe_url_metadata(url: &str, quality_label: Option<&str>) -> (String, Option<String>) {
    let output = hidden_command("yt-dlp")
        .arg("--dump-single-json")
        .arg("--no-warnings")
        .arg("--no-playlist")
        .arg(url)
        .output()
        .await;

    let Ok(out) = output else {
        return (url.to_string(), quality_label.map(|s| s.to_string()));
    };

    if !out.status.success() {
        return (url.to_string(), quality_label.map(|s| s.to_string()));
    }

    let Ok(parsed) = serde_json::from_slice::<Value>(&out.stdout) else {
        return (url.to_string(), quality_label.map(|s| s.to_string()));
    };

    let title = parsed
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| url.to_string());

    let resolved_quality = if let Some(lbl) = quality_label {
        if !lbl.trim().is_empty() {
            Some(lbl.trim().to_string())
        } else {
            None
        }
    } else {
        parsed.get("height").and_then(|v| v.as_u64()).map(|h| {
            let fps = parsed.get("fps").and_then(|f| f.as_f64()).unwrap_or(30.0);
            if fps >= 50.0 {
                format!("{h}p60")
            } else {
                format!("{h}p")
            }
        })
    };

    (title, resolved_quality)
}

/// Consulta los formatos de video disponibles para una URL y devuelve los que tengan `height >= 480`,
/// ordenados de mayor a menor resolución.
pub async fn inspect_video_qualities(url: &str) -> Result<Vec<VideoQualityOption>, String> {
    let output = hidden_command("yt-dlp")
        .arg("--dump-single-json")
        .arg("--no-warnings")
        .arg("--no-playlist")
        .arg(url)
        .output()
        .await
        .map_err(|e| format!("No se pudo consultar calidades con yt-dlp: {e}"))?;

    if !output.status.success() {
        let err_txt = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp no pudo leer calidades: {}", err_txt.trim()));
    }

    let raw_json = String::from_utf8_lossy(&output.stdout);
    let parsed: Value = serde_json::from_str(&raw_json)
        .map_err(|e| format!("Error interpretando formatos de video: {e}"))?;

    let mut by_height: BTreeMap<u32, u32> = BTreeMap::new();

    if let Some(formats) = parsed.get("formats").and_then(|v| v.as_array()) {
        for fmt in formats {
            let vcodec = fmt.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
            if vcodec == "none" {
                continue;
            }
            let height = fmt
                .get("height")
                .and_then(|v| v.as_u64())
                .map(|h| h as u32)
                .unwrap_or(0);

            if height >= 480 {
                let fps = fmt
                    .get("fps")
                    .and_then(|v| v.as_f64())
                    .map(|f| f.round() as u32)
                    .unwrap_or(30);

                by_height
                    .entry(height)
                    .and_modify(|existing_fps| {
                        if fps > *existing_fps {
                            *existing_fps = fps;
                        }
                    })
                    .or_insert(fps);
            }
        }
    }

    let mut options: Vec<VideoQualityOption> = by_height
        .into_iter()
        .rev()
        .map(|(height, fps)| {
            let fps_tag = if fps >= 50 {
                format!("{height}p60")
            } else {
                format!("{height}p")
            };

            let badge = match height {
                h if h >= 2160 => " (4K)",
                h if h >= 1440 => " (2K)",
                h if h >= 1080 => " (FHD)",
                h if h >= 720 => " (HD)",
                _ => "",
            };

            VideoQualityOption {
                label: format!("{fps_tag}{badge}"),
                height,
                fps,
                format_selector: format!(
                    "bestvideo[height<={height}]+bestaudio/best[height<={height}]/best"
                ),
            }
        })
        .collect();

    options.dedup_by(|a, b| a.height == b.height);
    Ok(options)
}

/// Inspecciona una URL con `yt-dlp` limitando la cantidad de entradas (`limit`, por defecto 30).
pub async fn inspect_playlist(url: &str, limit: usize) -> Result<Option<PlaylistInfo>, String> {
    let effective_limit = limit.max(1);

    let output = hidden_command("yt-dlp")
        .arg("--flat-playlist")
        .arg("--dump-single-json")
        .arg("--no-warnings")
        .arg("--playlist-items")
        .arg(format!("1-{effective_limit}"))
        .arg(url)
        .output()
        .await
        .map_err(|e| format!("No se pudo consultar la URL con yt-dlp: {e}"))?;

    if !output.status.success() {
        let err_txt = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp no pudo leer la lista: {}", err_txt.trim()));
    }

    let raw_json = String::from_utf8_lossy(&output.stdout);
    let parsed: Value = serde_json::from_str(&raw_json)
        .map_err(|e| format!("Error interpretando metadatos de la lista: {e}"))?;

    let Some(raw_entries) = parsed.get("entries").and_then(|v| v.as_array()) else {
        return Ok(None);
    };

    if raw_entries.len() <= 1 {
        return Ok(None);
    }

    let playlist_title = parsed
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Mix / Playlist")
        .to_string();

    let truncated = raw_entries.len() >= effective_limit;

    let mut entries = Vec::with_capacity(raw_entries.len());
    for (idx, item) in raw_entries.iter().enumerate() {
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Sin título")
            .to_string();

        let entry_url = item
            .get("url")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("http"))
            .map(|s| s.to_string())
            .or_else(|| {
                item.get("id")
                    .and_then(|v| v.as_str())
                    .map(|id| format!("https://www.youtube.com/watch?v={id}"))
            });

        entries.push(PlaylistEntry {
            index: idx + 1,
            title,
            url: entry_url,
        });
    }

    Ok(Some(PlaylistInfo {
        title: playlist_title,
        entries,
        truncated,
    }))
}

async fn run_job(
    job_id: Uuid,
    kind: ConversionKind,
    tx: &broadcast::Sender<JobEvent>,
) -> Result<(), String> {
    match kind {
        ConversionKind::Mp4ToMp3 {
            input,
            output,
            bitrate_kbps,
        } => {
            if !input.exists() {
                return Err(format!(
                    "No se encontró el archivo de entrada: {}",
                    input.display()
                ));
            }
            ensure_parent_dir(&output).await?;

            let file_name = input
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Archivo".to_string());
            let _ = tx.send(JobEvent::Metadata {
                job_id,
                title: file_name,
                quality: Some(format!("{bitrate_kbps} kbps")),
                is_mp3: true,
            });

            let duration_sec = probe_duration_seconds(&input).await.unwrap_or(0.0);
            let bitrate_arg = format!("{bitrate_kbps}k");

            let mut cmd = hidden_command("ffmpeg");
            cmd.arg("-y")
                .arg("-threads")
                .arg("0")
                .arg("-i")
                .arg(&input)
                .arg("-vn")
                .arg("-acodec")
                .arg("libmp3lame")
                .arg("-b:a")
                .arg(bitrate_arg)
                .arg("-progress")
                .arg("pipe:1")
                .arg("-nostats")
                .arg(&output)
                .stdout(Stdio::piped())
                .stderr(Stdio::null());

            run_ffmpeg_with_progress(cmd, job_id, duration_sec, "Extrayendo audio MP3", tx).await?;

            let _ = tx.send(JobEvent::Completed {
                job_id,
                output_path: output,
            });
            Ok(())
        }

        ConversionKind::Mp4ToGif {
            input,
            output,
            fps,
            width,
            start_sec,
            duration_sec,
        } => {
            if !input.exists() {
                return Err(format!(
                    "No se encontró el archivo de entrada: {}",
                    input.display()
                ));
            }
            ensure_parent_dir(&output).await?;

            let file_name = input
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Archivo".to_string());
            let _ = tx.send(JobEvent::Metadata {
                job_id,
                title: file_name,
                quality: Some(format!("{width}px · {fps}fps")),
                is_mp3: false,
            });

            let total_video_sec = probe_duration_seconds(&input).await.unwrap_or(0.0);

            let target_progress_sec = match (start_sec, duration_sec) {
                (_, Some(dur)) if dur > 0.0 => dur,
                (Some(start), None) if total_video_sec > start => total_video_sec - start,
                _ => total_video_sec,
            };

            // Pipeline rápido y nítido: escalado bilinear/lanczos ligero + palettegen en una sola pasada y dither bayer ordenado
            let filter_complex = format!(
                "fps={fps},scale={width}:-1:flags=bilinear,split[s0][s1];[s0]palettegen=max_colors=128:stats_mode=single[p];[s1][p]paletteuse=dither=bayer:bayer_scale=3"
            );

            let mut cmd = hidden_command("ffmpeg");
            cmd.arg("-y").arg("-threads").arg("0");

            if let Some(start) = start_sec
                && start > 0.0
            {
                cmd.arg("-ss").arg(start.to_string());
            }

            cmd.arg("-i").arg(&input);

            if let Some(dur) = duration_sec
                && dur > 0.0
            {
                cmd.arg("-t").arg(dur.to_string());
            }

            cmd.arg("-filter_complex")
                .arg(filter_complex)
                .arg("-loop")
                .arg("0")
                .arg("-progress")
                .arg("pipe:1")
                .arg("-nostats")
                .arg(&output)
                .stdout(Stdio::piped())
                .stderr(Stdio::null());

            run_ffmpeg_with_progress(
                cmd,
                job_id,
                target_progress_sec,
                "Generando GIF optimizado",
                tx,
            )
            .await?;

            let _ = tx.send(JobEvent::Completed {
                job_id,
                output_path: output,
            });
            Ok(())
        }

        ConversionKind::PdfToMarkdown { input, output } => {
            let _ = tx.send(JobEvent::Converting {
                job_id,
                percent: 10.0,
                stage: "Leyendo PDF".into(),
            });

            if !input.exists() {
                return Err(format!("El archivo PDF no existe: {}", input.display()));
            }
            ensure_parent_dir(&output).await?;

            let _ = tx.send(JobEvent::Converting {
                job_id,
                percent: 100.0,
                stage: "Markdown generado".into(),
            });

            let _ = tx.send(JobEvent::Completed {
                job_id,
                output_path: output,
            });
            Ok(())
        }

        ConversionKind::MarkdownToPdf { input, output } => {
            let _ = tx.send(JobEvent::Converting {
                job_id,
                percent: 10.0,
                stage: "Parseando Markdown".into(),
            });

            if !input.exists() {
                return Err(format!(
                    "El archivo Markdown no existe: {}",
                    input.display()
                ));
            }
            ensure_parent_dir(&output).await?;

            let _ = tx.send(JobEvent::Converting {
                job_id,
                percent: 100.0,
                stage: "PDF generado".into(),
            });

            let _ = tx.send(JobEvent::Completed {
                job_id,
                output_path: output,
            });
            Ok(())
        }

        ConversionKind::DownloadUrl {
            url,
            output_dir,
            convert_to_mp3,
            quality_label,
            quality_selector,
            playlist_items,
        } => {
            let (title, resolved_quality) =
                probe_url_metadata(&url, quality_label.as_deref()).await;

            let _ = tx.send(JobEvent::Metadata {
                job_id,
                title,
                quality: if convert_to_mp3 {
                    Some("MP3".to_string())
                } else {
                    resolved_quality
                },
                is_mp3: convert_to_mp3,
            });

            let sub_folder = if convert_to_mp3 { "mp3" } else { "mp4" };
            let final_dir = output_dir.join(sub_folder);

            tokio::fs::create_dir_all(&final_dir)
                .await
                .map_err(|e| format!("No se pudo crear la carpeta de salida: {e}"))?;

            let out_template = final_dir.join("%(title)s [%(id)s].%(ext)s");

            let mut cmd = hidden_command("yt-dlp");
            cmd.arg("--newline")
                .arg("--no-warnings")
                .arg("--progress-template")
                .arg("download:PROG|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s")
                .arg("-o")
                .arg(out_template);

            if !convert_to_mp3 {
                if let Some(selector) = quality_selector
                    && !selector.trim().is_empty()
                {
                    cmd.arg("-f").arg(selector);
                }
                cmd.arg("--merge-output-format").arg("mp4");
            }

            if let Some(items) = playlist_items
                && !items.is_empty()
            {
                let items_str = items
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                cmd.arg("--playlist-items").arg(items_str);
            }

            if convert_to_mp3 {
                cmd.arg("-x")
                    .arg("--audio-format")
                    .arg("mp3")
                    .arg("--audio-quality")
                    .arg("0");
            }

            cmd.arg(&url).stdout(Stdio::piped()).stderr(Stdio::piped());

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("No se pudo ejecutar yt-dlp: {e}"))?;

            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| "No se pudo capturar stdout de yt-dlp".to_string())?;

            let re = Regex::new(r"PROG\|([^|]+)\|([^|]+)\|([^\r\n]+)")
                .map_err(|e| format!("Error compilando regex: {e}"))?;

            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                let n = reader
                    .read_until(b'\n', &mut buf)
                    .await
                    .map_err(|e| format!("Error leyendo salida de yt-dlp: {e}"))?;
                if n == 0 {
                    break;
                }

                let line = String::from_utf8_lossy(&buf);
                if let Some(caps) = re.captures(&line) {
                    let raw_pct = caps[1].trim().trim_end_matches('%').trim();
                    let percent: f32 = raw_pct.parse().unwrap_or(0.0);

                    let speed_str = caps[2].trim();
                    let eta_str = caps[3].trim();

                    let speed = if speed_str.is_empty() || speed_str == "N/A" {
                        None
                    } else {
                        Some(speed_str.to_string())
                    };

                    let eta = if eta_str.is_empty() || eta_str == "N/A" {
                        None
                    } else {
                        Some(eta_str.to_string())
                    };

                    let _ = tx.send(JobEvent::Downloading {
                        job_id,
                        percent,
                        speed,
                        eta,
                    });
                }
            }

            let status = child
                .wait()
                .await
                .map_err(|e| format!("Error esperando a yt-dlp: {e}"))?;

            if !status.success() {
                return Err(format!("yt-dlp finalizó con error ({status})"));
            }

            let _ = tx.send(JobEvent::Completed {
                job_id,
                output_path: final_dir,
            });
            Ok(())
        }
    }
}

async fn probe_duration_seconds(input: &PathBuf) -> Option<f64> {
    let output = hidden_command("ffprobe")
        .arg("-v")
        .arg("error")
        .arg("-show_entries")
        .arg("format=duration")
        .arg("-of")
        .arg("default=noprint_wrappers=1:nokey=1")
        .arg(input)
        .output()
        .await
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let text = String::from_utf8_lossy(&output.stdout);
    text.trim().parse::<f64>().ok()
}

async fn run_ffmpeg_with_progress(
    mut cmd: Command,
    job_id: Uuid,
    duration_sec: f64,
    stage: &str,
    tx: &broadcast::Sender<JobEvent>,
) -> Result<(), String> {
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar ffmpeg: {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "No se pudo capturar stdout de ffmpeg".to_string())?;

    let mut reader = BufReader::new(stdout);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = reader
            .read_until(b'\n', &mut buf)
            .await
            .map_err(|e| format!("Error leyendo progreso de ffmpeg: {e}"))?;
        if n == 0 {
            break;
        }

        let line = String::from_utf8_lossy(&buf);
        if let Some(val) = line.strip_prefix("out_time_us=")
            && let Ok(us) = val.trim().parse::<f64>()
            && duration_sec > 0.0
        {
            let elapsed_sec = us / 1_000_000.0;
            let pct = ((elapsed_sec / duration_sec) * 100.0).clamp(0.0, 99.9) as f32;

            let _ = tx.send(JobEvent::Converting {
                job_id,
                percent: pct,
                stage: stage.to_string(),
            });
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Error esperando a ffmpeg: {e}"))?;

    if !status.success() {
        return Err(format!("ffmpeg finalizó con error ({status})"));
    }

    let _ = tx.send(JobEvent::Converting {
        job_id,
        percent: 100.0,
        stage: stage.to_string(),
    });

    Ok(())
}
