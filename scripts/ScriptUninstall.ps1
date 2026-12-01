chcp 65001 | Out-Null
$ErrorActionPreference = "Continue"

Write-Host "1. Desinstalando paquetes de WinGet..."
winget uninstall --id yt-dlp.yt-dlp --exact
winget uninstall --id Gyan.FFmpeg --exact
winget uninstall --id DenoLand.Deno --exact

Write-Host "`n2. Paquetes que aun aparecen en WinGet:"
winget list --id yt-dlp.yt-dlp --exact
winget list --id Gyan.FFmpeg --exact
winget list --id DenoLand.Deno --exact

$packageRoot = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages"
$pathsToCheck = @(
    (Join-Path $packageRoot "yt-dlp.yt-dlp"),
    (Join-Path $packageRoot "Gyan.FFmpeg"),
    (Join-Path $packageRoot "DenoLand.Deno"),
    (Join-Path $env:LOCALAPPDATA "Programs\deno"),
    (Join-Path $env:LOCALAPPDATA "deno"),
    (Join-Path $env:USERPROFILE ".deno")
)

Write-Host "`n3. Rutas residuales encontradas:"
$existingPaths = @($pathsToCheck | Where-Object { Test-Path -LiteralPath $_ })

if ($existingPaths.Count -gt 0) {
    $existingPaths | ForEach-Object { Write-Host "  $_" }
    $confirm = Read-Host "`nEscribe BORRAR para eliminar estas carpetas"

    if ($confirm -ceq "BORRAR") {
        foreach ($path in $existingPaths) {
            Remove-Item -LiteralPath $path -Recurse -Force
            Write-Host "Eliminado: $path"
        }
    }
    else {
        Write-Host "No se borraron las carpetas residuales."
    }
}
else {
    Write-Host "No se encontraron esas carpetas."
}

Write-Host "`n4. Comprobando ejecutables visibles en PATH:"
foreach ($command in @("yt-dlp", "ffmpeg", "ffprobe", "deno")) {
    $found = Get-Command $command -ErrorAction SilentlyContinue

    if ($found) {
        Write-Host "$command encontrado: $($found.Source)"
    }
    else {
        Write-Host "$command no encontrado en PATH."
    }
}

Write-Host "`nListo. Cierra y vuelve a abrir PowerShell antes de repetir la prueba."
Read-Host "`nPresiona Enter para cerrar"
