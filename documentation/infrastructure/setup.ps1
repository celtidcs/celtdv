# setup.ps1: prepara el entorno de compilación de CeltDV en Windows x86_64.
#
# Este guion se ejecuta desde el código fuente, no desde el paquete portable,
# que no trae código que compilar.
#
# Solo instala lo necesario para COMPILAR (Rust). El programa compilado es
# portable: yt-dlp, ffmpeg y deno los descarga él mismo junto al ejecutable,
# así que este guion no los instala ni toca el PATH.
# Requisitos: Windows 10 u 11 de 64 bits, PowerShell 5.1 o posterior, y las
# Build Tools de Visual Studio con C++ y el SDK de Windows (que aporta
# rc.exe para incrustar el icono). rustup ofrece instalarlas si faltan.

$ErrorActionPreference = "Stop"
$proyecto = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)

Write-Host "CeltDV: entorno de compilación (Windows)"

if (-not [System.Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITECTURE -ne "AMD64") {
    Write-Host "Este sistema no es compatible: CeltDV se compila en Windows de 64 bits (x86_64) o en Linux de 64 bits." -ForegroundColor Red
    exit 1
}

Write-Host "[1/4] Rust" -ForegroundColor Yellow
if ($null -eq (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $instalador = Join-Path $env:TEMP "rustup-init.exe"
    Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $instalador
    & $instalador -y
    Remove-Item $instalador
    $env:PATH = [System.Environment]::GetEnvironmentVariable("PATH", "User") + ";" +
                [System.Environment]::GetEnvironmentVariable("PATH", "Machine")
}
# La versión mínima es la del manifiesto (rust-version en Cargo.toml).
$linea = Select-String -Path (Join-Path $proyecto "Cargo.toml") -Pattern '^rust-version\s*=\s*"(.*)"' | Select-Object -First 1
$minima = [version]$linea.Matches[0].Groups[1].Value
$actual = [version]((rustc --version).Split(" ")[1])
if ($actual -lt $minima) {
    Write-Host "Rust $actual es anterior a la $minima que necesita CeltDV: se actualiza con rustup." -ForegroundColor Yellow
    rustup update stable
}
rustc --version

Write-Host "[2/4] SDK de Windows" -ForegroundColor Yellow
$kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
if (-not (Get-ChildItem -Path $kits -Recurse -Filter rc.exe -ErrorAction SilentlyContinue | Select-Object -First 1)) {
    Write-Host "No se encuentra rc.exe del SDK de Windows: instálalo con el instalador de las Build Tools de Visual Studio." -ForegroundColor Red
    exit 1
}

Write-Host "[3/4] Compilación" -ForegroundColor Yellow
Set-Location $proyecto
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "La compilación falló. Revisa los errores de Cargo." -ForegroundColor Red
    exit 1
}

Write-Host "[4/4] Comprobación final" -ForegroundColor Yellow
cargo test -p celtdv -p xtask
if ($LASTEXITCODE -ne 0) {
    Write-Host "Alguna prueba falló. Revisa la salida de Cargo." -ForegroundColor Red
    exit 1
}

Write-Host ""
Write-Host "Listo. Copia target\release\celtdv.exe a la carpeta que quieras y ábrelo." -ForegroundColor Green
