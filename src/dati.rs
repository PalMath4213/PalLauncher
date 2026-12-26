//! Cartelle e file salvati: impostazioni, app installate, ultimo catalogo visto.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

const NOME: &str = "pallauncher";

/// Su Android le cartelle le decide il sistema.
pub static BASE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn cartella() -> PathBuf {
    if let Some(b) = BASE.get() {
        return b.clone();
    }
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join(NOME)
}

pub fn cache() -> PathBuf {
    if let Some(b) = BASE.get() {
        return b.join("cache");
    }
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join(NOME)
}

pub fn leggi<T: DeserializeOwned + Default>(file: &Path) -> T {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Scrive a parte e poi rinomina: se manca la corrente resta il file di prima.
pub fn scrivi_byte(file: &Path, byte: &[u8]) -> io::Result<()> {
    scrivi_con(file, byte, false)
}

/// Come sopra, ma il file lo legge solo chi usa il computer adesso.
pub fn scrivi_privato(file: &Path, byte: &[u8]) -> io::Result<()> {
    scrivi_con(file, byte, true)
}

fn scrivi_con(file: &Path, byte: &[u8], privato: bool) -> io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut parte = file.as_os_str().to_owned();
    parte.push(format!(".{}.parte", std::process::id()));
    let mut come = std::fs::OpenOptions::new();
    come.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if privato {
        std::os::unix::fs::OpenOptionsExt::mode(&mut come, 0o600);
    }
    #[cfg(not(unix))]
    let _ = privato; // su Windows la cartella è già solo della persona
    io::Write::write_all(&mut come.open(&parte)?, byte)?;
    std::fs::rename(&parte, file)
}

pub fn scrivi<T: Serialize>(file: &Path, cosa: &T) {
    let fatto = serde_json::to_vec_pretty(cosa).map_err(io::Error::from).and_then(|b| scrivi_byte(file, &b));
    if let Err(e) = fatto {
        eprintln!("{}: {e}", file.display());
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Impostazioni {
    pub tinta: f32, // da 0 a 360
}

impl Default for Impostazioni {
    fn default() -> Self {
        Impostazioni { tinta: 218.0 }
    }
}

impl Impostazioni {
    fn file() -> PathBuf {
        cartella().join("impostazioni.json")
    }
    pub fn carica() -> Self {
        let mut i: Self = leggi(&Self::file());
        if !(0.0..=360.0).contains(&i.tinta) {
            i = Self::default();
        }
        i
    }
    pub fn salva(&self) {
        scrivi(&Self::file(), self);
    }
}

/// Quello che il launcher ha installato, per ogni repository.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Installata {
    pub versione: String,
    pub file: Option<PathBuf>, // programma da aprire; niente per i Flatpak
    pub commit: String,        // per i Flatpak: se cambia, qualcun altro l'ha aggiornata
}

pub type Installate = BTreeMap<String, Installata>;

fn file_installate() -> PathBuf {
    cartella().join("installate.json")
}

pub fn installate() -> Installate {
    leggi(&file_installate())
}

pub fn cambia_installate(f: impl FnOnce(&mut Installate)) {
    let mut i = installate();
    f(&mut i);
    scrivi(&file_installate(), &i);
}
