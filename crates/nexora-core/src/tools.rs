use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    YtDlp,
    Ffmpeg,
    Ffprobe,
    Deno,
}

impl ToolKind {
    pub fn base_name(&self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
            Self::Ffprobe => "ffprobe",
            Self::Deno => "deno",
        }
    }

    pub fn exe_name(&self) -> String {
        #[cfg(windows)]
        {
            format!("{}.exe", self.base_name())
        }
        #[cfg(not(windows))]
        {
            self.base_name().to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolStatusItem {
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
    pub winget_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolsReport {
    pub items: Vec<ToolStatusItem>,
    pub all_ready: bool,
    pub missing_winget_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WingetProgressEvent {
    pub pkg_id: String,
    pub index: usize,
    pub total: usize,
    pub stage: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
struct ResolvedCache {
    paths: HashMap<ToolKind, Option<PathBuf>>,
    extra_dirs: Vec<PathBuf>,
}

static CACHE: OnceLock<RwLock<Option<ResolvedCache>>> = OnceLock::new();

fn cache_lock() -> &'static RwLock<Option<ResolvedCache>> {
    CACHE.get_or_init(|| RwLock::new(None))
}

pub fn invalidate_cache() {
    if let Ok(mut guard) = cache_lock().write() {
        *guard = None;
    }
}

fn push_unique_dir(dirs: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, dir: PathBuf) {
    if dir.as_os_str().is_empty() {
        return;
    }
    if seen.insert(dir.clone()) {
        dirs.push(dir);
    }
}

fn collect_subdir_candidates(root: &Path, dirs: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    push_unique_dir(dirs, seen, root.to_path_buf());
    push_unique_dir(dirs, seen, root.join("bin"));
    if let Ok(sub_entries) = std::fs::read_dir(root) {
        for sub in sub_entries.flatten() {
            let sub_path = sub.path();
            if sub_path.is_dir() {
                push_unique_dir(dirs, seen, sub_path.clone());
                push_unique_dir(dirs, seen, sub_path.join("bin"));
            }
        }
    }
}

fn candidate_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(exe_path) = env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        push_unique_dir(&mut dirs, &mut seen, exe_dir.to_path_buf());
        push_unique_dir(&mut dirs, &mut seen, exe_dir.join("tools"));
    }

    if let Ok(cwd) = env::current_dir() {
        push_unique_dir(&mut dirs, &mut seen, cwd.clone());
        push_unique_dir(&mut dirs, &mut seen, cwd.join("tools"));
    }

    #[cfg(windows)]
    {
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            push_unique_dir(
                &mut dirs,
                &mut seen,
                local_app_data.join(r"Microsoft\WinGet\Links"),
            );
            push_unique_dir(&mut dirs, &mut seen, local_app_data.join(r"Programs\deno"));
            push_unique_dir(&mut dirs, &mut seen, local_app_data.join("deno"));

            let packages_dir = local_app_data.join(r"Microsoft\WinGet\Packages");
            if let Ok(entries) = std::fs::read_dir(&packages_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if name.starts_with("yt-dlp.yt-dlp")
                        || name.starts_with("gyan.ffmpeg")
                        || name.starts_with("denoland.deno")
                    {
                        collect_subdir_candidates(&path, &mut dirs, &mut seen);
                    }
                }
            }
        }

        if let Some(user_profile) = env::var_os("USERPROFILE").map(PathBuf::from) {
            push_unique_dir(&mut dirs, &mut seen, user_profile.join(r".deno\bin"));
        }
    }

    dirs
}

