//! Quello che cambia da un sistema all'altro: scegliere il pacchetto, installare, aprire, togliere.
//!
//! Dentro il Flatpak i comandi passano al sistema vero con `flatpak-spawn --host`, altrimenti il
//! launcher non potrebbe installare né aprire altre app.
use crate::catalogo::{Allegato, Forma, Pacchetto, Sistema, Voce};
use crate::dati::{self, Installata};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

pub const QUI: Sistema = if cfg!(target_os = "windows") {
    Sistema::Windows
} else if cfg!(target_os = "android") {
    Sistema::Android
} else {
    Sistema::Linux
};

pub fn nome(s: Sistema) -> &'static str {
    match s {
        Sistema::Linux => "Linux",
        Sistema::Windows => "Windows",
        Sistema::Android => "Android",
        Sistema::Altro => "altri sistemi",
    }
}

pub fn descrivi(f: Forma) -> &'static str {
    match f {
        Forma::Flatpak => "Flatpak, per tutte le distribuzioni",
        Forma::Appimage => "AppImage, senza installazione",
        Forma::Deb => "deb, per Debian, Ubuntu e Mint",
        Forma::Installer => "programma di installazione",
        Forma::Exe => "exe, senza installazione",
        Forma::Zip => "zip da estrarre",
        Forma::Apk => "apk",
        Forma::Altro => "file",
    }
}

pub fn in_flatpak() -> bool {
    static F: OnceLock<bool> = OnceLock::new();
    *F.get_or_init(|| cfg!(target_os = "linux") && Path::new("/.flatpak-info").exists())
}

fn comando(programma: &str) -> Command {
    let mut c = if in_flatpak() {
        let mut c = Command::new("flatpak-spawn");
        c.args(["--host", "--env=LC_ALL=C.UTF-8", programma]);
        c
    } else {
        Command::new(programma)
    };
    c.stdin(Stdio::null());
    c
}

fn flatpak(argomenti: &[&str]) -> std::io::Result<Output> {
    comando("flatpak").args(argomenti).env("LC_ALL", "C.UTF-8").output()
}

pub fn ha_flatpak() -> bool {
    static F: OnceLock<bool> = OnceLock::new();
    *F.get_or_init(|| QUI == Sistema::Linux && flatpak(&["--version"]).is_ok_and(|o| o.status.success()))
}

/// Le forme che il launcher sa installare da solo qui, dalla preferita.
fn forme() -> &'static [Forma] {
    match QUI {
        Sistema::Linux if ha_flatpak() => &[Forma::Flatpak, Forma::Appimage],
        Sistema::Linux => &[Forma::Appimage],
        Sistema::Windows => &[Forma::Installer, Forma::Exe, Forma::Zip],
        Sistema::Android => &[Forma::Apk],
        _ => &[],
    }
}

/// La scheda dice tutto quello che serve per installare questo pacchetto?
fn completo(v: &Voce, p: &Pacchetto) -> bool {
    match p.forma {
        Forma::Flatpak => !v.scheda.flatpak.is_empty(),
        Forma::Installer => !p.chiave.is_empty(),
        Forma::Apk => !v.scheda.android.is_empty(),
        Forma::Zip => !p.programma.is_empty(),
        _ => true,
    }
}

pub fn scegli(v: &Voce) -> Option<(&Pacchetto, &Allegato)> {
    forme().iter().find_map(|f| {
        let adatti = || v.scheda.pacchetti.iter().filter(|p| p.sistema == QUI && p.forma == *f && completo(v, p));
        // prima l'edizione per il launcher; una release che non ce l'ha usa quella normale
        adatti().filter(|p| p.launcher).chain(adatti().filter(|p| !p.launcher)).find_map(|p| Some((p, v.allegato(p)?)))
    })
}

// --- Flatpak --------------------------------------------------------------------------------

/// I Flatpak presenti: identificativo e se è di tutto il sistema.
pub fn flatpak_presenti() -> Vec<(String, bool)> {
    if !ha_flatpak() {
        return vec![];
    }
    let testo = flatpak(&["list", "--app", "--columns=application,installation"]).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    testo.lines().filter_map(|l| l.split_once('\t')).map(|(id, dove)| (id.trim().to_string(), dove.trim() != "user")).collect()
}

/// Commit e data di un Flatpak installato.
pub fn flatpak_dettagli(id: &str) -> Option<(String, String)> {
    let testo = String::from_utf8(flatpak(&["info", id]).ok()?.stdout).ok()?;
    let campo = |n: &str| testo.lines().find_map(|l| l.trim().strip_prefix(n)).map(|v| v.trim().to_string());
    Some((campo("Commit:")?, campo("Date:")?))
}

