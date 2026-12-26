//! Lo stato del launcher e i lavori in corso. La finestra legge da qui e ridisegna quando `avvisa` la chiama.
use crate::catalogo::{self, piu_nuova, Catalogo, Voce};
use crate::dati::{self, Installata};
use crate::{me, rete, sistema};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Lavoro {
    pub testo: &'static str,
    pub parte: Option<f32>, // niente = non si sa quanto manca
    pub ferma: Option<Arc<AtomicBool>>,
}

#[derive(Default)]
pub struct Stato {
    pub catalogo: Catalogo,
    pub installate: HashMap<String, Installata>,
    pub di_sistema: HashSet<String>,
    pub lavori: HashMap<String, Lavoro>,
    pub aperte: HashSet<String>,
    pub errori: HashMap<String, String>,
    pub avviso: String, // errore del catalogo
    pub codice: String, // da scrivere su GitHub per accedere
    pub codice_errore: String,
    pub salvato: String, // ultimo file messo nei download
    pub cerco: bool,
    pub io_lavoro: String, // cosa sta facendo con la versione nuova del launcher (Android)
    pub pronto: String, // versione del launcher già installata, da riavviare
}

pub struct Nucleo {
    pub stato: Mutex<Stato>,
    avvisa: Box<dyn Fn() + Send + Sync>,
}

impl Stato {
    pub fn voce(&self, repo: &str) -> Option<Voce> {
        self.catalogo.voci.iter().find(|v| v.repo == repo).cloned()
    }

    /// Il numero della versione nuova, se quella installata è più vecchia.
    pub fn nuova(&self, v: &Voce) -> Option<String> {
        let mia = &self.installate.get(&v.repo)?.versione;
        let ultima = v.ultima()?.versione();
        (piu_nuova(ultima, mia) && sistema::scegli(v).is_some()).then(|| ultima.to_string())
    }
}

impl Nucleo {
    pub fn nuovo(avvisa: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        let stato = Stato { catalogo: Catalogo::carica(), ..Default::default() };
        Arc::new(Nucleo { stato: Mutex::new(stato), avvisa: Box::new(avvisa) })
    }

    pub fn cambia<R>(&self, f: impl FnOnce(&mut Stato) -> R) -> R {
        let r = f(&mut self.stato.lock().unwrap());
        (self.avvisa)();
        r
    }

    fn dietro(self: &Arc<Self>, f: impl FnOnce(Arc<Self>) + Send + 'static) {
        let me = self.clone();
        std::thread::spawn(move || f(me));
    }

    // --- catalogo ---

    /// Cerca novità su GitHub. Senza `subito` non lo fa se l'ha appena fatto: le richieste sono limitate.
    pub fn cerca(self: &Arc<Self>, subito: bool) {
        let gia = self.cambia(|s| std::mem::replace(&mut s.cerco, true));
        if gia {
            return;
        }
        self.dietro(move |me| {
            me.controlla_installate();
            #[cfg(target_os = "android")]
            let subito = subito || crate::android::avvisata();
            let vecchio = me.stato.lock().unwrap().catalogo.clone();
            let eta = catalogo::adesso().saturating_sub(vecchio.quando);
            if eta > if subito { 20 } else { 600 } || vecchio.interne != catalogo::interne() {
                match Catalogo::aggiorna(&vecchio) {
                    Ok(c) => {
                        me.cambia(|s| (s.catalogo, s.avviso) = (c, String::new()));
                        me.controlla_installate();
                    }
                    Err(e) => me.cambia(|s| s.avviso = e),
                }
            }
            me.cambia(|s| s.cerco = false);
            me.aggiorna_me();
        });
    }

    /// Guarda che cosa c'è davvero sul PC: un'app può essere stata messa o tolta senza il launcher.
    pub fn controlla_installate(&self) {
        let voci = self.stato.lock().unwrap().catalogo.voci.clone();
        let segnate = dati::installate();
        let presenti = sistema::flatpak_presenti();
        let (mut ci_sono, mut di_sistema) = (HashMap::new(), HashSet::new());
        for v in &voci {
            let segnata = segnate.get(&v.repo);
            let trovati: Vec<bool> = presenti.iter().filter(|(id, _)| !id.is_empty() && *id == v.scheda.flatpak).map(|p| p.1).collect();
            if !trovati.is_empty() {
                let (commit, data) = sistema::flatpak_dettagli(&v.scheda.flatpak).unwrap_or_default();
                let versione = segnata.filter(|s| s.file.is_none() && !commit.is_empty() && s.commit == commit).map(|s| s.versione.clone())
                    .unwrap_or_else(|| sistema::versione_da_data(v, &data));
                ci_sono.insert(v.repo.clone(), Installata { versione, file: None, commit });
                if trovati.iter().all(|s| *s) {
                    di_sistema.insert(v.repo.clone());
                }
            } else if let Some(i) = sistema::da_installer(v) {
                ci_sono.insert(v.repo.clone(), i);
            } else if let Some(s) = segnata.filter(|s| s.file.as_ref().is_some_and(|f| f.exists())) {
                ci_sono.insert(v.repo.clone(), s.clone());
            }
        }
        #[cfg(target_os = "android")]
        {
            let indirizzo = |repo: &str| rete::api(&format!("repos/{}/{repo}/releases?per_page=5", rete::PROFILO));
            let mut elenco: Vec<_> = voci.iter().filter(|v| ci_sono.contains_key(&v.repo))
                .map(|v| serde_json::json!({"nome": v.scheda.nome, "pacchetto": v.scheda.android, "indirizzo": indirizzo(&v.repo)})).collect();
            let chiedi = !elenco.is_empty();
            elenco.push(serde_json::json!({"nome": "PalLauncher", "pacchetto": crate::android::ID, "indirizzo": indirizzo(catalogo::IO)}));
            crate::android::controlla(&serde_json::Value::from(elenco).to_string(), chiedi);
        }
        self.cambia(|s| (s.installate, s.di_sistema) = (ci_sono, di_sistema));
    }

