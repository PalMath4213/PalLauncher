//! Il launcher che si aggiorna da solo.
//!
//! Il Flatpak si reinstalla. Negli altri casi (deb, zip, Windows) il programma nuovo va nella cartella
//! dell'utente, senza password; all'avvio quello installato gli passa la mano. Uno che per due volte
//! non arriva a mostrare la finestra si salta.
use crate::catalogo::{piu_nuova, Sistema};
use crate::{dati, sistema};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const ATTIVO: &str = "PALLAUNCHER_ATTIVO"; // cartella dell'aggiornamento in uso
const BASE: &str = "PALLAUNCHER_BASE"; // il programma installato
const PROGRAMMA: &str = if cfg!(windows) { "pallauncher.exe" } else { "pallauncher" };

fn cartella() -> PathBuf {
    dati::cartella().join("aggiornamenti")
}

pub fn file(versione: &str) -> String {
    if sistema::QUI == Sistema::Android {
        format!("PalLauncher-{versione}.apk")
    } else if sistema::in_flatpak() {
        format!("PalLauncher-{versione}.flatpak")
    } else {
        format!("PalLauncher-{versione}-update-{}.gz", if cfg!(windows) { "windows" } else { "linux" })
    }
}

fn tentativi(d: &Path) -> u32 {
    std::fs::read_to_string(d.join("tentativi")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// Se c'è un aggiornamento scaricato lo avvia al posto di questo programma, e non ritorna.
pub fn passa_la_mano() {
    if std::env::var_os(ATTIVO).is_some() || sistema::in_flatpak() {
        return;
    }
    let nome = |d: &Path| d.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut buoni: Vec<PathBuf> = std::fs::read_dir(cartella()).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|d| piu_nuova(&nome(d), env!("CARGO_PKG_VERSION")) && d.join(PROGRAMMA).is_file() && tentativi(d) < 2).collect();
    buoni.sort_by(|a, b| if piu_nuova(&nome(a), &nome(b)) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
    let (Some(d), Ok(io)) = (buoni.first(), std::env::current_exe()) else { return };
    let _ = std::fs::write(d.join("tentativi"), (tentativi(d) + 1).to_string());
    let mut c = Command::new(d.join(PROGRAMMA));
    c.env(ATTIVO, d).env(BASE, io);
    sostituisci(c);
}

/// La finestra si è aperta: questo aggiornamento è buono.
pub fn funziona() {
    if let Some(d) = std::env::var_os(ATTIVO) {
        let _ = std::fs::write(Path::new(&d).join("tentativi"), "0");
    }
}

fn sostituisci(mut c: Command) {
    #[cfg(unix)]
    eprintln!("aggiornamento: {}", std::os::unix::process::CommandExt::exec(&mut c));
    #[cfg(not(unix))]
    match c.spawn() {
        Ok(_) => std::process::exit(0),
        Err(e) => eprintln!("aggiornamento: {e}"),
    }
}

/// Mette al suo posto il file scaricato: parte al prossimo avvio.
pub fn aggiorna(scaricato: &Path, versione: &str) -> Result<(), String> {
    if sistema::in_flatpak() {
        return sistema::aggiorna_flatpak_mio(scaricato);
    }
    let fatto = (|| {
        let mut programma = vec![];
        flate2::read::GzDecoder::new(std::fs::File::open(scaricato)?).take(200_000_000).read_to_end(&mut programma)?;
        if !programma.starts_with(if cfg!(windows) { b"MZ" } else { b"\x7fELF" }) {
            return Err(std::io::Error::other("il file scaricato non è un programma"));
        }
        let attiva = std::env::var_os(ATTIVO).map(PathBuf::from);
        for d in std::fs::read_dir(cartella()).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| Some(d) != attiva.as_ref()) {
            let _ = std::fs::remove_dir_all(d);
        }
        let nuovo = cartella().join(versione).join(PROGRAMMA);
        dati::scrivi_byte(&nuovo, &programma)?;
        #[cfg(unix)]
        std::fs::set_permissions(&nuovo, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        Ok(())
    })();
    let _ = std::fs::remove_file(scaricato);
    fatto.map_err(|e| e.to_string())
}

/// Riapre il launcher aggiornato al posto di questo.
pub fn riparti() {
    if sistema::in_flatpak() {
        return sistema::riapri_flatpak_mio();
    }
    if let Some(io) = std::env::var_os(BASE).map(PathBuf::from).or_else(|| std::env::current_exe().ok()) {
        let mut c = Command::new(io);
        c.env_remove(ATTIVO).env_remove(BASE);
        sostituisci(c);
    }
}
