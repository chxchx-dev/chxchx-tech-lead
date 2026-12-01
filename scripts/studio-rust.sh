#!/usr/bin/env bash
# Builds and opens the Rust ChxStudio from this checkout (Linux/macOS).
# The legacy Qt Studio installs a launcher with the same name (`chxstudio`);
# this script runs the Rust binary by its explicit path so the two never get mixed up.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
project="${1:-$PWD}"
cargo build --release --manifest-path "$root/Cargo.toml" --bin chxstudio-gui
binary="$root/target/release/chxstudio-gui"
echo "Abriendo $binary"
echo "Instalado en el PATH (puede ser el Studio Qt): $(command -v chxstudio || echo ninguno)"
exec "$binary" "$project"