    // --- app ---

    fn inizia(&self, repo: &str, l: Lavoro) -> bool {
        self.cambia(|s| {
            if s.lavori.contains_key(repo) {
                return false;
            }
            s.errori.remove(repo);
            s.lavori.insert(repo.into(), l);
            true
        })
    }

    fn finisci(&self, repo: &str, esito: Result<(), String>) {
        self.cambia(|s| {
            s.lavori.remove(repo);
            if let Err(e) = esito {
                if e != rete::ANNULLATO {
                    s.errori.insert(repo.into(), e);
                }
            }
        });
    }

    pub fn annulla(&self, repo: &str) {
        if let Some(f) = self.stato.lock().unwrap().lavori.get(repo).and_then(|l| l.ferma.as_ref()) {
            f.store(true, Relaxed);
        }
    }

    fn passo(&self, repo: &str, parte: f32) {
        self.cambia(|s| {
            if let Some(l) = s.lavori.get_mut(repo) {
                l.parte = Some(parte);
            }
        });
    }

    /// Scarica e installa, o aggiorna. Poi la apre, se richiesto.
    pub fn installa(self: &Arc<Self>, repo: &str, poi_apri: bool) {
        let ferma = Arc::new(AtomicBool::new(false));
        if !self.inizia(repo, Lavoro { testo: "Scarico", parte: Some(0.0), ferma: Some(ferma.clone()) }) {
            return;
        }
        let repo = repo.to_string();
        self.dietro(move |me| {
            let fatto = (|| {
                let (voce, di_sistema) = {
                    let s = me.stato.lock().unwrap();
                    (s.voce(&repo).ok_or("Non è più nel catalogo.")?, s.di_sistema.contains(&repo))
                };
                let (p, a) = sistema::scegli(&voce).ok_or("Non c'è un file per questo dispositivo.")?;
                let file = dati::cache().join("scaricati").join(&a.name);
                rete::scarica(&a.browser_download_url, a.digest.as_deref().unwrap_or(""), a.size, &file, &ferma, |x| me.passo(&repo, x))?;
                me.cambia(|s| s.lavori.insert(repo.clone(), Lavoro { testo: "Installo", parte: None, ferma: None }));
                let i = sistema::installa(&voce, p, &file, di_sistema)?;
                dati::cambia_installate(|t| {
                    t.insert(repo.clone(), i);
                });
                me.controlla_installate();
                Ok(())
            })();
            let bene = fatto.is_ok();
            me.finisci(&repo, fatto);
            if bene && poi_apri {
                me.apri(&repo);
            }
        });
    }

    pub fn disinstalla(self: &Arc<Self>, repo: &str) {
        if !self.inizia(repo, Lavoro { testo: "Disinstallo", parte: None, ferma: None }) {
            return;
        }
        let repo = repo.to_string();
        self.dietro(move |me| {
            let (voce, i, di_sistema) = {
                let s = me.stato.lock().unwrap();
                (s.voce(&repo), s.installate.get(&repo).cloned(), s.di_sistema.contains(&repo))
            };
            let fatto = match (voce, i) {
                (Some(v), Some(i)) => sistema::togli(&v, &i, di_sistema),
                _ => Ok(()),
            };
            if fatto.is_ok() {
                dati::cambia_installate(|t| {
                    t.remove(&repo);
                });
            }
            me.controlla_installate();
            me.finisci(&repo, fatto);
        });
    }

