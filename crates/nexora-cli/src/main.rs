use clap::{Parser, Subcommand};
use console::{Style, style};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use nexora_core::{
    ConcurrencyConfig, ConversionKind, JobEvent, JobManager, Language, PlaylistInfo, Translations,
    inspect_playlist,
};
use std::collections::{BTreeSet, HashMap};
use std::io::{self, Write};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Parser, Debug)]
#[command(
    name = "nexora",
    about = "Nexora CLI — Media converter & URL downloader in Rust"
)]
struct Cli {
    /// Interface language: en (default), es-AR, or custom code (e.g. ru)
    #[arg(long, default_value = "en", global = true)]
    lang: String,

    /// Maximum simultaneous downloads
    #[arg(long, default_value_t = 2, global = true)]
    max_downloads: usize,

    /// Maximum simultaneous conversions
    #[arg(long, default_value_t = 2, global = true)]
    max_conversions: usize,

    /// Max entries to inspect/display in mixes or playlists
    #[arg(long, default_value_t = 30, global = true)]
    playlist_limit: usize,

    /// Interactive menu when no subcommand is provided
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Convert one or more video/audio files to MP3
    Mp3 {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short, long, default_value_t = 192)]
        bitrate: u16,
    },

    /// Convert one or more video files to GIF (optional trim, dimensions and FPS)
    Gif {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, default_value_t = 12)]
        fps: u8,
        #[arg(long, default_value_t = 480)]
        width: u16,
        #[arg(long)]
        start: Option<f64>,
        #[arg(long)]
        duration: Option<f64>,
    },

    /// Download content from URL(s)
    Download {
        #[arg(required = true)]
        urls: Vec<String>,
        /// Base folder to save into (default: the saved folder, or Downloads/Nexora)
        #[arg(short, long)]
        output_dir: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        mp3: bool,
    },

    /// Show or change the default download folder
    Folder {
        /// New default folder (omit to just show the current one)
        path: Option<PathBuf>,
        /// Go back to the original default (Downloads/Nexora)
        #[arg(long, conflicts_with = "path")]
        reset: bool,
    },
}

enum MixDecision {
    DownloadAll,
    Selected(Vec<usize>),
    Cancel,
}

enum MainMenuOutcome {
    Exit,
    CancelToMenu,
    Jobs(Vec<ConversionKind>),
}

/// Ruta de salida de una conversión.
/// - Con carpeta elegida: el archivo va directo ahí.
/// - Sin carpeta elegida: `<carpeta de descargas>/<mp3|gif>/`
///   (la misma carpeta base que usan las descargas).
fn convert_output_path(input: &PathBuf, sub_folder: &str, custom_dir: &Option<PathBuf>) -> PathBuf {
    let dir = match custom_dir {
        Some(dir) => dir.clone(),
        None => nexora_core::settings::download_dir().join(sub_folder),
    };
    let file_stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "salida".to_string());
    dir.join(format!("{file_stem}.{sub_folder}"))
}

/// Pregunta dónde guardar las conversiones y muestra el destino por defecto.
/// - `Ok(None)`: ENTER, se usa `<carpeta de descargas>/<mp3|gif>`.
/// - `Ok(Some(dir))`: todo va directo a la carpeta elegida.
/// - `Err(())`: canceló el explorador de carpetas.
fn prompt_convert_output_dir(sub_folder: &str, is_es_ar: bool) -> Result<Option<PathBuf>, ()> {
    let default_dir = nexora_core::settings::download_dir().join(sub_folder);

    let prompt_txt = if is_es_ar {
        format!(
            "Carpeta destino [{}] (ENTER = esa, f = explorador, o pegá una ruta):",
            default_dir.display()
        )
    } else {
        format!(
            "Output folder [{}] (ENTER = that one, f = file explorer, or paste a path):",
            default_dir.display()
        )
    };
    let answer = prompt_line(&format!("{} ", style(prompt_txt).white()));

    if answer.is_empty() {
        return Ok(None);
    }

    if answer.eq_ignore_ascii_case("f") {
        let mut dialog = rfd::FileDialog::new().set_title(if is_es_ar {
            "Elegí la carpeta de destino"
        } else {
            "Choose the output folder"
        });
        let start_dir = nexora_core::settings::download_dir();
        if start_dir.exists() {
            dialog = dialog.set_directory(&start_dir);
        }
        return dialog.pick_folder().map(Some).ok_or(());
    }

    Ok(Some(PathBuf::from(
        answer.trim_matches(|c| c == '"' || c == '\''),
    )))
}

