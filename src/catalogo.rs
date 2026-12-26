//! Il catalogo: ogni repository del profilo che ha `launcher/scheda.json` è un'app o un gioco.
//! Così le novità compaiono da sole, senza aggiornare il launcher.
use crate::{dati, rete};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

include!(concat!(env!("OUT_DIR"), "/schede.rs"));

/// Il repository del launcher: non è nell'elenco, serve per aggiornarsi.
pub const IO: &str = "PalLauncher";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sistema {
    Linux,
    Windows,
    Android,
    #[serde(other)]
    Altro, // di una versione futura del launcher
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Forma {
    Flatpak,
    Appimage,
    Deb,
    Installer,
    Exe,
    Zip,
    Apk,
    #[serde(other)]
    Altro,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pacchetto {
    pub sistema: Sistema,
    pub forma: Forma,
    pub file: String, // {v} diventa il numero di versione
    #[serde(default)]
    pub programma: String, // zip: il programma da aprire
    #[serde(default)]
    pub launcher: bool, // edizione che si aggiorna solo da qui: ha la precedenza e non si offre da salvare
    #[serde(default)]
    pub chiave: String, // installer: il nome in «App installate» di Windows (HKCU, Uninstall)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scheda {
    pub nome: String,
    pub tipo: String, // "gioco" o "app"
    pub breve: String,
    pub descrizione: String,
    pub logo: String,
    pub immagini: Vec<String>,
    pub flatpak: String,
    pub android: String, // nome del pacchetto, come org.esempio.app
    pub web: String,
    pub pacchetti: Vec<Pacchetto>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Allegato {
    pub name: String,
    pub size: u64,
    #[serde(default)]
    pub digest: Option<String>,
    pub browser_download_url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Uscita {
    pub tag_name: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Allegato>,
}

impl Uscita {
    pub fn versione(&self) -> &str {
        self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voce {
    pub repo: String,
    pub ramo: String,
    pub cambiato: String, // ultima modifica del repository: se cambia, si riscaricano le immagini
    pub interna: bool,    // scheda presa dal programma
    pub scheda: Scheda,
    pub uscite: Vec<Uscita>, // dalla più recente
}

impl Voce {
    pub fn ultima(&self) -> Option<&Uscita> {
        self.uscite.first()
    }

    /// Il file della release per un pacchetto, se è stato davvero pubblicato.
    pub fn allegato(&self, p: &Pacchetto) -> Option<&Allegato> {
        let u = self.ultima()?;
        let nome = p.file.replace("{v}", u.versione());
        u.assets.iter().find(|a| a.name == nome && nome_semplice(&nome))
    }

    pub fn gioco(&self) -> bool {
        self.scheda.tipo == "gioco"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalogo {
    pub quando: u64,
    #[serde(default)]
    pub interne: u64, // le schede dentro il launcher che l'ha scritto
    pub voci: Vec<Voce>,
    pub io: Vec<Uscita>, // versioni del launcher
}

#[derive(Deserialize)]
struct Repo {
    name: String,
    default_branch: String,
    #[serde(default)]
    pushed_at: Option<String>,
    #[serde(default)]
    fork: bool,
    #[serde(default)]
    archived: bool,
}

/// Un nome senza cartelle, che si può usare in un percorso e in un indirizzo.
pub fn nome_semplice(n: &str) -> bool {
    !n.is_empty() && !n.starts_with('.') && n.len() < 120 && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

fn leggi_scheda(byte: &[u8]) -> Option<Scheda> {
    let s: Scheda = serde_json::from_slice(byte).ok()?;
    let id_giusto = [&s.flatpak, &s.android].iter().all(|n| n.is_empty() || (nome_semplice(n) && !n.starts_with('-') && n.contains('.')));
    let web_giusto = s.web.is_empty() || s.web.starts_with("https://");
    let pacchi_giusti = s.pacchetti.iter().all(|p| [&p.programma, &p.chiave].iter().all(|n| n.is_empty() || nome_semplice(n)));
    (!s.nome.is_empty() && id_giusto && web_giusto && pacchi_giusti).then_some(s)
}

fn interno(repo: &str, file: &str) -> Option<&'static [u8]> {
    INTERNE.iter().find(|(r, f, _)| *r == repo && *f == file).map(|(_, _, b)| *b)
}

pub fn adesso() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn file() -> PathBuf {
    dati::cache().join("catalogo.json")
}

impl Catalogo {
    /// L'ultimo visto o, la prima volta, quello dentro il programma.
    pub fn carica() -> Self {
        let mut c: Self = dati::leggi(&file());
        if c.voci.is_empty() {
            c.voci = INTERNE.iter().filter(|(_, f, _)| *f == "scheda.json").filter_map(|(r, _, b)| {
                Some(Voce { repo: r.to_string(), interna: true, scheda: leggi_scheda(b)?, ..Default::default() })
            }).collect();
            c.ordina();
        }
        c
    }

    fn ordina(&mut self) {
        self.voci.sort_by_key(|v| (!v.gioco(), v.scheda.nome.to_lowercase()));
    }

    /// Rilegge tutto da GitHub. Se un pezzo non arriva resta quello di prima.
    pub fn aggiorna(vecchio: &Catalogo) -> Result<Catalogo, String> {
        let elenco = rete::prendi(&rete::api(&format!("users/{}/repos?per_page=100&sort=pushed", rete::PROFILO)))?;
        let repo: Vec<Repo> = serde_json::from_slice(&elenco.unwrap_or_default()).map_err(|_| "GitHub ha dato una risposta che non capisco.")?;
        let coda = Mutex::new(repo.into_iter().filter(|r| !r.fork && !r.archived && nome_semplice(&r.name)));
        let fatto = Mutex::new(Catalogo { quando: adesso(), interne: interne(), ..Default::default() });
        let errore = Mutex::new(None);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| loop {
                    let Some(r) = coda.lock().unwrap().next() else { break };
                    let prima = vecchio.voci.iter().find(|v| v.repo == r.name);
                    if r.name == IO {
                        let io = uscite(&r.name).unwrap_or_else(|_| vecchio.io.clone());
                        fatto.lock().unwrap().io = io;
                        continue;
                    }
                    match una(&r, prima) {
                        Ok(Some(v)) => fatto.lock().unwrap().voci.push(v),
                        Ok(None) => {}
                        Err(e) => {
                            fatto.lock().unwrap().voci.extend(prima.cloned());
                            *errore.lock().unwrap() = Some(e);
                        }
                    }
                });
            }
        });
        let mut nuovo = fatto.into_inner().unwrap();
        nuovo.ordina();
        dati::scrivi(&file(), &nuovo);
        match errore.into_inner().unwrap() {
            Some(e) if nuovo.voci.is_empty() => Err(e),
            _ => Ok(nuovo),
        }
    }
}

/// Cambia quando il launcher viene aggiornato con schede diverse.
pub fn interne() -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    INTERNE.iter().filter(|(_, f, _)| *f == "scheda.json").for_each(|s| s.hash(&mut h));
    h.finish()
}

fn una(r: &Repo, prima: Option<&Voce>) -> Result<Option<Voce>, String> {
    let lontana = rete::prendi(&rete::grezzo(&r.name, &r.default_branch, "scheda.json"))?.and_then(|b| leggi_scheda(&b));
    let interna = lontana.is_none();
    let Some(scheda) = lontana.or_else(|| leggi_scheda(interno(&r.name, "scheda.json")?)) else { return Ok(None) };
    let uscite = if scheda.pacchetti.is_empty() {
        vec![]
    } else {
        uscite(&r.name).or_else(|e| prima.map(|p| p.uscite.clone()).ok_or(e))?
    };
    Ok(Some(Voce { repo: r.name.clone(), ramo: r.default_branch.clone(), cambiato: r.pushed_at.clone().unwrap_or_default(), interna, scheda, uscite }))
}

fn uscite(repo: &str) -> Result<Vec<Uscita>, String> {
    let b = rete::prendi(&rete::api(&format!("repos/{}/{repo}/releases?per_page=10", rete::PROFILO)))?.unwrap_or(b"[]".to_vec());
    let u: Vec<Uscita> = serde_json::from_slice(&b).map_err(|_| "GitHub ha dato una risposta che non capisco.")?;
    Ok(u.into_iter().filter(|u| !u.draft && !u.prerelease).collect())
}

/// Un'immagine della scheda: dal programma, dalla cache o da GitHub.
pub fn immagine(v: &Voce, nome: &str) -> Option<Vec<u8>> {
    if !nome_semplice(nome) {
        return None;
    }
    if v.interna {
        return interno(&v.repo, nome).map(<[u8]>::to_vec);
    }
    let data: String = v.cambiato.chars().filter(char::is_ascii_digit).collect();
    let cartella = dati::cache().join("immagini").join(&v.repo);
    let qui = cartella.join(format!("{data}-{nome}"));
    if let Ok(b) = std::fs::read(&qui) {
        return Some(b);
    }
    let b = rete::prendi(&rete::grezzo(&v.repo, &v.ramo, nome)).ok()??;
    // via la copia vecchia della stessa immagine
    for e in std::fs::read_dir(&cartella).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().split_once('-').is_some_and(|(_, n)| n == nome) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = dati::scrivi_byte(&qui, &b);
    Some(b)
}

/// Confronta i numeri: 1.10 è più nuova di 1.9.
pub fn piu_nuova(a: &str, di: &str) -> bool {
    let n = |v: &str| v.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse::<u64>().ok()).collect::<Vec<_>>();
    n(a) > n(di)
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn schede_interne_giuste() {
        let c = INTERNE.iter().filter(|(_, f, _)| *f == "scheda.json");
        for (r, _, b) in c {
            let s = leggi_scheda(b).unwrap_or_else(|| panic!("{r}"));
            for i in s.immagini.iter().chain([&s.logo]) {
                assert!(interno(r, i).is_some_and(|b| crate::figure::prepara(b, 64, 64, 8.0, true).is_some()), "{r}/{i}");
            }
        }
    }

    #[test]
    fn versioni() {
        assert!(piu_nuova("1.10.0", "1.9.9"));
        assert!(!piu_nuova("2.0.1", "2.0.1"));
    }

    #[test]
    fn schede_cattive() {
        for s in [r#"{"nome":""}"#, r#"{"nome":"a","web":"file:///etc"}"#, r#"{"nome":"a","flatpak":"--system"}"#, r#"{"nome":"a","flatpak":"a/b.c"}"#, r#"{"nome":"a","pacchetti":[{"sistema":"windows","forma":"zip","file":"x","programma":"../x.exe"}]}"#, "boh"] {
            assert!(leggi_scheda(s.as_bytes()).is_none(), "{s}");
        }
        let s = leggi_scheda(br#"{"nome":"a","novita":1,"pacchetti":[{"sistema":"mac","forma":"dmg","file":"x"}]}"#).unwrap();
        assert_eq!((s.pacchetti[0].sistema, s.pacchetti[0].forma), (Sistema::Altro, Forma::Altro));
        for n in ["../a", "", ".a", "a/b", "a b"] {
            assert!(!nome_semplice(n), "{n}");
        }
    }
}
