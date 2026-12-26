//! Richieste a GitHub e scaricamenti.
use crate::accesso;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const PROFILO: &str = "PalMath4213";

/// Solo per le prove: un finto GitHub sul proprio PC.
pub fn finto() -> Option<&'static str> {
    static F: OnceLock<Option<String>> = OnceLock::new();
    F.get_or_init(|| std::env::var("PALLAUNCHER_GITHUB").ok().or(option_env!("PALLAUNCHER_FINTO").map(Into::into)).filter(|v| v.starts_with("http://127.0.0.1:"))).as_deref()
}

pub fn api(percorso: &str) -> String {
    format!("{}/{percorso}", finto().map_or("https://api.github.com".into(), |f| format!("{f}/api")))
}

pub fn grezzo(repo: &str, ramo: &str, file: &str) -> String {
    let base = finto().map_or("https://raw.githubusercontent.com".into(), |f| format!("{f}/raw"));
    format!("{base}/{PROFILO}/{repo}/{ramo}/launcher/{file}")
}

/// Si scaricano programmi solo dalle release del profilo.
pub fn fidato(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{PROFILO}/")) || finto().is_some_and(|f| url.starts_with(&format!("{f}/")))
}

fn agente() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        #[allow(deprecated)] // l'alternativa pesa molto di più
        let _ = rustls::crypto::ring::default_provider().install_default();
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_recv_body(Some(Duration::from_secs(1800)))
            .http_status_as_error(false)
            .user_agent("PalLauncher")
            .build()
            .into()
    })
}

/// `Ok(None)` se la pagina non esiste. Alle API, e solo a quelle, si presenta con l'accesso della persona.
pub fn prendi(url: &str) -> Result<Option<Vec<u8>>, String> {
    let permesso = accesso::permesso().filter(|_| url.starts_with(&api("")));
    prendi_con(url, permesso.as_deref())
}

pub fn prendi_con(url: &str, permesso: Option<&str>) -> Result<Option<Vec<u8>>, String> {
    let mut chiedo = agente().get(url);
    if let Some(p) = permesso {
        chiedo = chiedo.header("Authorization", format!("Bearer {p}"));
    }
    let mut r = chiedo.config().timeout_global(Some(Duration::from_secs(40))).build().call()
        .map_err(|_| "GitHub non risponde: controlla internet.".to_string())?;
    match r.status().as_u16() {
        200 => r.body_mut().with_config().limit(20_000_000).read_to_vec().map(Some).map_err(|_| "Connessione interrotta.".into()),
        404 => Ok(None),
        401 if permesso.is_some() => {
            accesso::dimentica(permesso.unwrap_or_default());
            prendi_con(url, None)
        }
        403 | 429 => Err(if permesso.is_none() && accesso::possibile() {
            "GitHub ha ricevuto troppe richieste da questa rete: riprova tra un'ora, o accedi dalle Impostazioni."
        } else {
            "GitHub ha ricevuto troppe richieste da questa rete: riprova tra un'ora."
        }.into()),
        n => Err(format!("GitHub ha risposto con l'errore {n}.")),
    }
}

/// Manda un modulo alle pagine di accesso di GitHub.
pub fn modulo(pagina: &str, campi: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    let base = finto().unwrap_or("https://github.com");
    let mut r = agente().post(format!("{base}/login/{pagina}")).header("Accept", "application/json")
        .config().timeout_global(Some(Duration::from_secs(40))).build()
        .send_form(campi.iter().copied()).map_err(|_| "GitHub non risponde: controlla internet.".to_string())?;
    r.body_mut().with_config().limit(100_000).read_to_vec().map_err(|_| "Connessione interrotta.".into())
}

pub const ANNULLATO: &str = "annullato";

/// Scarica in `dove` controllando l'impronta data da GitHub. `passo` riceve la parte fatta, da 0 a 1.
pub fn scarica(url: &str, impronta: &str, peso: u64, dove: &Path, ferma: &AtomicBool, mut passo: impl FnMut(f32)) -> Result<(), String> {
    if !fidato(url) {
        return Err("Il file non arriva dalle release di GitHub.".into());
    }
    if let Some(d) = dove.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("Non riesco a creare la cartella: {e}"))?;
    }
    let mut parte = dove.as_os_str().to_owned();
    parte.push(format!(".{}.parte", std::process::id()));
    let parte = std::path::PathBuf::from(parte);
    let fatto = (|| {
        let mut r = agente().get(url).call().map_err(|_| "GitHub non risponde: controlla internet.".to_string())?;
        if r.status().as_u16() != 200 {
            return Err(format!("GitHub ha risposto con l'errore {}.", r.status().as_u16()));
        }
        let mut da = r.body_mut().with_config().limit(peso + 1).reader();
        let mut file = std::fs::File::create(&parte).map_err(|e| format!("Non riesco a salvare il file: {e}"))?;
        let (mut conto, mut letti, mut pezzo) = (Sha256::new(), 0u64, vec![0; 128 * 1024]);
        let mut detto = Instant::now();
        loop {
            if ferma.load(Relaxed) {
                return Err(ANNULLATO.into());
            }
            let n = da.read(&mut pezzo).map_err(|e| {
                eprintln!("scaricamento: {e} dopo {letti} byte di {peso}");
                "Connessione interrotta: riprova.".to_string()
            })?;
            if n == 0 {
                break;
            }
            file.write_all(&pezzo[..n]).map_err(|e| format!("Non riesco a salvare il file: {e}"))?;
            conto.update(&pezzo[..n]);
            letti += n as u64;
            if detto.elapsed() > Duration::from_millis(80) {
                detto = Instant::now();
                passo(letti as f32 / peso.max(1) as f32);
            }
        }
        let conto: String = conto.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if letti != peso || impronta != format!("sha256:{conto}") {
            return Err("Il file scaricato è rovinato: riprova.".into());
        }
        file.sync_all().and_then(|_| std::fs::rename(&parte, dove)).map_err(|e| format!("Non riesco a salvare il file: {e}"))
    })();
    if fatto.is_err() {
        let _ = std::fs::remove_file(&parte);
    }
    fatto
}