fn pick_files_from_dialog(is_es_ar: bool) -> Vec<PathBuf> {
    let title = if is_es_ar {
        "Elegí uno o más archivos multimedia (Ctrl/Shift para varios)"
    } else {
        "Select one or more media files (Ctrl/Shift for multiple)"
    };

    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(
            "Video / Audio",
            &["mp4", "webm", "mkv", "mov", "avi", "m4v", "mp3"],
        )
        .pick_files()
        .unwrap_or_default()
}

fn create_bar(mp: &MultiProgress, initial_msg: String) -> ProgressBar {
    let pb = mp.add(ProgressBar::new(100));
    let bar_style = ProgressStyle::with_template(
        "{spinner:.magenta} [{elapsed_precise}] [{bar:30.magenta/236}] {pos:>3}% {msg}",
    )
    .unwrap_or_else(|_| ProgressStyle::default_bar())
    .progress_chars("━╸─");

    pb.set_style(bar_style);
    pb.set_message(initial_msg);
    pb.enable_steady_tick(std::time::Duration::from_millis(120));
    pb
}

fn prompt_line(label: &str) -> String {
    print!("{label}");
    let _ = io::stdout().flush();

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return String::new();
    }
    input.trim().to_string()
}

fn prompt_optional_f64(label: &str) -> Option<f64> {
    let raw = prompt_line(label);
    let cleaned = raw.trim_matches(|c| c == '"' || c == '\'').trim();
    if cleaned.is_empty() {
        return None;
    }
    cleaned.replace(',', ".").parse::<f64>().ok()
}

fn split_quoted_paths(raw: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut current = String::new();
    let mut active_quote: Option<char> = None;

    for ch in raw.chars() {
        if ch == '"' || ch == '\'' {
            match active_quote {
                Some(q) if q == ch => active_quote = None,
                None => active_quote = Some(ch),
                Some(_) => current.push(ch),
            }
        } else if ch.is_whitespace() && active_quote.is_none() {
            let trimmed = current
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .trim();
            if !trimmed.is_empty() {
                paths.push(PathBuf::from(trimmed));
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }

    let trimmed = current
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim();
    if !trimmed.is_empty() {
        paths.push(PathBuf::from(trimmed));
    }

    paths
}

fn parse_mix_decision(raw: &str, max_len: usize) -> MixDecision {
    let lower = raw.trim().to_lowercase();

    if lower == "t" || lower == "a" || lower == "all" || lower == "todo" || lower == "todos" {
        return MixDecision::DownloadAll;
    }

    if lower.is_empty() {
        return MixDecision::Cancel;
    }

    let mut set = BTreeSet::new();
    for token in lower.split(',') {
        let part = token.trim();
        if part.is_empty() {
            return MixDecision::Cancel;
        }
        if let Some((a_str, b_str)) = part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a_str.trim().parse::<usize>(), b_str.trim().parse::<usize>()) {
                if a == 0 || b == 0 || a > max_len || b > max_len {
                    return MixDecision::Cancel;
                }
                let (start, end) = if a <= b { (a, b) } else { (b, a) };
                for n in start..=end {
                    set.insert(n);
                }
            } else {
                return MixDecision::Cancel;
            }
        } else if let Ok(n) = part.parse::<usize>() {
            if n == 0 || n > max_len {
                return MixDecision::Cancel;
            }
            set.insert(n);
        } else {
            return MixDecision::Cancel;
        }
    }

    if set.is_empty() {
        MixDecision::Cancel
    } else {
        MixDecision::Selected(set.into_iter().collect())
    }
}

