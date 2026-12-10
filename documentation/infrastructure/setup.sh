#!/usr/bin/env bash
# setup.sh: prepara el entorno de compilación de CeltDV en Linux x86_64.
#
# Este guion se ejecuta desde el código fuente, no desde el paquete portable,
# que no trae código que compilar.
#
# Solo instala lo necesario para COMPILAR (Rust y las bibliotecas de
# desarrollo de X11/Wayland que usa egui). El programa compilado es portable:
# yt-dlp, ffmpeg y deno los descarga él mismo junto al ejecutable, así que
# este guion no los instala ni toca el PATH.

set -euo pipefail

PROYECTO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

echo "CeltDV: entorno de compilación (Linux)"

if [ "$(uname -s)" != "Linux" ] || [ "$(uname -m)" != "x86_64" ]; then
    echo "Este sistema no es compatible: $(uname -s) $(uname -m). CeltDV se compila en Linux de 64 bits (x86_64) o en Windows de 64 bits."
    exit 1
fi

echo "[1/4] Rust"
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi
# La versión mínima es la del manifiesto (rust-version en Cargo.toml).
MINIMA="$(sed -n 's/^rust-version *= *"\(.*\)"/\1/p' "$PROYECTO/Cargo.toml")"
ACTUAL="$(rustc --version | cut -d' ' -f2)"
if [ "$(printf '%s\n%s\n' "$MINIMA" "$ACTUAL" | sort -V | head -1)" != "$MINIMA" ]; then
    echo "Rust $ACTUAL es anterior a la $MINIMA que necesita CeltDV: se actualiza con rustup."
    rustup update stable
fi
rustc --version

echo "[2/4] Bibliotecas de desarrollo para egui"
if command -v apt-get >/dev/null 2>&1; then
    sudo apt-get update
    sudo apt-get install -y build-essential libxcb-render0-dev libxcb-shape0-dev \
        libxcb-xfixes0-dev libxkbcommon-dev libgtk-3-dev
elif command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y gcc libxcb-devel libxkbcommon-devel gtk3-devel
else
    echo "Gestor de paquetes no reconocido: instala a mano las bibliotecas de X11, xkbcommon y GTK 3."
fi

echo "[3/4] Compilación"
cd "$PROYECTO"
cargo build --release

echo "[4/4] Comprobación final"
cargo test -p celtdv -p xtask

echo ""
echo "Listo. Copia target/release/celtdv a la carpeta que quieras y ejecútalo:"
echo "  ./celtdv"
