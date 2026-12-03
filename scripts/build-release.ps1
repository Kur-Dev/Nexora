[CmdletBinding()]
param(
    [switch]$SkipClean,
    [switch]$SkipInstaller,
    [string]$Version = "1.0.0"
)

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root "dist_zips"

$stagingTools   = Join-Path $env:TEMP "nexora_tools_staging"
$stagingDesktop = Join-Path $env:TEMP "nexora_desktop_staging"
$stagingCli     = Join-Path $env:TEMP "nexora_cli_staging"
$dlDir          = Join-Path $env:TEMP "nexora_tools_downloads"

Set-Location $root

Write-Host "[1/6] Cerrando procesos que puedan bloquear target..." -ForegroundColor Cyan
Stop-Process -Name "Nexora-Desktop", "Nexora-CLI", "cargo", "rustc", "rust-analyzer" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400

if (-not $SkipClean) {
    Write-Host "[2/6] Limpiando target..." -ForegroundColor Cyan
    cargo clean
} else {
    Write-Host "[2/6] Omitiendo cargo clean (-SkipClean)." -ForegroundColor Yellow
}

Write-Host "[3/6] Compilando Nexora-CLI y Nexora-Desktop (v$Version) en --release..." -ForegroundColor Cyan
cargo build --release -p Nexora-CLI

$hasTauriCli = $false
if (-not $SkipInstaller) {
    try {
        $null = & cargo tauri --version 2>$null
        if ($LASTEXITCODE -eq 0) { $hasTauriCli = $true }
    } catch {
        $hasTauriCli = $false
    }
}

if ($hasTauriCli) {
    Write-Host "  -> Generando binario e instaladores (.msi / .exe NSIS) con cargo tauri build..." -ForegroundColor Cyan
    Push-Location (Join-Path $root "crates\nexora-desktop")
    try {
        cargo tauri build
    } finally {
        Pop-Location
    }
} else {
    if (-not $SkipInstaller) {
        Write-Warning "cargo-tauri no esta instalado; compilando solo el ejecutable. Para generar el .msi ejecuta: cargo install tauri-cli --version '^2'"
    }
    cargo build --release -p Nexora-Desktop
}

$cliExe     = Join-Path $root "target\release\Nexora-CLI.exe"
$desktopExe = Join-Path $root "target\release\Nexora-Desktop.exe"

if (-not (Test-Path $cliExe))     { throw "No se encontro $cliExe" }
if (-not (Test-Path $desktopExe)) { throw "No se encontro $desktopExe" }

Write-Host "[4/6] Preparando carpetas temporales y recolectando herramientas..." -ForegroundColor Cyan
foreach ($d in @($stagingTools, $stagingDesktop, $stagingCli, $dlDir)) {
    if ($d -and (Test-Path $d)) { Remove-Item $d -Recurse -Force }
    New-Item -ItemType Directory -Path $d -Force | Out-Null
}

$bins = @("yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe", "deno.exe")
$searchRoots = @(
    "$env:LOCALAPPDATA\Microsoft\WinGet\Packages",
    "$env:LOCALAPPDATA\Microsoft\WinGet\Links",
    "$env:LOCALAPPDATA\Programs\deno",
    "$env:LOCALAPPDATA\deno",
    "$env:USERPROFILE\.deno\bin",
    "$env:ProgramFiles",
    "${env:ProgramFiles(x86)}"
) | Where-Object { $_ -and (Test-Path $_) }

function Install-YtDlp([string]$DestDir) {
    $url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    Invoke-WebRequest -Uri $url -OutFile (Join-Path $DestDir "yt-dlp.exe") -UseBasicParsing
}

function Install-Deno([string]$DestDir) {
    $zipPath = Join-Path $dlDir "deno-x86_64-pc-windows-msvc.zip"
    $extractDir = Join-Path $dlDir "deno_ext"
    if (Test-Path $extractDir) { Remove-Item $extractDir -Recurse -Force }
    Invoke-WebRequest -Uri "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip" -OutFile $zipPath -UseBasicParsing
    Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force
    $bin = Get-ChildItem -Path $extractDir -Filter "deno.exe" -Recurse | Select-Object -First 1 -ExpandProperty FullName
    if (-not $bin) { throw "No se encontro deno.exe dentro del ZIP descargado." }
    Copy-Item -Path $bin -Destination (Join-Path $DestDir "deno.exe") -Force
}

