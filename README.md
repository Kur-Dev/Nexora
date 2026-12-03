# Nexora

**Download videos and audio from URLs, and convert local files to MP3 or GIF — from the terminal or a desktop app. Written in Rust.**

Nexora is a Rust workspace with three crates: a shared core, a command-line tool (**Nexora-CLI**) and a desktop app (**Nexora-Desktop**, built with [Tauri 2](https://tauri.app)). It uses [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) for downloads and [`ffmpeg`](https://ffmpeg.org) for conversions. [`Deno`](https://deno.com) is also supported as an external dependency for sites or download scenarios that require it.

> Stable release **`v1.0.0`**. Feedback and issues are welcome.

## Download

[![Download latest release](https://img.shields.io/badge/Download-latest%20release-blue?style=for-the-badge)](https://github.com/Kur-Dev/Nexora/releases/latest)

Pre-built Windows installers and portable archives are available on the [Releases page](https://github.com/Kur-Dev/Nexora/releases/latest):

| File | What it is |
|---|---|
| `Nexora Desktop_1.0.0_x64-setup.exe` | Windows NSIS installer for **Nexora-Desktop** |
| `Nexora Desktop_1.0.0_x64_en-US.msi` | Windows MSI installer for **Nexora-Desktop** |
| `Nexora-Desktop-Windows-x64.zip` | Portable desktop app |
| `Nexora-CLI-Windows-x64.zip` | Command-line tool |
| `Nexora-Tools-Windows-x64.zip` | Portable tools bundle: `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` |

Run the `-setup.exe` or `.msi` installer, or unzip the portable CLI / Desktop archive and run the executable. The tools bundle is optional: extract its contents into a `tools/` folder beside the Nexora executable, or place the tool executables beside it. Nexora resolves `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` from `PATH`, its `tools/` folder, the executable directory, and supported Windows package/tool locations. On Windows, the desktop app can also install missing tools through `winget`. Detected tool directories are made available to the running process so child processes can find the tools without manually changing the system-wide `PATH`.

On other systems, [build from source](#build).

**Before you run it, keep in mind:**
- **Windows SmartScreen may warn you.** You might see *“Windows protected your PC”* because the binaries are not code-signed. This is normal for small open-source projects. Click **More info → Run anyway** to continue.
- **The desktop app needs WebView2.** It comes preinstalled on Windows 11, but some Windows 10 systems need to install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) manually.

## Features

- **Download from URL** — YouTube, X, Instagram and any other site supported by `yt-dlp`.
- **Download as video or MP3** — videos are merged to MP4; or extract audio straight to MP3.
- **Interactive playlists and mixes** *(CLI & Desktop)* — inspect entries, toggle individual tracks with checkboxes or range syntax (`1, 3, 5-7`, `1-4, 8`), and download all or selected items.
- **Quality selection** *(Desktop)* — list available qualities (480p and above) and pick one, or leave it on Auto.
- **Convert local files to MP3** — configurable bitrate (default 192 kbps).
- **Convert local files to GIF** — optional width, height, aspect-ratio lock, FPS (default 12, up to **240 FPS**), start/duration trimming, automatic source resolution/duration detection, and live size estimation with automatic `MB` / `GB` / `TB` and `h m s` formatting; leave width/height/FPS empty to keep original values when supported.
- **Missing tools banner & winget installer** *(Desktop)* — detects missing external tools, offers one-click installation via `winget`, and reports installation progress in the Event log.
- **Job queue with live progress** — configurable limits for simultaneous downloads and conversions, plus job cancellation.
- **Configurable save folder & browser cookies** — shared settings between CLI and Desktop.
- **Modular multilingual UI** — 9 languages with separate locale dictionaries and event localization; see [Languages](#languages).

## Requirements

| Requirement | Notes |
|---|---|
| [Rust](https://rustup.rs) 1.85 or newer | Only needed to build from source. The workspace uses Rust edition 2024. |
| [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) | Resolved from `PATH`, `tools/`, the executable folder, supported package/tool locations, or installed through `winget` in Desktop. |
| [`ffmpeg`](https://ffmpeg.org) (includes `ffprobe`) | Resolved from `PATH`, `tools/`, the executable folder, supported package/tool locations, or installed through `winget` in Desktop. |
| [`Deno`](https://deno.com) | Used by `yt-dlp` when required. Nexora can resolve it from supported locations or install it through `winget` in Desktop. |
| Tauri prerequisites | Desktop app only. See the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (e.g. WebView2, WiX/NSIS for `.msi`/`.exe` installers, and MSVC build tools on Windows). |

### Installing external tools

**Windows (winget):**
```powershell
winget install --id yt-dlp.yt-dlp --exact
winget install --id Gyan.FFmpeg --exact
winget install --id DenoLand.Deno --exact
macOS (Homebrew):

brew install yt-dlp ffmpeg deno
Linux: Install yt-dlp, ffmpeg and deno with your distribution's package manager or their official installation instructions. Open a new terminal after installation so the updated environment is picked up.

Build
git clone https://github.com/Kur-Dev/Nexora.git
cd Nexora

# Full workspace check / build
cargo build --workspace

# CLI (release)
cargo build --release -p Nexora-CLI

# Desktop app (release binary)
cargo build --release -p Nexora-Desktop

# Desktop installers (.msi and NSIS .exe on Windows)
cd crates/nexora-desktop
cargo tauri build
The binaries end up in target/release/ (Nexora-CLI and Nexora-Desktop, with the .exe extension on Windows), and installers end up in target/release/bundle/.

You can also run them directly without building a release:

cargo run -p Nexora-CLI
cargo run -p Nexora-Desktop
The desktop UI (frontend/dist/) is embedded in the executable at compile time. If you change index.html or any file in frontend/dist/i18n/, rebuild the app.

Create the Windows release archives & installers
The repository includes scripts/build-release.ps1 to clean, build and package the Windows x64 ZIP archives and installers into dist_zips/:

.\scripts\build-release.ps1
Use -SkipClean to skip cargo clean or -SkipInstaller to skip .msi/.exe installer generation:

.\scripts\build-release.ps1 -SkipClean
The dist_zips/ directory and generated files are ignored by Git and should be uploaded as release assets, not committed to the repository.

Usage
CLI
Run it with no arguments to get an interactive menu:

[1] Convert one or more local files (MP3 or GIF)
[2] Download from URL (YouTube, X, Instagram, etc.)
[ENTER] Exit
Or use subcommands (with cargo, use cargo run -p Nexora-CLI -- <args>):

Command	What it does
Nexora-CLI download <url>...	Download one or more URLs.
Nexora-CLI mp3 <file>...	Convert files to MP3.
Nexora-CLI gif <file>...	Convert files to GIF.
Nexora-CLI folder [path]	Show or change the default download folder.
# Download a video, or only its audio as MP3
Nexora-CLI download "https://www.youtube.com/watch?v=..."
Nexora-CLI download "https://www.youtube.com/watch?v=..." --mp3

# Download into a specific folder, just this once
Nexora-CLI download "<url>" -o "D:\Other"

# Convert to MP3 at 256 kbps
Nexora-CLI mp3 video.mp4 --bitrate 256

# 5-second GIF starting at second 10
Nexora-CLI gif video.mp4 --start 10 --duration 5 --fps 15 --width 480

# Show / change / reset the default download folder
Nexora-CLI folder
Nexora-CLI folder "D:\Videos"
Nexora-CLI folder --reset
Options

Command	Options
download	-o, --output-dir <dir> base folder · --mp3 convert to MP3 on download
mp3	-b, --bitrate <kbps> (default 192) · -o, --output <file> output file (use with a single input)
gif	--fps <n> (default 12) · --width <px> (default 480) · --start <sec> · --duration <sec> · -o, --output <file> output file (use with a single input)
folder	--reset go back to the default folder
Global options (work with any command): --lang <code>, --max-downloads <n> (default 2), --max-conversions <n> (default 2), --playlist-limit <n> (default 30).

In the interactive menu you can also type f at the folder prompts to open your system's folder picker.

Desktop app
Open Nexora-Desktop and use the two cards:

Convert File (MP3 / GIF) — drag & drop or pick a file with Browse, choose the format (GIF detects original width, height and total duration automatically, supports optional width, height, Keep aspect ratio, FPS up to 240, start/duration trimming, and live MB/GB/TB size estimation) and press Enqueue Conversion.
Download from URL — paste a URL, optionally press Qualities ≥ 480p to choose a quality and inspect playlist tracks interactively with checkboxes or range syntax (1-4, 8), tick Convert to MP3 on download if you only want audio, and press Enqueue Download.
Both cards share the configured save folder. Progress for every job is shown in Task progress (with per-job Cancel and Clear controls), and the Event log shows events—including winget installation progress—in the selected language.

Where files are saved
By default, everything goes to a Nexora folder inside your system's Downloads folder:

<Downloads>/Nexora/
├── mp4/   downloaded videos
├── mp3/   downloaded or converted audio
└── gif/   converted GIFs
The setting is stored in:

OS	Path
Windows	%APPDATA%\Nexora\settings.json
macOS	~/Library/Application Support/Nexora/settings.json
Linux	~/.config/Nexora/settings.json
Languages
Desktop: English (en, default), Spanish (Argentina) (es-AR), German (de), Japanese (ja), French (fr), Chinese (Simplified) (zh-CN), Chinese (Traditional) (zh-TW), Portuguese (Brazil) (pt-BR) and Russian (ru).
CLI: --lang en (default), --lang es-AR, or another supported code such as --lang ru.
Project structure
Nexora/
├── Cargo.toml                  workspace definition
├── icon.ico                    application icon
├── frontend/
│   └── dist/
│       ├── index.html          desktop UI (Tailwind + vanilla JS)
│       └── i18n/               modular language files (en, es-AR, de, ja, fr, zh-CN, zh-TW, pt-BR, ru) & events.js
└── crates/
    ├── nexora-core/            job queue, yt-dlp/ffmpeg integration, translations, settings, tools
    ├── nexora-cli/             command-line interface and interactive menu
    └── nexora-desktop/         Tauri 2 desktop app & MSI/NSIS bundler config
Troubleshooting
"Windows protected your PC" (SmartScreen) — the executables are not signed. Click More info → Run anyway.
The desktop app doesn't open or shows a blank window — install the WebView2 Runtime.
Downloads or conversions fail immediately — check that yt-dlp, ffmpeg, ffprobe and deno respond from a terminal (yt-dlp --version, ffmpeg -version, ffprobe -version, deno --version).
A site stopped working — update yt-dlp (winget upgrade yt-dlp.yt-dlp or yt-dlp -U).
Paths with spaces — wrap them in quotes: Nexora-CLI folder "D:\My Videos".
Responsible use
Nexora is a tool for downloading and converting media you have the right to use. You are responsible for respecting copyright and the terms of service of the sites you download from.

Contributing
Issues and pull requests are welcome. Before opening a PR, please make sure the workspace builds with cargo build and is formatted with cargo fmt.

License
Released under the MIT License.