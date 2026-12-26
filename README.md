# PalLauncher

**English** · [Italiano](README.it.md)

All the [PalMath](https://github.com/PalMath4213) apps and games in one place, on Linux, Windows and Android.

![PalLauncher](immagini/negozio.png)

- **Store and library** with a page for each app: description, pictures and a single button.
- **Picks the right file** for your system. If an app isn't made for it, it says so.
- **Opens, updates and removes** what you installed, and tells you when a new version is out.
- **New apps show up by themselves**, without updating the launcher.
- **Black plus one color**, and you choose the color.
- **Updates itself.** Every download is checked against the fingerprint published by GitHub.

The interface is in Italian.

## Install

| System | File | How |
|---|---|---|
| Bazzite, Fedora, any Linux with Flatpak | `PalLauncher-1.0.1.flatpak` | `flatpak install --user PalLauncher-1.0.1.flatpak` |
| Debian 12+, Ubuntu 24.04+, Mint 22+ | `pallauncher_1.0.1_amd64.deb` | `sudo apt install ./pallauncher_1.0.1_amd64.deb` |
| Other Linux | `PalLauncher-1.0.1-linux-x86_64.zip` | extract it and run `./install.sh` |
| Windows 10/11 (experimental) | `PalLauncher-1.0.1-setup.exe` | double-click |
| Android 8+, 64-bit (experimental) | `PalLauncher-1.0.1.apk` | open it on the phone and allow the installation |

All files are on the [Releases](../../releases/latest) page. The two `update` files are for the launcher itself: you
don't need to download them.

- The Windows version has only been tested with Wine, and the Android one with an emulator.
- The Windows file is not signed, so SmartScreen may show a warning: choose **More info**, then **Run anyway**.
- Most apps don't have an Android version yet. Furry in Casa opens in the browser.

### From the terminal

```bash
curl -fLO https://github.com/PalMath4213/PalLauncher/releases/download/v1.0.1/PalLauncher-1.0.1.flatpak
flatpak install --user ./PalLauncher-1.0.1.flatpak
flatpak run org.pallauncher.PalLauncher
```

## GitHub account (optional)

Without an account GitHub allows 60 requests per hour for each network. If you run out, **Impostazioni → Accedi con
GitHub** raises the limit to 5,000. You type a short code on GitHub's website: the launcher never sees your password,
can't read private repositories and can't change anything. The permission stays on your device.

## Permissions

The Flatpak can run commands outside its sandbox (`org.freedesktop.Flatpak`): it needs this to install and open the
other apps. On Android it asks to install apps, and to send notifications about new versions.

## Add an app to the store

An app shows up when its repository, on the same GitHub profile, contains `launcher/scheda.json` with a logo and one to
three pictures. The folders in [`schede`](schede) are examples. `{v}` in a file name is the version of the release.

## Build

You need `podman`, `python3` and `flatpak`. `./pacchetti/crea.sh` creates the packages in `pacchetti/pronti`. It uses
the build image of [PalMix](https://github.com/PalMath4213/PalMix), looked up in `~/Progetti/PalMix`. The apk also needs
your own signing key.

## License

GPL-3.0. The libraries and their licenses are listed in each package.
