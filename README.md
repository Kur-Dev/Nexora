# Nexora

**Download videos and audio from URLs, and convert local files to MP3 or GIF — from the terminal or a desktop app. Written in Rust.**

Nexora is a Rust workspace with three crates: a shared core, a command-line tool (**Nexora-CLI**) and a desktop app (**Nexora-Desktop**, built with [Tauri 2](https://tauri.app)). Under the hood it uses [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) for downloads and [`ffmpeg`](https://ffmpeg.org) for conversions.

> Early-stage project (v0.1.0). Feedback and issues are welcome.

## Download

[![Download latest release](https://img.shields.io/badge/Download-latest%20release-blue?style=for-the-badge)](https://github.com/Kur-Dev/Nexora/releases/latest)

Pre-built Windows binaries are available on the [Releases page](https://github.com/Kur-Dev/Nexora/releases/latest):

| File | What it is |
|---|---|
| `Nexora-CLI-Windows-x64.zip` | Command-line tool |
| `Nexora-Desktop-Windows-x64.zip` | Desktop app |

Unzip and run. You still need [`yt-dlp` and `ffmpeg`](#requirements) installed and in your `PATH`. On other systems, [build from source](#build).

**Before you run it, keep in mind:**

- **Windows SmartScreen may warn you.** You might see *"Windows protected your PC"* because the `.exe` files are not code-signed. This is normal for small open-source projects. Click **More info → Run anyway** to open the app.
- **The desktop app needs WebView2.** It comes preinstalled on Windows 11, but some Windows 10 systems need to install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) manually.

## Features

- **Download from URL** — YouTube, X, Instagram and any other site supported by `yt-dlp`.
- **Download as video or MP3** — videos are merged to MP4; or extract audio straight to MP3.
- **Playlists and mixes** *(CLI)* — Nexora lists the entries and lets you download everything or pick items (`1, 3, 5-7`).
- **Quality selection** *(Desktop)* — list the available qualities (480p and above) and pick one, or leave it on Auto.
- **Convert local files to MP3** — configurable bitrate (default 192 kbps).
- **Convert local files to GIF** — configurable FPS and width, with optional trimming (start second and duration).
- **Job queue with live progress** — configurable limits for simultaneous downloads and conversions.
- **Configurable save folder** — shared between the CLI and the desktop app.
- **Multilingual** — see [Languages](#languages).

## Requirements

| Requirement | Notes |
|---|---|
| [Rust](https://rustup.rs) 1.85 or newer | Only needed to build from source. The workspace uses Rust edition 2024. |
| [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) | Must be available in your `PATH`. |
| [`ffmpeg`](https://ffmpeg.org) (includes `ffprobe`) | Must be available in your `PATH`. |
| Tauri prerequisites | Desktop app only. See the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (e.g. WebView2 and the MSVC build tools on Windows). |

Installing the external tools:

```powershell
# Windows (winget)
winget install yt-dlp.yt-dlp
winget install Gyan.FFmpeg
```

```bash
# macOS (Homebrew)
brew install yt-dlp ffmpeg
```

On Linux, install `yt-dlp` and `ffmpeg` with your package manager. After installing, open a **new** terminal so the updated `PATH` is picked up.

## Build

```bash
git clone https://github.com/Kur-Dev/Nexora.git
cd Nexora

# CLI
cargo build --release -p Nexora-CLI

# Desktop app
cargo build --release -p Nexora-Desktop
```

The binaries end up in `target/release/` (`Nexora-CLI` and `Nexora-Desktop`, with the `.exe` extension on Windows).

You can also run them directly without building a release:

```bash
cargo run -p Nexora-CLI
cargo run -p Nexora-Desktop
```

> The desktop UI (`frontend/dist/index.html`) is embedded in the executable at compile time. If you change it, rebuild the app.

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

- **Convert File (MP3 / GIF)** — pick a file with *Browse*, choose the format (GIF supports start/duration trimming) and press *Enqueue Conversion*.
- **Download from URL** — paste a URL, optionally press *Qualities ≥ 480p* to choose a quality, tick *Convert to MP3 on download* if you only want audio, and press *Enqueue Download*.

Both cards have a **save folder** selector. Progress for every job is shown in *Task progress*, and the *Event log* shows the raw events. The language can be changed from the selector in the top-right corner.

Current defaults in the desktop UI: MP3 at 192 kbps, GIF at 60 fps and 480 px wide.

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

- **Desktop**: English, Spanish (Argentina), Spanish, Portuguese (Brazil), Russian, Chinese (Simplified), French and German.
- **CLI**: `--lang en` (default), `--lang es-AR`, or another code such as `--lang ru`.

## Project structure

```text
Nexora/
├── Cargo.toml                 workspace definition
├── icon.ico                   application icon
├── frontend/dist/index.html   desktop UI (plain HTML/CSS/JS, no build step)
└── crates/
    ├── nexora-core/           job queue, yt-dlp/ffmpeg integration, translations, settings
    ├── nexora-cli/            command-line interface and interactive menu
    └── nexora-desktop/        Tauri 2 desktop app
```

### How it works

`nexora-core` owns all the logic. A `JobManager` receives jobs (a download or a conversion), runs them with limits on how many can run at once, and broadcasts events as they progress (`Queued`, `Metadata`, `Downloading`, `Converting`, `Completed`, `Failed`).

- The **CLI** subscribes to those events and draws progress bars in the terminal.
- The **desktop app** forwards the same events to the web UI, which renders the job cards.

`nexora-core/src/settings.rs` holds the persistent settings so both front-ends behave the same. On Windows, `yt-dlp`, `ffmpeg` and `ffprobe` are launched without opening a console window.

## Troubleshooting

- **"Windows protected your PC" (SmartScreen)** — the executables are not signed. Click *More info → Run anyway*.
- **The desktop app doesn't open or shows a blank window** — install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (already included in Windows 11, but missing on some Windows 10 setups).
- **Downloads or conversions fail immediately** — check that `yt-dlp`, `ffmpeg` and `ffprobe` run from a terminal (`yt-dlp --version`, `ffmpeg -version`). If they don't, they are not in your `PATH`.
- **A site stopped working** — update `yt-dlp` (e.g. `winget upgrade yt-dlp.yt-dlp` or `yt-dlp -U`); sites change often.
- **The desktop UI looks outdated after pulling changes** — rebuild the app; the UI is embedded at compile time.
- **Paths with spaces** — wrap them in quotes: `Nexora-CLI folder "D:\My Videos"`.

## Responsible use

Nexora is a tool for downloading and converting media you have the right to use. You are responsible for respecting copyright and the terms of service of the sites you download from.

## Contributing

Issues and pull requests are welcome. Before opening a PR, please make sure the workspace builds with `cargo build` and is formatted with `cargo fmt`.

## License

Released under the [MIT License](LICENSE).
