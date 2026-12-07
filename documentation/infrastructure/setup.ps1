# setup.ps1: prepara el entorno de compilación de CeltDV en Windows x86_64.
#
# Solo instala lo necesario para COMPILAR (Rust). El programa compilado es
# portable: yt-dlp, ffmpeg y deno los descarga él mismo junto al ejecutable,
# así que este guion no los instala ni toca el PATH.
# Requisitos: Windows 10 u 11 de 64 bits, PowerShell 5.1 o posterior y las
# Build Tools de Visual Studio (C++), que pide rustup.

$ErrorActionPreference = "Stop"

Write-Host "=== CeltDV: entorno de compilación (Windows) ===" -ForegroundColor Cyan

Write-Host "[1/2] Rust" -ForegroundColor Yellow
if ($null -eq (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $instalador = Join-Path $env:TEMP "rustup-init.exe"
    Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $instalador
    & $instalador -y
    Remove-Item $instalador
    $env:PATH = [System.Environment]::GetEnvironmentVariable("PATH", "User") + ";" +
                [System.Environment]::GetEnvironmentVariable("PATH", "Machine")
}
rustc --version

Write-Host "[2/2] Compilación" -ForegroundColor Yellow
$proyecto = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $proyecto
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Error "La compilación falló. Revisa los errores de Cargo."
    exit 1
}

Write-Host ""
Write-Host "Listo. Copia target\release\celtdv.exe a la carpeta que quieras y ábrelo." -ForegroundColor Green