async fn resolve_download_jobs_for_url(
    url: String,
    output_dir: PathBuf,
    convert_to_mp3: bool,
    playlist_limit: usize,
    is_es_ar: bool,
) -> Result<Vec<ConversionKind>, ()> {
    let inspecting_msg = if is_es_ar {
        "Analizando enlace:"
    } else {
        "Inspecting URL:"
    };
    println!("{} {}", style(inspecting_msg).magenta(), style(&url).dim());

    let inspected: Result<Option<PlaylistInfo>, String> =
        inspect_playlist(&url, playlist_limit).await;

    match inspected {
        Ok(Some(info)) => {
            println!();
            if is_es_ar {
                println!(
                    "{} {} ({} temas mostrados, límite {})",
                    style("Mix / Lista detectada:").bold().magenta(),
                    style(&info.title).bold().white(),
                    info.entries.len(),
                    playlist_limit
                );
            } else {
                println!(
                    "{} {} ({} items shown, limit {})",
                    style("Playlist / Mix detected:").bold().magenta(),
                    style(&info.title).bold().white(),
                    info.entries.len(),
                    playlist_limit
                );
            }

            for entry in &info.entries {
                println!(
                    "  {} {}",
                    style(format!("{:>2})", entry.index)).bold().magenta(),
                    style(&entry.title).white()
                );
            }

            println!();
            if is_es_ar {
                println!(
                    "  {} Descargar todo lo mostrado",
                    style("[T]").bold().magenta()
                );
                println!(
                    "  {} Elegir temas (ej: 1, 3, 5-7)",
                    style("[números]").bold().magenta()
                );
                println!(
                    "  {} Cancelar y volver al menú",
                    style("[ENTER]").bold().red()
                );
            } else {
                println!("  {} Download all shown", style("[A]").bold().magenta());
                println!(
                    "  {} Pick items (e.g. 1, 3, 5-7)",
                    style("[numbers]").bold().magenta()
                );
                println!("  {} Cancel and return", style("[ENTER]").bold().red());
            }

            let prompt_txt = if is_es_ar {
                "Elegí opción [T / números / ENTER para cancelar]:"
            } else {
                "Choose option [A / numbers / ENTER to cancel]:"
            };
            let answer = prompt_line(&format!("{} ", style(prompt_txt).bold().white()));

            match parse_mix_decision(&answer, info.entries.len()) {
                MixDecision::Cancel => {
                    println!(
                        "{}",
                        style(if is_es_ar { "Cancelado." } else { "Cancelled." }).yellow()
                    );
                    Err(())
                }
                MixDecision::DownloadAll => Ok(vec![ConversionKind::DownloadUrl {
                    url,
                    output_dir,
                    convert_to_mp3,
                    quality_label: None,
                    quality_selector: None,
                    playlist_items: None,
                }]),
                MixDecision::Selected(chosen) => Ok(vec![ConversionKind::DownloadUrl {
                    url,
                    output_dir,
                    convert_to_mp3,
                    quality_label: None,
                    quality_selector: None,
                    playlist_items: Some(chosen),
                }]),
            }
        }
        Ok(None) => Ok(vec![ConversionKind::DownloadUrl {
            url,
            output_dir,
            convert_to_mp3,
            quality_label: None,
            quality_selector: None,
            playlist_items: None,
        }]),
        Err(err) => {
            println!(
                "{} {}",
                style(if is_es_ar {
                    "Error al leer enlace:"
                } else {
                    "Failed to inspect URL:"
                })
                .red()
                .bold(),
                style(err).red()
            );
            Err(())
        }
    }
}

fn print_banner(t: &Translations, is_es_ar: bool) {
    let title = Style::new().bold().magenta();
    let muted = Style::new().dim();
    println!();
    println!(
        "{}",
        title.apply_to("╔══════════════════════════════════════════════╗")
    );
    println!(
        "{}",
        title.apply_to("║                  NEXORA CLI                  ║")
    );
    println!(
        "{}",
        title.apply_to("╚══════════════════════════════════════════════╝")
    );
    let exit_hint = if is_es_ar {
        "ENTER en menú = salir"
    } else {
        "ENTER on menu = exit"
    };
    println!(
        "{}",
        muted.apply_to(&format!("  {} ({exit_hint})", t.subtitle))
    );
    println!();
}

