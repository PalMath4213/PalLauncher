//! La finestra: mostra lo stato del nucleo e gli passa i comandi.
use crate::catalogo::{self, Sistema, Voce};
use crate::dati::Impostazioni;
use crate::figure::{self, Figura};
use crate::nucleo::{Nucleo, Stato};
use crate::sistema::{self, QUI};
use slint::{ComponentHandle, Global, Image, Model, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Duration;

slint::include_modules!();

const OGNI: Duration = Duration::from_secs(3600); // ricerca di novità a finestra aperta

thread_local!(static UI: RefCell<Option<Rc<Ui>>> = const { RefCell::new(None) });

fn dopo(f: impl FnOnce(&Rc<Ui>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = UI.with_borrow(Clone::clone) {
            f(&ui);
        }
    });
}

/// Quale immagine, e quanto grande: (app, file, larghezza, altezza, raggio, riempi).
type Chiave = (String, String, u32, u32, u32, bool);

pub struct Ui {
    pub finestra: Finestra,
    nucleo: Arc<Nucleo>,
    figure: RefCell<HashMap<Chiave, Image>>,
    chieste: RefCell<HashSet<Chiave>>,
    pittore: Sender<(Voce, Chiave)>,
    app: Rc<VecModel<App>>,
    installate: Rc<VecModel<App>>,
    anteprime: Rc<VecModel<Image>>,
    pacchi: Rc<VecModel<Pacco>>,
    aperta: RefCell<String>,
    tinta: Cell<f32>,
    scala: Cell<f32>,
}

pub fn apri() -> Result<Rc<Ui>, slint::PlatformError> {
    #[cfg(not(target_os = "android"))]
    {
        slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
        let _ = slint::set_xdg_app_id(sistema::ID);
    }
    let finestra = Finestra::new()?;
    // tanti avvisi ravvicinati = un solo ridisegno
    let in_arrivo = Arc::new(AtomicBool::new(false));
    let nucleo = Nucleo::nuovo(move || {
        if !in_arrivo.swap(true, Relaxed) {
            let in_arrivo = in_arrivo.clone();
            dopo(move |ui| {
                in_arrivo.store(false, Relaxed);
                ui.mostra();
            });
        }
    });
    let (pittore, coda) = channel::<(Voce, Chiave)>();
    std::thread::spawn(move || {
        for (v, k) in coda {
            let fatta: Option<Figura> = catalogo::immagine(&v, &k.1).and_then(|b| figure::prepara(&b, k.2, k.3, k.4 as f32, k.5));
            dopo(move |ui| {
                match fatta {
                    Some(f) => {
                        ui.figure.borrow_mut().insert(k, Image::from_rgba8(f));
                    }
                    None => {
                        ui.chieste.borrow_mut().remove(&k); // riproverà alla prossima ricerca
                        return;
                    }
                }
                ui.mostra();
            });
        }
    });
    let ui = Rc::new(Ui {
        finestra, nucleo, pittore, figure: RefCell::default(), chieste: RefCell::default(), app: Rc::default(), installate: Rc::default(),
        anteprime: Rc::default(), pacchi: Rc::default(), aperta: RefCell::default(), tinta: Cell::default(), scala: Cell::new(1.0),
    });
    UI.set(Some(ui.clone()));
    ui.collega();
    ui.colora(Impostazioni::carica().tinta);
    ui.finestra.show()?;
    ui.mostra();
    crate::me::funziona();
    ui.nucleo.cerca(false);
    let orologio = Box::leak(Box::new(slint::Timer::default()));
    orologio.start(slint::TimerMode::Repeated, OGNI, || {
        if let Some(ui) = UI.with_borrow(Clone::clone) {
            ui.nucleo.cerca(false);
        }
    });
    Ok(ui)
}

/// Android: il launcher torna davanti.
#[cfg(target_os = "android")]
pub fn di_nuovo_davanti() {
    dopo(|ui| ui.nucleo.cerca(false));
}

fn peso(b: u64) -> String {
    if b >= 1_000_000 { format!("{} MB", (b + 500_000) / 1_000_000) } else { format!("{} kB", b.div_ceil(1000)) }
}

fn metti<T: Clone + PartialEq + 'static>(m: &VecModel<T>, nuovi: Vec<T>) {
    if m.row_count() != nuovi.len() {
        return m.set_vec(nuovi);
    }
    for (i, n) in nuovi.into_iter().enumerate() {
        if m.row_data(i).as_ref() != Some(&n) {
            m.set_row_data(i, n);
        }
    }
}

