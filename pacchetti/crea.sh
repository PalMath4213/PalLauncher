#!/usr/bin/env bash
# Crea i pacchetti in pacchetti/pronti.
#   ./pacchetti/crea.sh                  tutti
#   ./pacchetti/crea.sh flatpak deb      solo alcuni (flatpak deb zip exe aggiornamento apk)
# Servono: podman, python3 e flatpak con org.freedesktop.Platform 25.08.
set -euo pipefail
ID=org.pallauncher.PalLauncher
RUNTIME=25.08
LINUX=x86_64-unknown-linux-gnu
WIN=x86_64-pc-windows-gnu
qui="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
radice="$(dirname "$qui")"
VERSIONE="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$radice/Cargo.toml" | head -1)"
[ -n "$VERSIONE" ]
pronti="$qui/pronti"
cache="${XDG_CACHE_HOME:-$HOME/.cache}"
work="$(mktemp -d -p "$cache")"
trap 'rm -rf -- "${work:?}"' EXIT
mkdir -p "$pronti"
[ $# -gt 0 ] || set -- flatpak deb zip exe aggiornamento apk

attrezzi() {  # comando in Debian: makensis, dpkg-deb
  podman image exists localhost/palmix-tools || podman build --target tools -t localhost/palmix-tools -f "$HOME/Progetti/PalMix/packaging/Containerfile"
  podman run --rm --security-opt label=disable -v "$radice:/app:ro" -v "$work:/work" -v "$pronti:/pronti" localhost/palmix-tools "$@"
}

programma() {  # target, eseguibile, destinazione
  local bersagli=(--target "$1")
  case " $tutti " in *" exe "*|*" aggiornamento "*) bersagli=(--target $LINUX --target $WIN) ;; esac  # insieme si fa prima
  [ -f "$work/fatto" ] || "$qui/compila.sh" build --release --locked "${bersagli[@]}" --bin pallauncher
  touch "$work/fatto"
  [ ! -d "$3" ] || return 0
  mkdir -p "$3"
  cp "$cache/pallauncher-build/$1/release/$2" "$3/"
  "$qui/compila.sh" metadata --format-version 1 --locked --filter-platform "$1" > "$work/$1.json"
  sed -i "s|\"/cargo/|\"$cache/palmix-build/cargo/|g" "$work/$1.json"
  python3 "$qui/licenze.py" "$work/$1.json" "$3/LIBRERIE.txt"
  { echo; echo "Noto Sans"; cat "$radice/ui/caratteri/OFL.txt"; } >> "$3/LIBRERIE.txt"
  cp "$radice/LICENSE" "$3/LICENSE.txt"
}
linux() { programma $LINUX pallauncher "$work/linux"; }
windows() { programma $WIN pallauncher.exe "$work/windows"; }