    pub fn apri(self: &Arc<Self>, repo: &str) {
        let (voce, i) = {
            let s = self.stato.lock().unwrap();
            (s.voce(repo), s.installate.get(repo).cloned())
        };
        let Some(voce) = voce else { return };
        let repo = repo.to_string();
        self.cambia(|s| s.errori.remove(&repo));
        let web = i.is_none();
        if web && voce.scheda.web.is_empty() || !web && !self.cambia(|s| s.aperte.insert(repo.clone())) {
            return;
        }
        self.dietro(move |me| {
            let fatto = match i {
                Some(i) => sistema::esegui(&voce, &i),
                None => sistema::apri_web(&voce.scheda.web),
            };
            me.cambia(|s| {
                s.aperte.remove(&repo);
                if let Err(e) = fatto {
                    s.errori.insert(repo, e);
                }
            });
        });
    }

    /// Mette nei download il file per un altro sistema (`n` è il posto nell'elenco della scheda).
    pub fn salva(self: &Arc<Self>, repo: &str, n: usize) {
        let ferma = Arc::new(AtomicBool::new(false));
        if !self.inizia(repo, Lavoro { testo: "Scarico", parte: Some(0.0), ferma: Some(ferma.clone()) }) {
            return;
        }
        let repo = repo.to_string();
        self.dietro(move |me| {
            let fatto = (|| {
                #[cfg(target_os = "android")] // lo scarica il browser, che lo mette nei download
                {
                    let voce = me.stato.lock().unwrap().voce(&repo).ok_or("Non è più nel catalogo.")?;
                    let a = voce.scheda.pacchetti.get(n).and_then(|p| voce.allegato(p)).ok_or("Questo file non c'è più.")?;
                    return if rete::fidato(&a.browser_download_url) { sistema::apri_web(&a.browser_download_url) } else { Err("Indirizzo non valido.".into()) };
                }
                #[allow(unreachable_code)]
                let voce = me.stato.lock().unwrap().voce(&repo).ok_or("Non è più nel catalogo.")?;
                let a = voce.scheda.pacchetti.get(n).and_then(|p| voce.allegato(p)).ok_or("Questo file non c'è più.")?;
                let dove = sistema::nei_download(&a.name);
                rete::scarica(&a.browser_download_url, a.digest.as_deref().unwrap_or(""), a.size, &dove, &ferma, |x| me.passo(&repo, x))?;
                me.cambia(|s| s.salvato = dove.display().to_string());
                Ok(())
            })();
            me.finisci(&repo, fatto);
        });
    }

    // --- il launcher ---

    /// Se c'è una versione nuova del launcher la installa: parte al prossimo avvio.
    fn aggiorna_me(&self) {
        let (uscita, pronto) = {
            let s = self.stato.lock().unwrap();
            (s.catalogo.io.first().cloned(), s.pronto.clone())
        };
        let Some(u) = uscita.filter(|u| piu_nuova(u.versione(), env!("CARGO_PKG_VERSION")) && u.versione() != pronto) else { return };
        let Some(a) = u.assets.iter().find(|a| a.name == me::file(u.versione())) else { return };
        if sistema::QUI == crate::catalogo::Sistema::Android {
            return self.cambia(|s| s.pronto = u.versione().to_string()); // si installa quando lo chiede la persona
        }
        let file = dati::cache().join("scaricati").join(&a.name);
        let mai = AtomicBool::new(false);
        let fatto = rete::scarica(&a.browser_download_url, a.digest.as_deref().unwrap_or(""), a.size, &file, &mai, |_| ())
            .and_then(|_| me::aggiorna(&file, u.versione()));
        match fatto {
            Ok(()) => self.cambia(|s| s.pronto = u.versione().to_string()),
            Err(e) => eprintln!("aggiornamento del launcher: {e}"), // ci riprova la prossima volta
        }
    }

    /// Android: scarica e installa la versione nuova del launcher. Se riesce, Android lo chiude.
    #[cfg(target_os = "android")]
    pub fn installa_me(self: &Arc<Self>) {
        if !self.stato.lock().unwrap().io_lavoro.is_empty() {
            return;
        }
        self.cambia(|s| s.io_lavoro = "Scarico la versione nuova…".into());
        self.dietro(|me| {
            let fatto = (|| {
                let u = me.stato.lock().unwrap().catalogo.io.first().cloned().ok_or("Non c'è più.")?;
                let a = u.assets.iter().find(|a| a.name == me::file(u.versione())).ok_or("Non c'è più.")?;
                let file = dati::cache().join("scaricati").join(&a.name);
                let mai = AtomicBool::new(false);
                rete::scarica(&a.browser_download_url, a.digest.as_deref().unwrap_or(""), a.size, &file, &mai, |x| {
                    me.cambia(|s| s.io_lavoro = format!("Scarico la versione nuova: {}%", (x * 100.0) as u32))
                })?;
                me.cambia(|s| s.io_lavoro = "Installo: il launcher si chiude, poi riaprilo".into());
                let fatto = crate::android::installa(&file, crate::android::ID);
                let _ = std::fs::remove_file(&file);
                fatto
            })();
            if let Err(e) = fatto {
                me.cambia(|s| {
                    s.io_lavoro.clear();
                    if e != rete::ANNULLATO {
                        s.avviso = e;
                    }
                });
            }
        });
    }
}