fn condizione(s: &Stato, v: &Voce) -> Condizione {
    if s.lavori.contains_key(&v.repo) {
        Condizione::AlLavoro
    } else if s.aperte.contains(&v.repo) {
        Condizione::Aperta
    } else if s.installate.contains_key(&v.repo) {
        if s.nuova(v).is_some() { Condizione::DaAggiornare } else { Condizione::Installata }
    } else if sistema::scegli(v).is_some() {
        Condizione::Scaricabile
    } else if !v.scheda.web.is_empty() {
        Condizione::Web // solo dove non c'è un pacchetto con la sua finestra
    } else if v.uscite.is_empty() && s.catalogo.quando == 0 {
        Condizione::Sconosciuta // mai arrivati a GitHub
    } else {
        Condizione::Manca
    }
}

/// I sistemi per cui c'è davvero un file.
fn sistemi(v: &Voce) -> String {
    let mut n: Vec<&str> = vec![];
    for p in v.scheda.pacchetti.iter().filter(|p| v.allegato(p).is_some()) {
        if !n.contains(&sistema::nome(p.sistema)) {
            n.push(sistema::nome(p.sistema));
        }
    }
    n.join(", ")
}

impl Ui {
    fn collega(self: &Rc<Self>) {
        let f = &self.finestra;
        f.set_versione(env!("CARGO_PKG_VERSION").into());
        f.set_app(self.app.clone().into());
        f.set_installate(self.installate.clone().into());
        f.set_anteprime(self.anteprime.clone().into());
        f.set_pacchi(self.pacchi.clone().into());
        let me = || {
            let d = Rc::downgrade(self);
            move || d.upgrade().unwrap()
        };
        let u = me();
        f.on_cambiato(move || u().mostra());
        let u = me();
        f.on_mostra(move |id| {
            let u = u();
            u.aperta.replace(id.into());
            u.nucleo.cambia(|s| s.salvato.clear());
            u.mostra();
        });
        let u = me();
        f.on_guarda(move |_| u().mostra());
        let u = me();
        f.on_misura(move || u().mostra());
        let u = me();
        f.on_tinta(move |t| u().colora(t));
        let u = me();
        f.on_salva_tinta(move || Impostazioni { tinta: u().tinta.get() }.salva());
        let u = me();
        f.on_salva(move |n| {
            let u = u();
            let id = u.aperta.borrow().clone();
            u.nucleo.cambia(|s| s.salvato.clear());
            u.nucleo.salva(&id, n as usize);
        });
        let u = me();
        f.on_fai(move |cosa, id| u().fai(&cosa, &id));
    }

    fn fai(&self, cosa: &str, id: &str) {
        let n = &self.nucleo;
        match cosa {
            "cerca" => n.cerca(true),
            "entra" => crate::accesso::entra(n),
            "entra-annulla" => crate::accesso::annulla(n),
            "esci" => crate::accesso::esci(n),
            "apri-github" => {
                if let Err(e) = sistema::apri_web(crate::accesso::PAGINA) {
                    n.cambia(|s| s.codice_errore = e);
                }
            }
            "annulla" => n.annulla(id),
            "disinstalla" => n.disinstalla(id),
            "apri" => n.apri(id),
            "aggiorna-apri" => n.installa(id, true),
            #[cfg(target_os = "android")]
            "riparti" => n.installa_me(),
            #[cfg(not(target_os = "android"))]
            "riparti" => {
                let _ = slint::quit_event_loop();
                crate::me::riparti();
            }
            _ => {
                let c = {
                    let s = n.stato.lock().unwrap();
                    s.voce(id).map(|v| condizione(&s, &v))
                };
                match c {
                    Some(Condizione::Installata | Condizione::Web) => n.apri(id),
                    Some(Condizione::Scaricabile | Condizione::DaAggiornare) => n.installa(id, false),
                    _ => {}
                }
            }
        }
    }

    fn colora(&self, tinta: f32) {
        self.tinta.set(tinta);
        let t = Tema::get(&self.finestra);
        t.set_tinta(tinta);
        let c = t.get_colore();
        let luce = 0.299 * c.red() as f32 + 0.587 * c.green() as f32 + 0.114 * c.blue() as f32;
        t.set_scritta_scura(luce > 135.0);
    }

