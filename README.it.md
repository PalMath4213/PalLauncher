# PalLauncher

[English](README.md) · **Italiano**

Tutte le app e i giochi di [PalMath](https://github.com/PalMath4213) in un posto solo, su Linux, Windows e Android.

![PalLauncher](immagini/negozio.png)

- **Negozio e libreria**, con una pagina per ogni app: descrizione, immagini e un solo pulsante.
- **Sceglie il file giusto** per il tuo sistema. Se un'app non c'è per il tuo, te lo dice.
- **Apre, aggiorna e toglie** quello che hai installato, e ti avvisa quando esce una versione nuova.
- **Le app nuove compaiono da sole**, senza aggiornare il launcher.
- **Nero più un colore**, che scegli tu.
- **Si aggiorna da solo.** Ogni file scaricato viene confrontato con l'impronta pubblicata da GitHub.

## Installazione

| Sistema | File | Come |
|---|---|---|
| Bazzite, Fedora e ogni Linux con Flatpak | `PalLauncher-1.0.1.flatpak` | `flatpak install --user PalLauncher-1.0.1.flatpak` |
| Debian 12+, Ubuntu 24.04+, Mint 22+ | `pallauncher_1.0.1_amd64.deb` | `sudo apt install ./pallauncher_1.0.1_amd64.deb` |
| Altri Linux | `PalLauncher-1.0.1-linux-x86_64.zip` | estrailo e avvia `./install.sh` |
| Windows 10/11 (sperimentale) | `PalLauncher-1.0.1-setup.exe` | doppio clic |
| Android 8+, 64 bit (sperimentale) | `PalLauncher-1.0.1.apk` | aprilo sul telefono e consenti l'installazione |

I file sono nella pagina [Releases](../../releases/latest). I due file `update` servono al launcher: non vanno
scaricati a mano.

- La versione per Windows è stata provata solo con Wine, quella per Android solo con un emulatore.
- Il file per Windows non è firmato: se compare l'avviso di SmartScreen scegli **Ulteriori informazioni** e poi
  **Esegui comunque**.
- Quasi tutte le app non hanno ancora una versione per Android. Furry in Casa si apre nel browser.

### Dal terminale

```bash
curl -fLO https://github.com/PalMath4213/PalLauncher/releases/download/v1.0.1/PalLauncher-1.0.1.flatpak
flatpak install --user ./PalLauncher-1.0.1.flatpak
flatpak run org.pallauncher.PalLauncher
```

## Account GitHub (facoltativo)

Senza account GitHub concede 60 richieste all'ora per ogni rete. Se finiscono, **Impostazioni → Accedi con GitHub** porta
il limite a 5.000. Scrivi un codice breve sul sito di GitHub: il launcher non vede mai la password, non legge i
repository privati e non può modificare niente. Il permesso resta sul tuo dispositivo.

## Permessi

Il Flatpak può eseguire comandi fuori dal suo recinto (`org.freedesktop.Flatpak`): gli serve per installare e aprire le
altre app. Su Android chiede di installare app e di mandare notifiche sulle versioni nuove.

## Aggiungere un'app al negozio

Un'app compare quando il suo repository, sullo stesso profilo GitHub, contiene `launcher/scheda.json` con un logo e da
una a tre immagini. Le cartelle in [`schede`](schede) sono esempi. `{v}` nel nome di un file è la versione della release.

## Compilare

Servono `podman`, `python3` e `flatpak`. `./pacchetti/crea.sh` crea i pacchetti in `pacchetti/pronti`. Usa l'immagine di
compilazione di [PalMix](https://github.com/PalMath4213/PalMix), cercata in `~/Progetti/PalMix`. Per l'apk serve anche
una propria chiave di firma.

## Licenza

GPL-3.0. Le librerie e le loro licenze sono elencate in ogni pacchetto.