async fn interactive_menu(
    playlist_limit: usize,
    t: &Translations,
    is_es_ar: bool,
) -> MainMenuOutcome {
    print_banner(t, is_es_ar);
    println!("  {} {}", style("[1]").bold().magenta(), t.menu_convert);
    println!("  {} {}", style("[2]").bold().magenta(), t.menu_download);
    println!("  {} {}", style("[ENTER]").bold().red(), t.menu_exit);
    println!();

    let prompt_main = if is_es_ar {
        "Elegí una opción [1/2 o ENTER para salir]:"
    } else {
        "Choose an option [1/2 or ENTER to exit]:"
    };
    let choice = prompt_line(&format!("{} ", style(prompt_main).bold().white()));

    if choice.is_empty() {
        return MainMenuOutcome::Exit;
    }

    if choice != "1" && choice != "2" {
        println!(
            "{} {}",
            style(if is_es_ar {
                "Opción no válida:"
            } else {
                "Invalid choice:"
            })
            .red()
            .bold(),
            choice
        );
        return MainMenuOutcome::CancelToMenu;
    }

    if choice == "2" {
        let urls_prompt = if is_es_ar {
            "Pegá una o más URLs (ENTER vacío para cancelar):"
        } else {
            "Paste one or more URLs (empty ENTER to cancel):"
        };
        let urls_raw = prompt_line(&format!("{} ", style(urls_prompt).bold().white()));

        let urls: Vec<String> = urls_raw
            .split_whitespace()
            .map(|s| s.trim_matches(|c| c == '"' || c == '\'').to_string())
            .filter(|s| !s.is_empty())
            .collect();

        if urls.is_empty() {
            return MainMenuOutcome::CancelToMenu;
        }

        let saved_dir = nexora_core::settings::download_dir();
        let dir_prompt = if is_es_ar {
            format!(
                "Carpeta base destino [{}] (ENTER = esa, f = explorador):",
                saved_dir.display()
            )
        } else {
            format!(
                "Base output folder [{}] (ENTER = that one, f = file explorer):",
                saved_dir.display()
            )
        };
        let out_dir_str = prompt_line(&format!("{} ", style(dir_prompt).white()));

        let output_dir = if out_dir_str.is_empty() {
            saved_dir
        } else {
            let chosen = if out_dir_str.eq_ignore_ascii_case("f") {
                let mut dialog = rfd::FileDialog::new().set_title(if is_es_ar {
                    "Elegí la carpeta de descargas"
                } else {
                    "Choose the download folder"
                });
                if saved_dir.exists() {
                    dialog = dialog.set_directory(&saved_dir);
                }
                match dialog.pick_folder() {
                    Some(folder) => folder,
                    None => return MainMenuOutcome::CancelToMenu,
                }
            } else {
                PathBuf::from(out_dir_str.trim_matches(|c| c == '"' || c == '\''))
            };

            if chosen == saved_dir {
                chosen
            } else {
                let remember_prompt = if is_es_ar {
                    "¿Guardar como carpeta predeterminada? (s/N):"
                } else {
                    "Save as default folder? (y/N):"
                };
                let remember =
                    prompt_line(&format!("{} ", style(remember_prompt).white())).to_lowercase();

                if matches!(remember.as_str(), "s" | "si" | "sí" | "y" | "yes") {
                    match nexora_core::settings::set_download_dir(&chosen) {
                        Ok(saved) => {
                            println!(
                                "{} {}",
                                style(if is_es_ar {
                                    "Carpeta predeterminada guardada:"
                                } else {
                                    "Default folder saved:"
                                })
                                .green()
                                .bold(),
                                saved.display()
                            );
                            saved
                        }
                        Err(err) => {
                            println!("{} {}", style("Error:").red().bold(), err);
                            chosen
                        }
                    }
                } else {
                    chosen
                }
            }
        };

        let mp3_prompt = if is_es_ar {
            "¿Convertir a MP3 al descargar? (s/N):"
        } else {
            "Convert to MP3 on download? (y/N):"
        };
        let mp3_ans = prompt_line(&format!("{} ", style(mp3_prompt).white())).to_lowercase();
        let convert_to_mp3 = matches!(mp3_ans.as_str(), "s" | "si" | "sí" | "y" | "yes");

        let mut jobs = Vec::new();
        for url in urls {
            match resolve_download_jobs_for_url(
                url,
                output_dir.clone(),
                convert_to_mp3,
                playlist_limit,
                is_es_ar,
            )
            .await
            {
                Ok(mut resolved) => jobs.append(&mut resolved),
                Err(()) => return MainMenuOutcome::CancelToMenu,
            }
        }
        return MainMenuOutcome::Jobs(jobs);
    }

    println!();
    if is_es_ar {
        println!(
            "  {} Abrir explorador / carpeta para elegir 1 o más archivos",
            style("[f]").bold().magenta()
        );
        println!(
            "  {} Pegar ruta(s) entre comillas",
            style("[r]").bold().magenta()
        );
        println!("  {} Cancelar", style("[ENTER]").bold().red());
    } else {
        println!(
            "  {} Open file explorer / folder to pick 1 or more files",
            style("[f]").bold().magenta()
        );
        println!(
            "  {} Paste quoted file path(s)",
            style("[r]").bold().magenta()
        );
        println!("  {} Cancel", style("[ENTER]").bold().red());
    }

    let mode_prompt = if is_es_ar {
        "¿Cómo querés elegir archivo(s)? [f / r / ENTER]:"
    } else {
        "How do you want to pick file(s)? [f / r / ENTER]:"
    };
    let pick_mode = prompt_line(&format!("{} ", style(mode_prompt).bold().white())).to_lowercase();

    if pick_mode.is_empty() {
        return MainMenuOutcome::CancelToMenu;
    }

    let inputs = if matches!(pick_mode.as_str(), "f" | "carpeta" | "folder" | "explorer") {
        let picked = pick_files_from_dialog(is_es_ar);
        if picked.is_empty() {
            return MainMenuOutcome::CancelToMenu;
        }
        for p in &picked {
            println!("  {} {}", style("•").magenta(), style(p.display()).white());
        }
        picked
    } else if matches!(
        pick_mode.as_str(),
        "r" | "ruta" | "rutas" | "path" | "paths"
    ) {
        let raw_prompt = if is_es_ar {
            "Ruta(s) de archivo(s) entre comillas:"
        } else {
            "Quoted file path(s):"
        };
        let files_raw = prompt_line(&format!("{} ", style(raw_prompt).bold().white()));
        let parsed = split_quoted_paths(&files_raw);
        if parsed.is_empty() {
            return MainMenuOutcome::CancelToMenu;
        }
        parsed
    } else {
        return MainMenuOutcome::CancelToMenu;
    };

    println!();
    println!("  {} MP3 (.../mp3)", style("[a]").bold().magenta());
    println!(
        "  {} GIF (.../gif, con recorte opcional)",
        style("[b]").bold().magenta()
    );

    let fmt_prompt = if is_es_ar {
        "Elegí formato [a/b]:"
    } else {
        "Choose format [a/b]:"
    };
    let target = prompt_line(&format!("{} ", style(fmt_prompt).bold().white())).to_lowercase();

    if target == "b" || target == "gif" {
        if inputs.len() > 3 && is_es_ar {
            println!(
                "{}",
                style("Tip: convertir muchos videos largos a GIF lleva tiempo. Usá inicio y duración cortos si querés rapidez.")
                    .yellow()
            );
        }

        let start_sec = prompt_optional_f64(&format!(
            "{} ",
            style(if is_es_ar {
                "Desde qué segundo empezar (Enter = 0):"
            } else {
                "Start second (Enter = 0):"
            })
            .white()
        ));
        let duration_sec = prompt_optional_f64(&format!(
            "{} ",
            style(if is_es_ar {
                "Duración en seg (ej: 5, Enter = todo):"
            } else {
                "Duration in sec (e.g. 5, Enter = full):"
            })
            .white()
        ));
        let fps: u8 = prompt_optional_f64(&format!("{} ", style("FPS [12]:").white()))
            .map(|v| v.clamp(1.0, 60.0) as u8)
            .unwrap_or(12);
        let width: u16 = prompt_optional_f64(&format!(
            "{} ",
            style(if is_es_ar {
                "Ancho en px [480]:"
            } else {
                "Width in px [480]:"
            })
            .white()
        ))
        .map(|v| v.clamp(120.0, 1920.0) as u16)
        .unwrap_or(480);

        let custom_dir = match prompt_convert_output_dir("gif", is_es_ar) {
            Ok(dir) => dir,
            Err(()) => return MainMenuOutcome::CancelToMenu,
        };

        MainMenuOutcome::Jobs(
            inputs
                .into_iter()
                .map(|input| {
                    let output = convert_output_path(&input, "gif", &custom_dir);
                    ConversionKind::Mp4ToGif {
                        input,
                        output,
                        fps: Some(fps),
                        width: Some(width),
                        height: None,
                        start_sec,
                        duration_sec,
                    }
                })
                .collect(),
        )
    } else if target == "a" || target == "mp3" {
        let bitrate: u16 =
            prompt_optional_f64(&format!("{} ", style("Bitrate kbps [192]:").white()))
                .map(|v| v.clamp(64.0, 320.0) as u16)
                .unwrap_or(192);

        let custom_dir = match prompt_convert_output_dir("mp3", is_es_ar) {
            Ok(dir) => dir,
            Err(()) => return MainMenuOutcome::CancelToMenu,
        };

        MainMenuOutcome::Jobs(
            inputs
                .into_iter()
                .map(|input| {
                    let output = convert_output_path(&input, "mp3", &custom_dir);
                    ConversionKind::Mp4ToMp3 {
                        input,
                        output,
                        bitrate_kbps: bitrate,
                    }
                })
                .collect(),
        )
    } else {
        MainMenuOutcome::CancelToMenu
    }
}