    /// L'immagine se è pronta; altrimenti la mette in lavorazione e per ora ne dà una vuota.
    fn figura(&self, v: &Voce, nome: &str, (l, a): (f32, f32), raggio: f32, riempi: bool) -> Image {
        let s = self.scala.get();
        let px = |n: f32| (n * s).round() as u32;
        let k = (v.repo.clone(), nome.to_string(), px(l), px(a), px(raggio), riempi);
        if let Some(i) = self.figure.borrow().get(&k) {
            return i.clone();
        }
        if !nome.is_empty() && self.chieste.borrow_mut().insert(k.clone()) {
            let _ = self.pittore.send((v.clone(), k));
        }
        Image::default()
    }

    /// Riscrive nella finestra quello che è cambiato.
    pub fn mostra(&self) {
        let f = &self.finestra;
        let scala = f.window().scale_factor();
        if scala != self.scala.replace(scala) {
            self.figure.borrow_mut().clear();
            self.chieste.borrow_mut().clear();
        }
        let s = self.nucleo.stato.lock().unwrap();
        let app: Vec<(Condizione, &Voce)> = s.catalogo.voci.iter().map(|v| (condizione(&s, v), v)).collect();
        let in_app = |(c, v): &(Condizione, &Voce)| App {
            id: (&v.repo).into(),
            nome: (&v.scheda.nome).into(),
            breve: (&v.scheda.breve).into(),
            gioco: v.gioco(),
            logo: Image::default(),
            logo_piccolo: self.figura(v, &v.scheda.logo, (44.0, 44.0), 10.0, true),
            copertina: self.figura(v, v.scheda.immagini.first().map_or("", |i| i), (self.finestra.get_copertina_l(), self.finestra.get_copertina_a()), 9.0, true),
            condizione: *c,
            etichetta: match c {
                Condizione::Scaricabile => "Da scaricare".into(),
                Condizione::Installata => "Installata".into(),
                Condizione::DaAggiornare => "Aggiornamento disponibile".into(),
                Condizione::AlLavoro => s.lavori.get(&v.repo).map_or("", |l| l.testo).into(),
                Condizione::Aperta => "Aperta".into(),
                Condizione::Web => "Si apre nel browser".into(),
                Condizione::Sconosciuta => "Serve internet".into(),
                Condizione::Manca => format!("Non disponibile per {}", sistema::nome(QUI)).into(),
            },
        };
        let (pagina, filtro) = (f.get_pagina(), f.get_filtro());
        let cercato = f.get_cercato().trim().to_lowercase();
        let ci_sta = |(c, v): &&(Condizione, &Voce)| {
            // in libreria quello che si può aprire subito: anche i giochi nel browser
            (pagina != 1 || *c == Condizione::Web || s.installate.contains_key(&v.repo))
                && (filtro == 0 || (filtro == 1) == v.gioco())
                && (cercato.is_empty() || format!("{} {}", v.scheda.nome, v.scheda.breve).to_lowercase().contains(&cercato))
        };
        metti(&self.app, app.iter().filter(ci_sta).map(in_app).collect());
        metti(&self.installate, app.iter().filter(|(_, v)| s.installate.contains_key(&v.repo)).map(in_app).collect());
        f.set_vuoto(if !cercato.is_empty() || filtro != 0 { "Non c'è niente con questo nome o filtro." } else if pagina == 1 { "Non hai ancora installato niente." } else { "Non c'è ancora niente." }.into());
        f.set_avviso((&s.avviso).into());
        f.set_pronto((&s.pronto).into());
        f.set_pronto_frase(if s.io_lavoro.is_empty() { format!("La versione {} del launcher è pronta", s.pronto) } else { s.io_lavoro.clone() }.into());
        f.set_accesso_possibile(crate::accesso::possibile());
        f.set_accesso(crate::accesso::nome().into());
        f.set_dentro(crate::accesso::permesso().is_some());
        f.set_codice((&s.codice).into());
        f.set_codice_errore((&s.codice_errore).into());
        f.set_android(QUI == Sistema::Android);
        f.set_pronto_tasto(if QUI == Sistema::Android { "Installa" } else { "Riavvia" }.into());
        f.set_salvato((&s.salvato).into());
        f.set_cerco(s.cerco);
        if let Some((c, v)) = app.iter().find(|(_, v)| v.repo == *self.aperta.borrow()) {
            self.mostra_app(&s, *c, v);
        }
    }

