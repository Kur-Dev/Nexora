//! Configuración persistente de Nexora, compartida por CLI y Desktop.
//!
//! Se guarda como JSON en la carpeta de configuración del sistema:
//!   Windows: C:\Users\<usuario>\AppData\Roaming\Nexora\settings.json
//!   Linux:   ~/.config/Nexora/settings.json
//!   macOS:   ~/Library/Application Support/Nexora/settings.json

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Carpeta base donde se guardan las descargas (dentro se crean `mp3/` y `mp4/`).
    pub download_dir: Option<PathBuf>,
    /// Navegador para `--cookies-from-browser` (ej. `"firefox"`, `"chrome"`, o `None`).
    pub cookies_browser: Option<String>,
}

/// Ruta del archivo `settings.json`.
pub fn settings_file() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Nexora")
        .join("settings.json")
}

/// Lee la configuración. Si no existe o está dañada, devuelve la de fábrica.
pub fn load() -> Settings {
    std::fs::read_to_string(settings_file())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save(settings: &Settings) -> Result<(), String> {
    let path = settings_file();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta de configuración: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("No se pudo guardar la configuración: {e}"))
}

/// Carpeta por defecto si el usuario nunca eligió una: `<Descargas>/Nexora`.
pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Nexora")
}

/// Carpeta de descargas a usar: la guardada por el usuario o la de por defecto.
pub fn download_dir() -> PathBuf {
    load()
        .download_dir
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(default_download_dir)
}

/// Guarda una nueva carpeta de descargas (la crea si no existe).
/// Devuelve la ruta absoluta que quedó guardada.
pub fn set_download_dir(dir: impl AsRef<Path>) -> Result<PathBuf, String> {
    let dir = dir.as_ref();
    if dir.as_os_str().is_empty() {
        return Err("La carpeta no puede estar vacía.".into());
    }

    let absolute = std::path::absolute(dir).map_err(|e| format!("Ruta inválida: {e}"))?;
    std::fs::create_dir_all(&absolute)
        .map_err(|e| format!("No se pudo crear la carpeta {}: {e}", absolute.display()))?;

    let mut settings = load();
    settings.download_dir = Some(absolute.clone());
    save(&settings)?;
    Ok(absolute)
}

/// Vuelve a la carpeta por defecto. Devuelve cuál es.
pub fn reset_download_dir() -> Result<PathBuf, String> {
    let mut settings = load();
    settings.download_dir = None;
    save(&settings)?;
    Ok(default_download_dir())
}

pub fn cookies_browser() -> Option<String> {
    load()
        .cookies_browser
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
}

pub fn set_cookies_browser(browser: Option<String>) -> Result<Option<String>, String> {
    let normalized = browser
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "none");

    let mut settings = load();
    settings.cookies_browser = normalized.clone();
    save(&settings)?;
    Ok(normalized)
}