async fn run_batch(manager: &JobManager, jobs: Vec<ConversionKind>, is_es_ar: bool) {
    let total_jobs = jobs.len();
    if total_jobs == 0 {
        return;
    }

    let mut rx = manager.subscribe();

    for job in jobs {
        manager.enqueue(job);
    }

    let mp = MultiProgress::new();
    let mut bars: HashMap<Uuid, ProgressBar> = HashMap::new();
    let mut finished_jobs: usize = 0;

    while finished_jobs < total_jobs {
        match rx.recv().await {
            Ok(event) => match event {
                JobEvent::Queued { job_id } => {
                    let short_id = &job_id.to_string()[..8];
                    let msg = if is_es_ar {
                        format!("En cola ({short_id})")
                    } else {
                        format!("Queued ({short_id})")
                    };
                    let pb = create_bar(&mp, style(msg).dim().to_string());
                    bars.insert(job_id, pb);
                }
                JobEvent::Metadata {
                    job_id,
                    title,
                    quality,
                    is_mp3,
                } => {
                    if let Some(pb) = bars.get(&job_id) {
                        let q = quality.unwrap_or_else(|| {
                            if is_mp3 {
                                "MP3".to_string()
                            } else {
                                "Video".to_string()
                            }
                        });
                        pb.set_message(format!(
                            "{} {}",
                            style(title).white().bold(),
                            style(format!("[{q}]")).magenta()
                        ));
                    }
                }
                JobEvent::Downloading {
                    job_id,
                    percent,
                    speed,
                    eta,
                } => {
                    let pb = bars
                        .entry(job_id)
                        .or_insert_with(|| create_bar(&mp, "Downloading".into()));
                    pb.set_position(percent.clamp(0.0, 100.0) as u64);

                    let speed_txt = speed.unwrap_or_else(|| "--".into());
                    let eta_txt = eta.unwrap_or_else(|| "--".into());
                    let label = if is_es_ar {
                        "Descargando"
                    } else {
                        "Downloading"
                    };
                    pb.set_message(format!(
                        "{} {} {} {}",
                        style(label).magenta().bold(),
                        style("|").dim(),
                        style(speed_txt).white(),
                        style(format!("| ETA {eta_txt}")).dim()
                    ));
                }
                JobEvent::Converting {
                    job_id,
                    percent,
                    stage,
                } => {
                    let pb = bars
                        .entry(job_id)
                        .or_insert_with(|| create_bar(&mp, stage.clone()));
                    pb.set_position(percent.clamp(0.0, 100.0) as u64);
                    pb.set_message(format!("{}", style(stage).magenta().bold()));
                }
                JobEvent::Completed {
                    job_id,
                    output_path,
                } => {
                    if let Some(pb) = bars.get(&job_id) {
                        pb.set_position(100);
                        let done_lbl = if is_es_ar { "Listo ->" } else { "Done ->" };
                        pb.finish_with_message(format!(
                            "{} {}",
                            style(done_lbl).green().bold(),
                            style(output_path.display()).white()
                        ));
                    }
                    finished_jobs += 1;
                }
                JobEvent::Cancelled { job_id } => {
                    if let Some(pb) = bars.get(&job_id) {
                        let cancel_lbl = if is_es_ar { "Cancelado" } else { "Cancelled" };
                        pb.abandon_with_message(format!("{}", style(cancel_lbl).yellow().bold()));
                    }
                    finished_jobs += 1;
                }
                JobEvent::Failed { job_id, error } => {
                    if let Some(pb) = bars.get(&job_id) {
                        pb.abandon_with_message(format!(
                            "{} {}",
                            style("Error:").red().bold(),
                            style(error).red()
                        ));
                    } else {
                        eprintln!("Error: {error}");
                    }
                    finished_jobs += 1;
                }
            },
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let lang = Language::from_code(&cli.lang);
    let is_es_ar = matches!(lang, Language::EsAr);
    let t = Translations::for_language(&lang);

    let manager = JobManager::new(ConcurrencyConfig {
        max_downloads: cli.max_downloads,
        max_conversions: cli.max_conversions,
        playlist_limit: cli.playlist_limit,
        language: lang,
    });

    match cli.command {
        Some(cmd) => {
            let jobs = match cmd {
                Commands::Mp3 {
                    inputs,
                    output,
                    bitrate,
                } => inputs
                    .into_iter()
                    .map(|input| {
                        let out = output
                            .clone()
                            .unwrap_or_else(|| convert_output_path(&input, "mp3", &None));
                        ConversionKind::Mp4ToMp3 {
                            input,
                            output: out,
                            bitrate_kbps: bitrate,
                        }
                    })
                    .collect(),
                Commands::Gif {
                    inputs,
                    output,
                    fps,
                    width,
                    start,
                    duration,
                } => inputs
                    .into_iter()
                    .map(|input| {
                        let out = output
                            .clone()
                            .unwrap_or_else(|| convert_output_path(&input, "gif", &None));
                        ConversionKind::Mp4ToGif {
                            input,
                            output: out,
                            fps: Some(fps),
                            width: Some(width),
                            height: None,
                            start_sec: start,
                            duration_sec: duration,
                        }
                    })
                    .collect(),
                Commands::Folder { path, reset } => {
                    if reset {
                        match nexora_core::settings::reset_download_dir() {
                            Ok(dir) => println!(
                                "{} {}",
                                style(if is_es_ar {
                                    "Carpeta restablecida:"
                                } else {
                                    "Folder reset to default:"
                                })
                                .green()
                                .bold(),
                                dir.display()
                            ),
                            Err(err) => eprintln!("{} {}", style("Error:").red().bold(), err),
                        }
                    } else if let Some(path) = path {
                        match nexora_core::settings::set_download_dir(path) {
                            Ok(dir) => println!(
                                "{} {}",
                                style(if is_es_ar {
                                    "Carpeta de descargas guardada:"
                                } else {
                                    "Download folder saved:"
                                })
                                .green()
                                .bold(),
                                dir.display()
                            ),
                            Err(err) => eprintln!("{} {}", style("Error:").red().bold(), err),
                        }
                    } else {
                        println!(
                            "{} {}",
                            style(if is_es_ar {
                                "Carpeta de descargas actual:"
                            } else {
                                "Current download folder:"
                            })
                            .magenta()
                            .bold(),
                            nexora_core::settings::download_dir().display()
                        );
                        println!(
                            "{}",
                            style(if is_es_ar {
                                "Cambiala con: nexora folder <ruta>   |   Restablecer: nexora folder --reset"
                            } else {
                                "Change it with: nexora folder <path>   |   Reset: nexora folder --reset"
                            })
                            .dim()
                        );
                    }
                    return;
                }
                Commands::Download {
                    urls,
                    output_dir,
                    mp3,
                } => {
                    let output_dir = output_dir.unwrap_or_else(nexora_core::settings::download_dir);
                    println!(
                        "{} {}",
                        style(if is_es_ar {
                            "Guardando en:"
                        } else {
                            "Saving to:"
                        })
                        .magenta(),
                        style(output_dir.display()).white()
                    );

                    let mut all = Vec::new();
                    for url in urls {
                        if let Ok(mut resolved) = resolve_download_jobs_for_url(
                            url,
                            output_dir.clone(),
                            mp3,
                            cli.playlist_limit,
                            is_es_ar,
                        )
                        .await
                        {
                            all.append(&mut resolved);
                        }
                    }
                    all
                }
            };
            run_batch(&manager, jobs, is_es_ar).await;
        }
        None => loop {
            match interactive_menu(cli.playlist_limit, &t, is_es_ar).await {
                MainMenuOutcome::Exit => break,
                MainMenuOutcome::CancelToMenu => continue,
                MainMenuOutcome::Jobs(jobs) if !jobs.is_empty() => {
                    run_batch(&manager, jobs, is_es_ar).await;
                    let again_prompt = if is_es_ar {
                        "¿Querés hacer otra tarea? (s/N):"
                    } else {
                        "Do another task? (y/N):"
                    };
                    let again =
                        prompt_line(&format!("{} ", style(again_prompt).magenta())).to_lowercase();
                    if !matches!(again.as_str(), "s" | "si" | "sí" | "y" | "yes") {
                        break;
                    }
                }
                MainMenuOutcome::Jobs(_) => continue,
            }
        },
    }
}