    fn mostra_app(&self, s: &Stato, c: Condizione, v: &Voce) {
        let f = &self.finestra;
        let scelto = sistema::scegli(v);
        let mia = s.installate.get(&v.repo);
        let nuova = s.nuova(v);
        let mut info = vec![if v.gioco() { "Gioco" } else { "App" }.to_string()];
        match (mia, &nuova) {
            (Some(i), Some(n)) => info.push(format!("hai la {}, è uscita la {n}", i.versione)),
            (Some(i), None) if !i.versione.is_empty() => info.push(format!("versione {}", i.versione)),
            (None, _) if c == Condizione::Web => info.push("si apre nel browser, sempre aggiornato".into()),
            (None, _) => info.extend(v.ultima().map(|u| format!("versione {}", u.versione()))),
            _ => {}
        }
        if let Some((_, a)) = scelto.filter(|_| mia.is_none() || nuova.is_some()) {
            info.push(peso(a.size));
        }
        let lavoro = s.lavori.get(&v.repo);
        f.set_qui(Dettaglio {
            id: (&v.repo).into(),
            nome: (&v.scheda.nome).into(),
            descrizione: (&v.scheda.descrizione).into(),
            info: info.join("  ·  ").into(),
            logo: self.figura(v, &v.scheda.logo, (96.0, 96.0), 20.0, true),
            condizione: c,
            principale: match c {
                Condizione::Scaricabile => "Scarica",
                Condizione::DaAggiornare => "Aggiorna",
                Condizione::Aperta => "Aperta",
                Condizione::Installata | Condizione::Web => if v.gioco() { "Gioca" } else { "Apri" },
                _ => "",
            }.into(),
            seconda: if c == Condizione::DaAggiornare { if v.gioco() { "Gioca" } else { "Apri" } } else { "" }.into(),
            togliere: mia.is_some() && c != Condizione::Aperta,
            lavoro: lavoro.map(|l| match l.parte {
                Some(p) => format!("{} {}%", l.testo, (p * 100.0) as u32),
                None => format!("{}…", l.testo),
            }).unwrap_or_default().into(),
            parte: lavoro.and_then(|l| l.parte).unwrap_or(-1.0),
            annullabile: lavoro.is_some_and(|l| l.ferma.is_some()),
            errore: s.errori.get(&v.repo).map(SharedString::from).unwrap_or_default(),
            nota: match c {
                Condizione::Manca => match sistemi(v) {
                    per if per.is_empty() => format!("Non disponibile per {}: non è ancora uscita.", sistema::nome(QUI)),
                    per => format!("Non disponibile per {}. C'è per {per}.", sistema::nome(QUI)),
                },
                Condizione::Sconosciuta => "Per scaricarla serve internet. Quando torna, premi «Cerca novità» nel Negozio.".into(),
                _ => String::new(),
            }.into(),
        });
        let anteprime = v.scheda.immagini.iter().take(4).map(|i| self.figura(v, i, (136.0, 76.0), 8.0, true)).collect();
        metti(&self.anteprime, anteprime);
        let mostrata = v.scheda.immagini.get(f.get_scelta().max(0) as usize).map_or("", |i| i);
        self.libera(v);
        f.set_schermata(self.figura(v, mostrata, (f.get_foto_l(), f.get_foto_a()), 14.0, false));
        // tutti i file tranne quello che il pulsante grande installa già
        let pacchi = v.scheda.pacchetti.iter().enumerate().filter(|(_, p)| !p.launcher && scelto.is_none_or(|(q, _)| (q.sistema, q.forma) != (p.sistema, p.forma)) && p.sistema != Sistema::Altro);
        metti(&self.pacchi, pacchi.filter_map(|(n, p)| {
            let a = v.allegato(p)?;
            Some(Pacco { posto: n as i32, sistema: sistema::nome(p.sistema).into(), forma: sistema::descrivi(p.forma).into(), peso: peso(a.size).into() })
        }).collect());
    }

    /// Le schermate grandi pesano: si tengono solo quelle dell'app aperta, alla misura di adesso.
    fn libera(&self, v: &Voce) {
        let l = (self.finestra.get_foto_l() * self.scala.get()).round() as u32;
        let c = (self.finestra.get_copertina_l() * self.scala.get()).round() as u32;
        let piccole = [c, (44.0 * self.scala.get()).round() as u32, (96.0 * self.scala.get()).round() as u32, (136.0 * self.scala.get()).round() as u32];
        let via = |k: &Chiave| if k.5 { !piccole.contains(&k.2) } else { k.0 != v.repo || k.2 != l };
        self.figure.borrow_mut().retain(|k, _| !via(k));
        self.chieste.borrow_mut().retain(|k| !via(k));
    }
}
