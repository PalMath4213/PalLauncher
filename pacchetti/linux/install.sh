#!/usr/bin/env bash
# Installs PalLauncher for your user only, no admin rights needed.
#   bash install.sh            install or update
#   bash install.sh --remove   uninstall (your apps and settings are kept)
set -euo pipefail
say() { case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in it*) echo "$2" ;; *) echo "$1" ;; esac; }  # English, italiano
here="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
ID=org.pallauncher.PalLauncher
app="${HOME:?}/.local/opt/pallauncher"
bin="$HOME/.local/bin/pallauncher"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
desktop="$data/applications/$ID.desktop"
icon="$data/icons/hicolor/256x256/apps/$ID.png"

remove_app() { rm -f -- "$app"/{pallauncher,LICENSE.txt,LIBRERIE.txt}; rmdir "$app" 2>/dev/null || true; }

if [ "${1:-}" = --remove ]; then
  remove_app
  rm -f -- "$bin" "$desktop" "$icon"
  rm -rf -- "${data:?}/pallauncher/aggiornamenti"
  say "PalLauncher removed. Your apps and settings are still in $data/pallauncher" \
      "PalLauncher rimosso. App e impostazioni sono ancora in $data/pallauncher"
  exit
fi

mkdir -p "$app" "$(dirname "$bin")" "$(dirname "$desktop")" "$(dirname "$icon")"
remove_app
mkdir -p "$app"
cp "$here"/{pallauncher,LICENSE.txt,LIBRERIE.txt} "$app/"
chmod +x "$app/pallauncher"
cp "$here/pallauncher.png" "$icon"
rm -f -- "$bin"
ln -s "$app/pallauncher" "$bin"
sed "s|^Exec=.*|Exec=\"$bin\"|" "$here/$ID.desktop" > "$desktop"
update-desktop-database "$data/applications" 2>/dev/null || true
say "Done. Open PalLauncher from your applications menu, or with: $bin" "Fatto. Apri PalLauncher dal menu delle applicazioni, oppure con: $bin"