$ffmpegExtractedDir = $null
function Ensure-FfmpegExtracted() {
    if ($script:ffmpegExtractedDir -and (Test-Path $script:ffmpegExtractedDir)) {
        return $script:ffmpegExtractedDir
    }
    $ffZip = Join-Path $dlDir "ffmpeg-release-essentials.zip"
    $ffExtract = Join-Path $dlDir "ffmpeg_ext"
    if (Test-Path $ffExtract) { Remove-Item $ffExtract -Recurse -Force }
    Invoke-WebRequest -Uri "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip" -OutFile $ffZip -UseBasicParsing
    Expand-Archive -Path $ffZip -DestinationPath $ffExtract -Force
    $script:ffmpegExtractedDir = $ffExtract
    return $ffExtract
}

foreach ($exe in $bins) {
    $found = $null
    if ($searchRoots.Count -gt 0) {
        $found = Get-ChildItem -Path $searchRoots -Filter $exe -Recurse -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
    }

    if ($found) {
        Copy-Item -Path $found -Destination (Join-Path $stagingTools $exe) -Force
        Write-Host "  + $exe (local) <- $found"
    } else {
        Write-Host "  ~ $exe no encontrado localmente; descargando..." -ForegroundColor Yellow
        try {
            switch ($exe) {
                "yt-dlp.exe" { Install-YtDlp -DestDir $stagingTools }
                "deno.exe"   { Install-Deno -DestDir $stagingTools }
                { $_ -in @("ffmpeg.exe", "ffprobe.exe") } {
                    $ffDir = Ensure-FfmpegExtracted
                    $bin = Get-ChildItem -Path $ffDir -Filter $exe -Recurse | Select-Object -First 1 -ExpandProperty FullName
                    if (-not $bin) { throw "No se encontro $exe dentro del ZIP de FFmpeg." }
                    Copy-Item -Path $bin -Destination (Join-Path $stagingTools $exe) -Force
                }
            }
            Write-Host "  + $exe (descargado)" -ForegroundColor Green
        } catch {
            Write-Warning "Fallo la descarga automatica de ${exe}: $($_.Exception.Message)"
        }
    }
}

Write-Host "[5/6] Generando ZIPs y copiando instaladores en dist_zips..." -ForegroundColor Cyan
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory -Path $dist -Force | Out-Null

Copy-Item -Path $desktopExe -Destination $stagingDesktop -Force
Compress-Archive -Path "$stagingDesktop\*" -DestinationPath (Join-Path $dist "Nexora-Desktop-Windows-x64.zip") -Force

Copy-Item -Path $cliExe -Destination $stagingCli -Force
Compress-Archive -Path "$stagingCli\*" -DestinationPath (Join-Path $dist "Nexora-CLI-Windows-x64.zip") -Force

$toolFiles = Get-ChildItem -Path $stagingTools -File -ErrorAction SilentlyContinue
if ($toolFiles.Count -gt 0) {
    Compress-Archive -Path "$stagingTools\*" -DestinationPath (Join-Path $dist "Nexora-Tools-Windows-x64.zip") -Force
} else {
    Write-Warning "No se encontraron ni descargaron herramientas para generar Nexora-Tools-Windows-x64.zip."
}

$msiDir  = Join-Path $root "target\release\bundle\msi"
$nsisDir = Join-Path $root "target\release\bundle\nsis"

if (Test-Path $msiDir) {
    Get-ChildItem -Path $msiDir -Filter "*.msi" -File | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination $dist -Force
    }
}
if (Test-Path $nsisDir) {
    Get-ChildItem -Path $nsisDir -Filter "*.exe" -File | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination $dist -Force
    }
}

Write-Host "[6/6] Limpiando temporales..." -ForegroundColor Cyan
foreach ($d in @($stagingTools, $stagingDesktop, $stagingCli, $dlDir)) {
    if ($d -and (Test-Path $d)) {
        Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "Listo (v$Version). Archivos generados en dist_zips:" -ForegroundColor Green
Get-ChildItem -Path $dist | Select-Object Name, Length, LastWriteTime