crea_flatpak() {
  linux
  local d="$work/flatpak"
  flatpak build-init "$d" $ID org.freedesktop.Platform org.freedesktop.Platform $RUNTIME
  mkdir -p "$d"/files/{bin,share/applications,share/icons/hicolor/{256x256,scalable}/apps,share/licenses/$ID}
  cp "$work/linux/pallauncher" "$d/files/bin/"
  cp "$work"/linux/*.txt "$d/files/share/licenses/$ID/"
  cp "$qui/linux/$ID.desktop" "$d/files/share/applications/"
  cp "$qui/icona.png" "$d/files/share/icons/hicolor/256x256/apps/$ID.png"
  cp "$qui/icona.svg" "$d/files/share/icons/hicolor/scalable/apps/$ID.svg"
  # org.freedesktop.Flatpak: senza, dal Flatpak non si possono installare né aprire altre app.
  flatpak build-finish "$d" --command=pallauncher --share=network --share=ipc --socket=wayland --socket=fallback-x11 \
    --filesystem=xdg-download --talk-name=org.freedesktop.Flatpak
  flatpak build-export "$work/repo" "$d" stable >/dev/null
  flatpak build-bundle "$work/repo" "$pronti/PalLauncher-$VERSIONE.flatpak" $ID stable \
    --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo
}

crea_deb() {
  linux
  local d="$work/deb"
  mkdir -p "$d"/{DEBIAN,opt/pallauncher,usr/bin,usr/share/applications,usr/share/icons/hicolor/{256x256,scalable}/apps}
  cp "$work"/linux/* "$d/opt/pallauncher/"
  cp "$qui/linux/$ID.desktop" "$d/usr/share/applications/"
  cp "$qui/icona.png" "$d/usr/share/icons/hicolor/256x256/apps/$ID.png"
  cp "$qui/icona.svg" "$d/usr/share/icons/hicolor/scalable/apps/$ID.svg"
  cat > "$d/DEBIAN/control" <<C
Package: pallauncher
Version: $VERSIONE
Architecture: amd64
Maintainer: PalLauncher <pallauncher@localhost>
Installed-Size: $(du -sk "$d/opt" | cut -f1)
Depends: libc6 (>= 2.31), libgcc-s1, libfontconfig1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libwayland-client0, xdg-utils
Recommends: fuse3 | fuse, flatpak
Section: games
Priority: optional
Description: The apps and games by PalMath, all in one place
 Shows the apps and games published on GitHub, downloads the right version for
 your system, opens them and keeps them up to date.
C
  find "$d" -type d -exec chmod 755 {} +
  find "$d" -type f -exec chmod 644 {} +
  chmod 755 "$d/opt/pallauncher/pallauncher"
  ln -s /opt/pallauncher/pallauncher "$d/usr/bin/pallauncher"
  attrezzi dpkg-deb --root-owner-group -Zxz --build /work/deb "/pronti/pallauncher_${VERSIONE}_amd64.deb" >/dev/null
}

crea_zip() {
  linux
  local d="$work/zip/PalLauncher-$VERSIONE"
  mkdir -p "$d"
  cp "$work"/linux/* "$qui"/linux/{install.sh,$ID.desktop} "$d/"
  cp "$qui/icona.png" "$d/pallauncher.png"
  chmod +x "$d/install.sh"
  rm -f "$pronti/PalLauncher-$VERSIONE-linux-x86_64.zip"
  (cd "$work/zip" && python3 -m zipfile -c "$pronti/PalLauncher-$VERSIONE-linux-x86_64.zip" "PalLauncher-$VERSIONE")
}

crea_exe() {
  windows
  attrezzi makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$VERSIONE" -DSRC=/work/windows -DICON=/app/pacchetti/windows/icona.ico \
    "-DOUT=/pronti/PalLauncher-$VERSIONE-setup.exe" /app/pacchetti/windows/pallauncher.nsi
}

crea_aggiornamento() {  # solo il programma, per chi ha deb, zip o Windows: il launcher lo scarica da solo
  linux
  windows
  gzip -9nc "$work/linux/pallauncher" > "$pronti/PalLauncher-$VERSIONE-update-linux.gz"
  gzip -9nc "$work/windows/pallauncher.exe" > "$pronti/PalLauncher-$VERSIONE-update-windows.gz"
}

crea_apk() {  # telefoni a 64 bit con Android 8 o più recente
  local t=aarch64-linux-android firma="$HOME/.local/share/pallauncher-firma" l="$work/licenze-apk"
  # Senza questa chiave gli aggiornamenti non si installano sopra le versioni già date: tenerne una copia, mai pubblicarla.
  [ -f "$firma/chiave.p12" ] || { echo "Manca la chiave per firmare l'apk: $firma/chiave.p12" >&2; exit 1; }
  podman image exists localhost/pallauncher-apk || podman build --target apk -t localhost/pallauncher-apk "$qui/android"
  mkdir -p "$l"
  "$qui/compila.sh" metadata --format-version 1 --locked --filter-platform $t > "$work/$t.json"
  sed -i "s|\"/cargo/|\"$cache/palmix-build/cargo/|g" "$work/$t.json"
  python3 "$qui/licenze.py" "$work/$t.json" "$l/LIBRERIE.txt"
  { echo; echo "Noto Sans"; cat "$radice/ui/caratteri/OFL.txt"; } >> "$l/LIBRERIE.txt"
  { echo; echo "Skia"; cat "$qui/android/skia-LICENSE.txt"; } >> "$l/LIBRERIE.txt"
  cp "$radice/LICENSE" "$l/LICENSE.txt"
  podman run --rm --security-opt label=disable -v "$radice:/app" -v "$cache/pallauncher-build:/target" -v "$cache/palmix-build/cargo:/cargo" \
    -v "$firma:/firma:ro" -v "$l:/licenze:ro" -v "$pronti:/pronti" -w /app -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target/android \
    localhost/pallauncher-apk bash pacchetti/android/compila.sh release aarch64 "/pronti/PalLauncher-$VERSIONE.apk" "$VERSIONE"
}

tutti="$*"
for t in "$@"; do echo "== $t"; "crea_$t"; done
ls -lh "$pronti"
