//! Accesso facoltativo a GitHub, solo per avere più richieste all'ora (5.000 invece di 60).
//! La password la vede solo GitHub: qui arriva un permesso senza diritti sull'account, e va solo ad api.github.com.
use crate::nucleo::Nucleo;
use crate::{dati, rete};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

/// L'identificativo pubblico del launcher su GitHub (non è un segreto). Vuoto = l'accesso non si mostra.
const CLIENTE: &str = "Ov23liZGuy2kYHuypuSN";
pub const PAGINA: &str = "https://github.com/login/device";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Accesso {
    nome: String,
    permesso: String,
}

static ORA: RwLock<Option<Accesso>> = RwLock::new(None);
static GIRO: AtomicU64 = AtomicU64::new(0); // cambia quando si annulla

#[derive(Default, Deserialize)]
#[serde(default)]
struct Risposta {
    device_code: String,
    user_code: String,
    interval: u64,
    expires_in: u64,
    access_token: String,
    error: String,
}

fn file() -> PathBuf {
    dati::cartella().join("accesso.json")
}

fn cliente() -> &'static str {
    if CLIENTE.is_empty() && rete::finto().is_some() { "prova" } else { CLIENTE }
}

pub fn possibile() -> bool {
    !cliente().is_empty()
}

fn ora() -> Accesso {
    if let Some(a) = &*ORA.read().unwrap() {
        return a.clone();
    }
    ORA.write().unwrap().get_or_insert_with(|| dati::leggi(&file())).clone()
}

pub fn nome() -> String {
    ora().nome
}

pub fn permesso() -> Option<String> {
    Some(ora().permesso).filter(|p| !p.is_empty())
}

/// Dimentica il permesso, se è ancora quello: GitHub non lo accetta più o la persona è uscita.
pub fn dimentica(vecchio: &str) {
    let mut o = ORA.write().unwrap();
    if o.as_ref().is_some_and(|a| a.permesso == vecchio) {
        *o = Some(Accesso::default());
        let _ = std::fs::remove_file(file());
    }
}

pub fn esci(n: &Nucleo) {
    if let Some(p) = permesso() {
        dimentica(&p);
    }
    n.cambia(|s| s.codice_errore.clear());
}

pub fn annulla(n: &Nucleo) {
    GIRO.fetch_add(1, SeqCst);
    n.cambia(|s| s.codice.clear());
}

/// Chiede un codice, lo mostra e aspetta che la persona lo scriva su GitHub.
pub fn entra(n: &Arc<Nucleo>) {
    let giro = GIRO.fetch_add(1, SeqCst) + 1;
    n.cambia(|s| (s.codice, s.codice_errore) = ("…".into(), String::new()));
    let n = n.clone();
    std::thread::spawn(move || {
        let fatto = aspetta(&n, giro);
        if GIRO.load(SeqCst) != giro {
            return;
        }
        n.cambia(|s| {
            s.codice.clear();
            s.codice_errore = fatto.as_ref().err().cloned().unwrap_or_default();
        });
        if fatto.is_ok() {
            n.cerca(true);
        }
    });
}

fn aspetta(n: &Nucleo, giro: u64) -> Result<(), String> {
    let chiedi = |pagina: &str, campi: &[(&str, &str)]| -> Result<Risposta, String> {
        serde_json::from_slice(&rete::modulo(pagina, campi)?).map_err(|_| "GitHub ha dato una risposta che non capisco.".into())
    };
    let r = chiedi("device/code", &[("client_id", cliente())])?;
    if r.device_code.is_empty() || r.user_code.is_empty() {
        return Err("GitHub non ha dato il codice: riprova più tardi.".into());
    }
    if GIRO.load(SeqCst) != giro {
        return Ok(());
    }
    n.cambia(|s| s.codice = r.user_code.clone());
    let fine = Instant::now() + Duration::from_secs(r.expires_in.clamp(60, 1800));
    let mut pausa = r.interval.clamp(1, 60);
    while Instant::now() < fine {
        std::thread::sleep(Duration::from_secs(pausa));
        if GIRO.load(SeqCst) != giro {
            return Ok(());
        }
        let campi = [("client_id", cliente()), ("device_code", &r.device_code), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")];
        let Ok(e) = chiedi("oauth/access_token", &campi) else { continue }; // internet può mancare un momento
        if !e.access_token.is_empty() {
            #[derive(Deserialize)]
            struct Io {
                login: String,
            }
            let io = rete::prendi_con(&rete::api("user"), Some(&e.access_token))?.and_then(|b| serde_json::from_slice::<Io>(&b).ok());
            if GIRO.load(SeqCst) != giro {
                return Ok(());
            }
            let a = Accesso { nome: io.map(|i| i.login).unwrap_or_default(), permesso: e.access_token };
            let b = serde_json::to_vec(&a).unwrap_or_default();
            dati::scrivi_privato(&file(), &b).map_err(|e| format!("Non riesco a salvare l'accesso: {e}"))?;
            *ORA.write().unwrap() = Some(a);
            return Ok(());
        }
        match e.error.as_str() {
            "authorization_pending" => {}
            "slow_down" => pausa += 5,
            "access_denied" => return Err("Hai rifiutato l'accesso su GitHub.".into()),
            "expired_token" => break,
            _ => return Err("GitHub non ha accettato l'accesso: riprova.".into()),
        }
    }
    Err("Il codice è scaduto: premi di nuovo Accedi.".into())
}
