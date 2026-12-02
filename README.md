# Nexora

**Download videos and audio from URLs, and convert local files to MP3 or GIF — from the terminal or a desktop app. Written in Rust.**

Nexora is a Rust workspace with three crates: a shared core, a command-line tool (**Nexora-CLI**) and a desktop app (**Nexora-Desktop**, built with [Tauri 2](https://tauri.app)). It uses [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) for downloads and [`ffmpeg`](https://ffmpeg.org) for conversions. [`Deno`](https://deno.com) is also supported as an external dependency for sites or download scenarios that require it.

> Active development (`v0.2.0`). Feedback and issues are welcome.

## Download

[![Download latest release](https://img.shields.io/badge/Download-latest%20release-blue?style=for-the-badge)](https://github.com/Kur-Dev/Nexora/releases/latest)

Pre-built Windows binaries are available on the [Releases page](https://github.com/Kur-Dev/Nexora/releases/latest):

| File | What it is |
|---|---|
| `Nexora-CLI-Windows-x64.zip` | Command-line tool |
| `Nexora-Desktop-Windows-x64.zip` | Desktop app |
| `Nexora-Tools-Windows-x64.zip` | Portable tools bundle: `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` |

Unzip the CLI or Desktop archive and run the executable. The tools bundle is optional: extract its contents into a `tools/` folder beside the Nexora executable, or place the tool executables beside it. Nexora resolves `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` from `PATH`, its `tools/` folder, the executable directory, and supported Windows package/tool locations. On Windows, the desktop app can also install missing tools through `winget`. Detected tool directories are made available to the running process so child processes can find the tools without manually changing the system-wide `PATH`.

On other systems, [build from source](#build).

**Before you run it, keep in mind:**

- **Windows SmartScreen may warn you.** You might see *“Windows protected your PC”* because the `.exe` files are not code-signed. This is normal for small open-source projects. Click **More info → Run anyway** to open the app.
- **The desktop app needs WebView2.** It comes preinstalled on Windows 11, but some Windows 10 systems need to install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) manually.

## Features

- **Download from URL** — YouTube, X, Instagram and any other site supported by `yt-dlp`.
- **Download as video or MP3** — videos are merged to MP4; or extract audio straight to MP3.
- **Playlists and mixes** *(CLI & Desktop)* — inspect entries and download all or selected items (`1, 3, 5-7`).
- **Quality selection** *(Desktop)* — list available qualities (480p and above) and pick one, or leave it on Auto.
- **Convert local files to MP3** — configurable bitrate (default 192 kbps).
- **Convert local files to GIF** — optional width, height, aspect-ratio lock, FPS (default 12, capped at 30), and start/duration trimming; leave width/height/FPS empty to keep original values when supported.
- **Missing tools banner & winget installer** *(Desktop)* — detects missing external tools, offers one-click installation via `winget`, and reports installation progress in the Event log.
- **Job queue with live progress** — configurable limits for simultaneous downloads and conversions, plus job cancellation.
- **Configurable save folder & browser cookies** — shared settings between CLI and Desktop.
- **Multilingual** — see [Languages](#languages).

## Requirements

| Requirement | Notes |
|---|---|
| [Rust](https://rustup.rs) 1.85 or newer | Only needed to build from source. The workspace uses Rust edition 2024. |
| [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) | Resolved from `PATH`, `tools/`, the executable folder, supported package/tool locations, or installed through `winget` in Desktop. |
| [`ffmpeg`](https://ffmpeg.org) (includes `ffprobe`) | Resolved from `PATH`, `tools/`, the executable folder, supported package/tool locations, or installed through `winget` in Desktop. |
| [`Deno`](https://deno.com) | Used by `yt-dlp` when required. Nexora can resolve it from supported locations or install it through `winget` in Desktop. |
| Tauri prerequisites | Desktop app only. See the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (e.g. WebView2 and MSVC build tools on Windows). |

### Installing external tools

**Windows (winget):**

```powershell
winget install --id yt-dlp.yt-dlp --exact
winget install --id Gyan.FFmpeg --exact
winget install --id DenoLand.Deno --exact
```

**macOS (Homebrew):**

```bash
brew install yt-dlp ffmpeg deno
```

**Linux:**

Install `yt-dlp`, `ffmpeg` and `deno` with your distribution's package manager or their official installation instructions. Open a **new** terminal after installation so the updated environment is picked up.

## Build

```bash
git clone https://github.com/Kur-Dev/Nexora.git
cd Nexora

# Full workspace check / build
cargo build --workspace

# CLI (release)
cargo build --release -p Nexora-CLI

# Desktop app (release)
cargo build --release -p Nexora-Desktop
```

The binaries end up in `target/release/` (`Nexora-CLI` and `Nexora-Desktop`, with the `.exe` extension on Windows).

You can also run them directly without building a release:

```bash
cargo run -p Nexora-CLI
cargo run -p Nexora-Desktop
```

> The desktop UI (`frontend/dist/index.html`) is embedded in the executable at compile time. If you change it, rebuild the app.

### Create the Windows release archives

The repository includes `scripts/build-release.ps1` to build and package the Windows x64 release archives. Run it from PowerShell on a Windows machine with the Rust toolchain installed:

```powershell
.\scripts\build-release.ps1
```

The script closes Nexora/build processes that could lock `target/`, runs `cargo clean` by default, builds the CLI and Desktop in release mode, collects or downloads the external tools, and writes the ZIP archives to `dist_zips/`. Use `-SkipClean` to skip `cargo clean` when appropriate:

```powershell
.\scripts\build-release.ps1 -SkipClean
```

The script may download current upstream versions of `yt-dlp`, Deno and FFmpeg when they are not found locally. Review the generated archives before attaching them to a GitHub Release. The `dist_zips/` directory and ZIP files are ignored by Git and should be uploaded as release assets, not committed to the repository.

## Usage

### CLI

Run it with no arguments to get an **interactive menu**:

```text
[1] Convert one or more local files (MP3 or GIF)
[2] Download from URL (YouTube, X, Instagram, etc.)
[ENTER] Exit
```

Or use subcommands (the examples use `Nexora-CLI`; with cargo, use `cargo run -p Nexora-CLI -- <args>`):

| Command | What it does |
|---|---|
| `Nexora-CLI download <url>...` | Download one or more URLs. |
| `Nexora-CLI mp3 <file>...` | Convert files to MP3. |
| `Nexora-CLI gif <file>...` | Convert files to GIF. |
| `Nexora-CLI folder [path]` | Show or change the default download folder. |

```bash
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
```

**Options**

| Command | Options |
|---|---|
| `download` | `-o, --output-dir <dir>` base folder · `--mp3` convert to MP3 on download |
| `mp3` | `-b, --bitrate <kbps>` (default `192`) · `-o, --output <file>` output file (use with a single input) |
| `gif` | `--fps <n>` (default `12`) · `--width <px>` (default `480`) · `--start <sec>` · `--duration <sec>` · `-o, --output <file>` output file (use with a single input) |
| `folder` | `--reset` go back to the default folder |

**Global options** (work with any command): `--lang <code>`, `--max-downloads <n>` (default `2`), `--max-conversions <n>` (default `2`), `--playlist-limit <n>` (default `30`).

In the interactive menu you can also type `f` at the folder prompts to open your system's folder picker.

### Desktop app

Open **Nexora-Desktop** and use the two cards:

- **Convert File (MP3 / GIF)** — drag & drop or pick a file with *Browse*, choose the format (**GIF** supports optional width, height, *Keep aspect ratio*, FPS with default `12` and max `30`, start/duration trimming, validation and size estimation) and press *Enqueue Conversion*.
- **Download from URL** — paste a URL, optionally press *Qualities ≥ 480p* to choose a quality, tick *Convert to MP3 on download* if you only want audio, and press *Enqueue Download*.

Both cards have a **save folder** selector. Progress for every job is shown in *Task progress* (with per-job *Cancel* and *Clear* controls), and the **Event log** shows events—including `winget` installation progress—in the selected language. The language can be changed from the selector in the top-right corner.

## Where files are saved

By default, everything goes to a `Nexora` folder inside your system's **Downloads** folder, organized by type:

```text
<Downloads>/Nexora/
├── mp4/   downloaded videos
├── mp3/   downloaded or converted audio
└── gif/   converted GIFs
```

Downloaded files are named `<title> [<id>].<ext>`; converted files keep the original file name.

- **Change the default** with `Nexora-CLI folder <path>`, the *Save folder* button in the desktop app, or by answering *yes* to "Save as default folder?" in the CLI menu. The CLI and the desktop app share the same setting.
- **Use a different folder once**: `-o <dir>` on `download`, or type/pick a folder at the prompt.
- If you choose a folder yourself for a **conversion**, files are saved directly in it (no `mp3/` or `gif/` subfolder).

The setting is stored in a small JSON file:

| OS | Path |
|---|---|
| Windows | `%APPDATA%\Nexora\settings.json` |
| macOS | `~/Library/Application Support/Nexora/settings.json` |
| Linux | `~/.config/Nexora/settings.json` |

```json
{
  "download_dir": "D:\\Videos"
}
```

Delete the file (or run `Nexora-CLI folder --reset`) to return to the default.

## Languages

- **Desktop**: English (`en`), Spanish (Argentina) (`es-AR`), Spanish (`es`), Portuguese (Brazil) (`pt-BR`), Russian (`ru`), Chinese (Simplified) (`zh-CN`), French (`fr`), German (`de`), Japanese (`ja`) and Korean (`ko`).
- **CLI**: `--lang en` (default), `--lang es-AR`, or another code such as `--lang ru`.

## Project structure

```text
Nexora/
├── Cargo.toml                 workspace definition
├── icon.ico                   application icon
├── frontend/dist/index.html   desktop UI (plain HTML/CSS/JS, no build step)
└── crates/
    ├── nexora-core/           job queue, yt-dlp/ffmpeg integration, translations, settings, tools
    ├── nexora-cli/            command-line interface and interactive menu
    └── nexora-desktop/        Tauri 2 desktop app
```

### How it works

`nexora-core` owns all the logic. A `JobManager` receives jobs (a download or a conversion), runs them with limits on how many can run at once, and broadcasts events as they progress (`Queued`, `Metadata`, `Downloading`, `Converting`, `Completed`, `Cancelled`, `Failed`).

- The **CLI** subscribes to those events and draws progress bars in the terminal.
- The **desktop app** forwards the same events to the web UI, which renders the job cards.

`nexora-core/src/settings.rs` holds the persistent settings and `nexora-core/src/tools.rs` resolves and installs external tools so both front-ends behave consistently. On Windows, external tools are launched without opening a console window. Nexora also prepares the running process environment using detected tool directories so subprocesses can find the tools without requiring a manual system-wide `PATH` edit.

## Troubleshooting

- **"Windows protected your PC" (SmartScreen)** — the executables are not signed. Click *More info → Run anyway*.
- **The desktop app doesn't open or shows a blank window** — install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (already included in Windows 11, but missing on some Windows 10 setups).
- **Downloads or conversions fail immediately** — check that `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` respond from a terminal (`yt-dlp --version`, `ffmpeg -version`, `ffprobe -version`, `deno --version`). If they do not, check their installation paths or open a new terminal after installation.
- **A site stopped working** — update `yt-dlp` (e.g. `winget upgrade yt-dlp.yt-dlp` or `yt-dlp -U`); sites change often.
- **The desktop UI looks outdated after pulling changes** — rebuild the app; the UI is embedded at compile time.
- **Paths with spaces** — wrap them in quotes: `Nexora-CLI folder "D:\My Videos"`.

## Responsible use

Nexora is a tool for downloading and converting media you have the right to use. You are responsible for respecting copyright and the terms of service of the sites you download from.

## Contributing

Issues and pull requests are welcome. Before opening a PR, please make sure the workspace builds with `cargo build` and is formatted with `cargo fmt`.

## License

Released under the [MIT License](LICENSE).
