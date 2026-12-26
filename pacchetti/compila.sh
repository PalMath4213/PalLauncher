#!/usr/bin/env bash
# Esegue cargo nel contenitore di PalMix (glibc 2.31: va anche sulle distribuzioni non recenti).
#   ./pacchetti/compila.sh build --profile prova --example finestra
set -euo pipefail
qui="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
radice="$(dirname "$qui")"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/pallauncher-build"
pronti="${XDG_CACHE_HOME:-$HOME/.cache}/palmix-build/cargo" # librerie già scaricate da PalMix
mkdir -p "$cache" "$pronti"
podman image exists localhost/palmix-compile || podman build --target compile -t localhost/palmix-compile -f "$HOME/Progetti/PalMix/packaging/Containerfile"
exec podman run --rm --security-opt label=disable -v "$radice:/app" -v "$cache:/target" -v "$pronti:/cargo" -w /app \
  -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e RUSTFLAGS="--remap-path-prefix=/cargo=/cargo" localhost/palmix-compile cargo "$@"
