//! Ponte verso i metodi Java di `Attivita` (pacchetti/android/java).
use jni::objects::{JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use slint::android::android_activity::{MainEvent, PollEvent};
use slint::android::AndroidApp;
use std::path::Path;
use std::sync::OnceLock;

pub const ID: &str = "org.pallauncher.app";
static APP: OnceLock<AndroidApp> = OnceLock::new();

#[no_mangle]
fn android_main(app: AndroidApp) {
    crate::dati::BASE.set(app.internal_data_path().unwrap_or_default()).ok();
    APP.set(app.clone()).ok();
    let fatto = slint::android::init_with_event_listener(app, |e| {
        if let PollEvent::Main(MainEvent::Resume { .. }) = e {
            crate::ui::di_nuovo_davanti(); // intanto un'app può essere stata messa o tolta
        }
    });
    if fatto.is_ok() {
        if let Ok(_ui) = crate::ui::apri() {
            let _ = slint::run_event_loop();
        }
    }
    // Android può riaprire l'attività nello stesso processo, ma Slint parte una volta sola
    std::process::exit(0);
}

fn con<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Result<R, String> {
    let app = APP.get().ok_or("Android non è pronto")?;
    // SAFETY: sono i puntatori dati da Android, validi finché il processo è aperto.
    let (vm, attivita) = unsafe { (JavaVM::from_raw(app.vm_as_ptr().cast()).map_err(|e| e.to_string())?, JObject::from_raw(app.activity_as_ptr().cast())) };
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let r = f(&mut env, &attivita);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    r.map_err(|e| e.to_string())
}

fn testo(metodo: &str, argomenti: &[&str]) -> Result<String, String> {
    con(|env, a| {
        let s: Vec<JString> = argomenti.iter().map(|t| env.new_string(t)).collect::<Result<_, _>>()?;
        let v: Vec<JValue> = s.iter().map(|s| JValue::Object(s)).collect();
        let firma = format!("({})Ljava/lang/String;", "Ljava/lang/String;".repeat(v.len()));
        let r = JString::from(env.call_method(a, metodo, firma, &v)?.l()?);
        let r = env.get_string(&r)?.into();
        Ok(r)
    })
}

fn riesce(metodo: &str, argomento: &str) -> bool {
    con(|env, a| {
        let s = env.new_string(argomento)?;
        env.call_method(a, metodo, "(Ljava/lang/String;)Z", &[JValue::Object(&s)])?.z()
    })
    .unwrap_or(false)
}

fn esito(r: Result<String, String>) -> Result<(), String> {
    r.and_then(|m| if m.is_empty() { Ok(()) } else { Err(m) })
}

pub fn versione(pacchetto: &str) -> Option<String> {
    testo("versione", &[pacchetto]).ok().filter(|v| !v.is_empty())
}

pub fn installa(file: &Path, pacchetto: &str) -> Result<(), String> {
    esito(testo("installa", &[&file.to_string_lossy(), pacchetto]))
}

pub fn togli(pacchetto: &str) -> Result<(), String> {
    esito(testo("togli", &[pacchetto]))
}

pub fn apri(pacchetto: &str) -> bool {
    riesce("apri", pacchetto)
}

pub fn web(indirizzo: &str) -> bool {
    riesce("web", indirizzo)
}

/// La persona è arrivata toccando la notifica di una versione nuova.
pub fn avvisata() -> bool {
    con(|env, a| env.call_method(a, "avvisata", "()Z", &[])?.z()).unwrap_or(false)
}

/// Le app da controllare anche a launcher chiuso, con una notifica se escono versioni nuove.
pub fn controlla(elenco: &str, chiedi: bool) {
    let r = con(|env, a| {
        let s = env.new_string(elenco)?;
        env.call_method(a, "controlla", "(Ljava/lang/String;Z)V", &[JValue::Object(&s), JValue::Bool(chiedi.into())])?.v()
    });
    if let Err(e) = r {
        eprintln!("controllo: {e}");
    }
}