/// Per un Flatpak messo da qualcun altro: ogni versione si costruisce dopo la pubblicazione della
/// precedente, quindi è la prima pubblicata dopo la sua data.
pub fn versione_da_data(v: &Voce, data: &str) -> String {
    let pulita = |d: &str| d.replace(' ', "T").chars().take(19).collect::<String>();
    let data = pulita(data);
    let dopo = v.uscite.iter().rev().find(|u| u.published_at.as_deref().is_some_and(|p| pulita(p) >= data));
    dopo.or(v.ultima()).map(|u| u.versione().to_string()).unwrap_or_default()
}

fn ultima_riga(o: &Output) -> String {
    let t = String::from_utf8_lossy(&o.stderr);
    t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("errore sconosciuto").trim().to_string()
}

pub fn installa_flatpak(file: &Path, sistema: bool) -> Result<(), String> {
    let dove = if sistema { "--system" } else { "--user" };
    let f = file.to_string_lossy();
    let o = flatpak(&["install", dove, "--noninteractive", "--or-update", "--bundle", &f]).map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(format!("Flatpak non riesce a installarla: {}", ultima_riga(&o))) }
}

// --- installare, aprire, togliere ---------------------------------------------------------------

/// Mette al suo posto il file scaricato.
pub fn installa(v: &Voce, p: &Pacchetto, file: &Path, sistema: bool) -> Result<Installata, String> {
    let versione = v.ultima().map(|u| u.versione().to_string()).unwrap_or_default();
    match p.forma {
        Forma::Flatpak => {
            let fatto = installa_flatpak(file, sistema);
            let _ = std::fs::remove_file(file);
            fatto?;
            let commit = flatpak_dettagli(&v.scheda.flatpak).map(|d| d.0).unwrap_or_default();
            Ok(Installata { versione, file: None, commit })
        }
        Forma::Installer => {
            // installer NSIS: /S = senza domande
            let esito = Command::new(file).arg("/S").status();
            let _ = std::fs::remove_file(file);
            if !esito.map_err(|e| format!("Non riesco ad avviare l'installazione: {e}"))?.success() {
                return Err("L'installazione non è riuscita. Se l'app è aperta, chiudila e riprova.".into());
            }
            registrata(&p.chiave).ok_or("L'installazione non è riuscita.".into())
        }
        Forma::Zip => {
            let cartella = dati::cartella().join("app").join(&v.repo);
            let nuova = cartella.join(&versione);
            let fatto = estrai(file, &nuova);
            let _ = std::fs::remove_file(file);
            let programma = nuova.join(&p.programma);
            if fatto.is_err() || !programma.is_file() {
                let _ = std::fs::remove_dir_all(&nuova);
                return Err(format!("Non riesco a installarla: {}", fatto.err().unwrap_or("nello zip manca il programma".into())));
            }
            svuota(&cartella, &nuova);
            Ok(Installata { versione, file: Some(programma), commit: String::new() })
        }
        Forma::Appimage | Forma::Exe => {
            let cartella = dati::cartella().join("app").join(&v.repo);
            let coda = if p.forma == Forma::Exe { "exe" } else { "AppImage" };
            let programma = cartella.join(format!("{}-{versione}.{coda}", v.repo));
            let fatto = (|| {
                std::fs::create_dir_all(&cartella)?;
                eseguibile(file)?;
                // la cache può stare su un altro disco
                std::fs::rename(file, &programma).or_else(|_| std::fs::copy(file, &programma).and_then(|_| std::fs::remove_file(file)))?;
                svuota(&cartella, &programma);
                Ok::<_, std::io::Error>(())
            })();
            fatto.map_err(|e| format!("Non riesco a installarla: {e}"))?;
            Ok(Installata { versione, file: Some(programma), commit: String::new() })
        }
        #[cfg(target_os = "android")]
        Forma::Apk => {
            let fatto = crate::android::installa(file, &v.scheda.android);
            let _ = std::fs::remove_file(file);
            fatto.map(|_| Installata { versione, file: None, commit: String::new() })
        }
        _ => Err("Questo pacchetto si installa a mano.".into()),
    }
}

/// Toglie le versioni vecchie. Quella ancora aperta su Windows resta fino al prossimo aggiornamento.
fn svuota(cartella: &Path, tieni: &Path) {
    for p in std::fs::read_dir(cartella).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p != tieni) {
        let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    }
}