fn find_in_env_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_in_candidates(exe_name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn ensure_resolved() -> ResolvedCache {
    if let Ok(guard) = cache_lock().read()
        && let Some(cached) = guard.as_ref()
    {
        let still_valid = cached.paths.values().all(|opt| match opt {
            Some(p) => p.is_file(),
            None => true,
        });
        if still_valid {
            return cached.clone();
        }
    }

    let candidate_dirs = candidate_directories();
    let tools = [
        ToolKind::YtDlp,
        ToolKind::Ffmpeg,
        ToolKind::Ffprobe,
        ToolKind::Deno,
    ];

    let mut paths = HashMap::new();
    let mut extra_dirs = Vec::new();
    let mut seen_extra = HashSet::new();

    for tool in tools {
        let exe_name = tool.exe_name();
        let found =
            find_in_candidates(&exe_name, &candidate_dirs).or_else(|| find_in_env_path(&exe_name));

        if let Some(ref full_path) = found
            && let Some(parent) = full_path.parent()
            && seen_extra.insert(parent.to_path_buf())
        {
            extra_dirs.push(parent.to_path_buf());
        }

        paths.insert(tool, found);
    }

    let resolved = ResolvedCache { paths, extra_dirs };

    if let Ok(mut guard) = cache_lock().write() {
        *guard = Some(resolved.clone());
    }

    resolved
}

pub fn resolve_tool_program(program: &str) -> OsString {
    let tool = match program.trim().to_lowercase().as_str() {
        "yt-dlp" | "yt-dlp.exe" => Some(ToolKind::YtDlp),
        "ffmpeg" | "ffmpeg.exe" => Some(ToolKind::Ffmpeg),
        "ffprobe" | "ffprobe.exe" => Some(ToolKind::Ffprobe),
        "deno" | "deno.exe" => Some(ToolKind::Deno),
        _ => None,
    };

    if let Some(kind) = tool {
        let resolved = ensure_resolved();
        if let Some(Some(path)) = resolved.paths.get(&kind) {
            return path.as_os_str().to_os_string();
        }
    }

    Path::new(program).as_os_str().to_os_string()
}

pub fn build_child_path() -> OsString {
    let resolved = ensure_resolved();
    let mut combined: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for dir in resolved.extra_dirs {
        if seen.insert(dir.clone()) {
            combined.push(dir);
        }
    }

    if let Some(current_path) = env::var_os("PATH") {
        for dir in env::split_paths(&current_path) {
            if seen.insert(dir.clone()) {
                combined.push(dir);
            }
        }
    }

    env::join_paths(combined).unwrap_or_else(|_| env::var_os("PATH").unwrap_or_default())
}

/// Aplica al `PATH` del proceso actual las carpetas detectadas para las herramientas.
pub fn apply_detected_path_to_current_process() {
    let combined = build_child_path();
    if !combined.is_empty() {
        unsafe {
            env::set_var("PATH", combined);
        }
    }
}

pub fn inspect_tools_status() -> ToolsReport {
    invalidate_cache();
    let resolved = ensure_resolved();
    apply_detected_path_to_current_process();

    let specs: [(ToolKind, Option<&'static str>); 4] = [
        (ToolKind::YtDlp, Some("yt-dlp.yt-dlp")),
        (ToolKind::Ffmpeg, Some("Gyan.FFmpeg")),
        (ToolKind::Ffprobe, Some("Gyan.FFmpeg")),
        (ToolKind::Deno, Some("DenoLand.Deno")),
    ];

    let mut items = Vec::with_capacity(specs.len());
    let mut missing_set = HashSet::new();

    for (kind, winget_id) in specs {
        let found_path = resolved
            .paths
            .get(&kind)
            .and_then(|opt| opt.clone())
            .or_else(|| find_in_env_path(&kind.exe_name()));

        let available = found_path.is_some();
        if !available && let Some(pkg) = winget_id {
            missing_set.insert(pkg.to_string());
        }

        items.push(ToolStatusItem {
            name: kind.base_name().to_string(),
            available,
            path: found_path.map(|p| p.to_string_lossy().to_string()),
            winget_id: winget_id.map(|s| s.to_string()),
        });
    }

    let missing_winget_ids: Vec<String> = missing_set.into_iter().collect();
    let all_ready = items.iter().all(|i| i.available);

    ToolsReport {
        items,
        all_ready,
        missing_winget_ids,
    }
}

#[cfg(windows)]
fn resolve_winget_executable() -> OsString {
    if let Some(found) = find_in_env_path("winget.exe") {
        return found.into_os_string();
    }

    if let Some(local_app_data) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let winget_apps = local_app_data.join(r"Microsoft\WindowsApps\winget.exe");
        if winget_apps.is_file() {
            return winget_apps.into_os_string();
        }
    }

    OsString::from("winget.exe")
}

#[cfg(windows)]
fn is_already_satisfied_winget_output(combined_lower: &str) -> bool {
    combined_lower.contains("no se ha encontrado ninguna actualización disponible")
        || combined_lower.contains("no hay versiones más recientes")
        || combined_lower.contains("no applicable upgrade found")
        || combined_lower.contains("no newer package versions")
        || combined_lower.contains("already installed")
        || combined_lower.contains("ya se encuentra instalado")
}

pub async fn install_tools_with_winget<F>(
    winget_ids: Vec<String>,
    mut on_progress: F,
) -> Result<ToolsReport, String>
where
    F: FnMut(WingetProgressEvent),
{
    #[cfg(not(windows))]
    {
        let _ = (winget_ids, on_progress);
        return Err("La instalación automática con winget solo está disponible en Windows.".into());
    }

    #[cfg(windows)]
    {
        if winget_ids.is_empty() {
            let report = inspect_tools_status();
            apply_detected_path_to_current_process();
            return Ok(report);
        }

        let mut unique_ids = Vec::new();
        let mut seen = HashSet::new();
        for id in winget_ids {
            let trimmed = id.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
                unique_ids.push(trimmed.to_string());
            }
        }

        let total = unique_ids.len();
        let winget_bin = resolve_winget_executable();

        for (idx, pkg_id) in unique_ids.into_iter().enumerate() {
            let step_num = idx + 1;
            on_progress(WingetProgressEvent {
                pkg_id: pkg_id.clone(),
                index: step_num,
                total,
                stage: "installing".to_string(),
                detail: None,
            });

            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let mut cmd = tokio::process::Command::new(&winget_bin);
            cmd.arg("install")
                .arg("--id")
                .arg(&pkg_id)
                .arg("--exact")
                .arg("--source")
                .arg("winget")
                .arg("--accept-source-agreements")
                .arg("--accept-package-agreements");
            cmd.creation_flags(CREATE_NO_WINDOW);

            let out = match cmd.output().await {
                Ok(o) => o,
                Err(e) => {
                    let msg = format!("No se pudo ejecutar winget para {pkg_id}: {e}");
                    on_progress(WingetProgressEvent {
                        pkg_id,
                        index: step_num,
                        total,
                        stage: "error".to_string(),
                        detail: Some(msg.clone()),
                    });
                    return Err(msg);
                }
            };

            if !out.status.success() {
                let stderr_txt = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout_txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let combined = format!("{stderr_txt}\n{stdout_txt}");

                if is_already_satisfied_winget_output(&combined.to_lowercase()) {
                    on_progress(WingetProgressEvent {
                        pkg_id,
                        index: step_num,
                        total,
                        stage: "already_satisfied".to_string(),
                        detail: None,
                    });
                    continue;
                }

                let detail = if !stderr_txt.is_empty() && !stdout_txt.is_empty() {
                    format!("{stderr_txt} | {stdout_txt}")
                } else if !stderr_txt.is_empty() {
                    stderr_txt
                } else if !stdout_txt.is_empty() {
                    stdout_txt
                } else if let Some(code) = out.status.code() {
                    format!("código de salida {code}")
                } else {
                    "proceso terminado sin código de salida".to_string()
                };

                let err_msg = format!("winget falló al instalar {pkg_id}: {detail}");
                on_progress(WingetProgressEvent {
                    pkg_id,
                    index: step_num,
                    total,
                    stage: "error".to_string(),
                    detail: Some(err_msg.clone()),
                });
                return Err(err_msg);
            }

            on_progress(WingetProgressEvent {
                pkg_id,
                index: step_num,
                total,
                stage: "installed".to_string(),
                detail: None,
            });
        }

        let report = inspect_tools_status();
        apply_detected_path_to_current_process();
        Ok(report)
    }
}