fn estrai(file: &Path, dove: &Path) -> Result<(), String> {
    let f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for n in 0..z.len() {
        let mut da = z.by_index(n).map_err(|e| e.to_string())?;
        // niente percorsi che escono dalla cartella
        let a = dove.join(da.enclosed_name().ok_or("lo zip contiene un percorso non valido")?);
        let fatto = if da.is_dir() {
            std::fs::create_dir_all(&a)
        } else {
            std::fs::create_dir_all(a.parent().unwrap_or(dove)).and_then(|_| std::io::copy(&mut da, &mut std::fs::File::create(&a)?).map(|_| ()))
        };
        fatto.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Un'app messa dal suo installer, come la segna Windows.
#[cfg(windows)]
fn registrata(chiave: &str) -> Option<Installata> {
    let k = voce_registro(chiave)?;
    let file = PathBuf::from(k.get_value::<String, _>("DisplayIcon").ok()?.trim_matches('"'));
    file.is_file().then(|| Installata { versione: k.get_value("DisplayVersion").unwrap_or_default(), file: Some(file), commit: String::new() })
}

#[cfg(windows)]
fn voce_registro(chiave: &str) -> Option<winreg::RegKey> {
    let base = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    base.open_subkey(format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{chiave}")).ok()
}

#[cfg(not(windows))]
fn registrata(_chiave: &str) -> Option<Installata> {
    None
}

/// L'app messa dal suo installer o da Android, anche senza il launcher.
pub fn da_installer(v: &Voce) -> Option<Installata> {
    #[cfg(target_os = "android")]
    if !v.scheda.android.is_empty() {
        return crate::android::versione(&v.scheda.android).map(|versione| Installata { versione, file: None, commit: String::new() });
    }
    v.scheda.pacchetti.iter().filter(|p| p.sistema == QUI && p.forma == Forma::Installer && !p.chiave.is_empty()).find_map(|p| registrata(&p.chiave))
}

#[cfg(windows)]
fn disinstalla_registrata(v: &Voce) -> Option<Result<(), String>> {
    let p = v.scheda.pacchetti.iter().find(|p| p.forma == Forma::Installer && !p.chiave.is_empty())?;
    let comando: String = voce_registro(&p.chiave)?.get_value("UninstallString").ok()?;
    if let Err(e) = Command::new(comando.trim_matches('"')).arg("/S").status() {
        return Some(Err(format!("Non riesco a toglierla: {e}")));
    }
    // il programma di rimozione lavora in un altro processo: si aspetta che sparisca
    for _ in 0..120 {
        if voce_registro(&p.chiave).is_none() {
            return Some(Ok(()));
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Some(Err("Non riesco a toglierla: se è aperta, chiudila e riprova.".into()))
}

#[cfg(not(any(windows, target_os = "android")))]
fn disinstalla_registrata(_v: &Voce) -> Option<Result<(), String>> {
    None
}

fn eseguibile(_file: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(_file, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(())
}

pub fn togli(v: &Voce, i: &Installata, sistema: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    let _ = (i, sistema);
    #[cfg(target_os = "android")]
    return crate::android::togli(&v.scheda.android);
    #[cfg(not(target_os = "android"))]
    togli_pc(v, i, sistema)
}

#[cfg(not(target_os = "android"))]
fn togli_pc(v: &Voce, i: &Installata, sistema: bool) -> Result<(), String> {
    if let Some(fatto) = disinstalla_registrata(v) {
        return fatto;
    }
    match &i.file {
        Some(f) => {
            let cartella = dati::cartella().join("app").join(&v.repo);
            if f.starts_with(&cartella) && cartella.exists() {
                std::fs::remove_dir_all(&cartella).map_err(|e| format!("Non riesco a toglierla: {e}"))?;
            }
            Ok(())
        }
        None => {
            let dove = if sistema { "--system" } else { "--user" };
            let o = flatpak(&["uninstall", dove, "--noninteractive", &v.scheda.flatpak]).map_err(|e| e.to_string())?;
            if o.status.success() { Ok(()) } else { Err(format!("Flatpak non riesce a toglierla: {}", ultima_riga(&o))) }
        }
    }
}

/// Apre l'app e aspetta che si chiuda. L'app resta aperta anche se si chiude il launcher.
pub fn esegui(v: &Voce, i: &Installata) -> Result<(), String> {
    #[cfg(target_os = "android")]
    let _ = i;
    #[cfg(target_os = "android")]
    return if crate::android::apri(&v.scheda.android) { Ok(()) } else { Err("Android non riesce ad aprirla.".into()) };
    #[cfg(not(target_os = "android"))]
    esegui_pc(v, i)
}

#[cfg(not(target_os = "android"))]
fn esegui_pc(v: &Voce, i: &Installata) -> Result<(), String> {
    let mut c = match &i.file {
        Some(f) => {
            let mut c = comando(&f.to_string_lossy());
            if QUI == Sistema::Linux && !ha_fuse() {
                c = comando("env");
                c.arg("APPIMAGE_EXTRACT_AND_RUN=1").arg(f);
            }
            if let (Sistema::Windows, Some(d)) = (QUI, f.parent()) {
                c.current_dir(d);
            }
            c
        }
        None => {
            let mut c = comando("flatpak");
            c.args(["run", &v.scheda.flatpak]);
            c
        }
    };
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let stato = c.stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|e| format!("Non riesco ad aprirla: {e}"))?;
    match stato.code() {
        Some(0) | None => Ok(()),
        Some(n) => Err(format!("{} si è chiusa con un errore ({n}).", v.scheda.nome)),
    }
}

/// Le AppImage si montano con FUSE; dove manca si estraggono da sole.
#[cfg(not(target_os = "android"))]
fn ha_fuse() -> bool {
    static F: OnceLock<bool> = OnceLock::new();
    *F.get_or_init(|| comando("sh").args(["-c", "command -v fusermount3 || command -v fusermount"]).output().is_ok_and(|o| o.status.success()))
}

pub fn apri_web(url: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if crate::android::web(url) {
        return Ok(());
    }
    let mut c = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new("xdg-open")
    };
    let o = c.arg(url).stdin(Stdio::null()).output();
    if o.is_ok_and(|o| o.status.success()) { Ok(()) } else { Err(format!("Non riesco ad aprire il browser. L'indirizzo è {url}")) }
}

/// Un percorso libero nella cartella dei download.
pub fn nei_download(nome: &str) -> PathBuf {
    let d = dirs::download_dir().or_else(|| Some(dirs::home_dir()?.join("Downloads"))).unwrap_or_else(std::env::temp_dir);
    let (base, coda) = nome.rsplit_once('.').unwrap_or((nome, ""));
    (1..).map(|n| if n == 1 { d.join(nome) } else { d.join(format!("{base} ({n}).{coda}")) }).find(|p| !p.exists()).unwrap()
}

// --- il launcher stesso ------------------------------------------------------------------------

pub const ID: &str = "org.pallauncher.PalLauncher";

pub fn aggiorna_flatpak_mio(file: &Path) -> Result<(), String> {
    let miei: Vec<bool> = flatpak_presenti().into_iter().filter(|(id, _)| id == ID).map(|p| p.1).collect();
    let fatto = installa_flatpak(file, !miei.is_empty() && miei.iter().all(|s| *s));
    let _ = std::fs::remove_file(file);
    fatto
}

pub fn riapri_flatpak_mio() {
    let mut c = comando("flatpak");
    c.args(["run", ID]);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::catalogo::Uscita;

    #[test]
    fn versione_dalla_data() {
        let u = |t: &str, d: &str| Uscita { tag_name: t.into(), published_at: Some(d.into()), ..Default::default() };
        let v = Voce { uscite: vec![u("v2.0.2", "2026-12-25T20:41:23Z"), u("v2.0.1", "2026-12-24T21:12:05Z")], ..Default::default() };
        assert_eq!(versione_da_data(&v, "2026-12-25 20:36:45 +0000"), "2.0.2");
        assert_eq!(versione_da_data(&v, "2026-12-24 21:05:00 +0000"), "2.0.1");
        assert_eq!(versione_da_data(&v, "2026-12-26 09:00:00 +0000"), "2.0.2");
    }

    #[test]
    fn edizione_per_il_launcher() {
        use crate::catalogo::{Allegato, Scheda};
        let p = |f: &str, launcher| Pacchetto { sistema: Sistema::Linux, forma: Forma::Appimage, file: f.into(), programma: String::new(), chiave: String::new(), launcher };
        let a = |n: &str| Allegato { name: n.into(), ..Default::default() };
        let scheda = Scheda { pacchetti: vec![p("a-{v}", false), p("a-{v}-launcher", true)], ..Default::default() };
        let con = |assets| Voce { scheda: scheda.clone(), uscite: vec![Uscita { tag_name: "v1".into(), assets, ..Default::default() }], ..Default::default() };
        assert_eq!(scegli(&con(vec![a("a-1"), a("a-1-launcher")])).unwrap().1.name, "a-1-launcher");
        assert_eq!(scegli(&con(vec![a("a-1")])).unwrap().1.name, "a-1");
    }

    #[test]
    fn zip_buoni_e_cattivi() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("pallauncher-prova-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (nome, bene) in [("dentro/a.exe", true), ("../fuori.exe", false)] {
            let f = d.join("x.zip");
            let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
            z.start_file(nome, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"MZ").unwrap();
            z.finish().unwrap();
            assert_eq!(estrai(&f, &d.join("app")).is_ok(), bene, "{nome}");
        }
        assert!(d.join("app/dentro/a.exe").is_file() && !d.join("fuori.exe").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
