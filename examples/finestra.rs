//! Prova della finestra vera, comandata da un elenco di passi:
//! aspetta:ms  clic:x,y  sposta:x,y  rotella:x,y,dy  scrivi:testo  tasto:esc|invio|tab  foto:file.ppm  misure:l,a  apri:repo  fai:cosa,repo  chiedi:n  stato  memoria
use pallauncher::ui::{self, Ui};
use slint::platform::{Key, PointerEventButton::Left, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};
use std::rc::Rc;
use std::time::Duration;

fn passo(ui: &Rc<Ui>, s: &str) -> u64 {
    let (cosa, arg) = s.split_once(':').unwrap_or((s, ""));
    let n: Vec<f32> = arg.split(',').filter_map(|v| v.parse().ok()).collect();
    let qui = || LogicalPosition::new(n[0], n[1]);
    let f = &ui.finestra;
    let w = f.window();
    match cosa {
        "aspetta" => return n[0] as u64,
        "clic" => {
            w.dispatch_event(WindowEvent::PointerMoved { position: qui() });
            w.dispatch_event(WindowEvent::PointerPressed { position: qui(), button: Left });
            w.dispatch_event(WindowEvent::PointerReleased { position: qui(), button: Left });
        }
        "sposta" => w.dispatch_event(WindowEvent::PointerMoved { position: qui() }),
        "rotella" => w.dispatch_event(WindowEvent::PointerScrolled { position: qui(), delta_x: 0.0, delta_y: n[2] }),
        "scrivi" | "tasto" => {
            let tasti: Vec<SharedString> = match arg {
                "esc" => vec![Key::Escape.into()],
                "invio" => vec![Key::Return.into()],
                "tab" => vec![Key::Tab.into()],
                _ => arg.chars().map(|c| c.to_string().into()).collect(),
            };
            for text in tasti {
                w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                w.dispatch_event(WindowEvent::KeyReleased { text });
            }
        }
        "foto" => {
            let p = w.take_snapshot().unwrap();
            let mut o = format!("P6 {} {} 255\n", p.width(), p.height()).into_bytes();
            o.extend(p.as_slice().iter().flat_map(|p| [p.r, p.g, p.b]));
            std::fs::write(arg, o).unwrap();
        }
        "misure" => w.set_size(slint::LogicalSize::new(n[0], n[1])),
        "apri" => f.invoke_apri(arg.into()),
        "chiedi" => f.invoke_chiedi(n[0] as i32),
        "fai" => {
            let (a, b) = arg.split_once(',').unwrap_or((arg, ""));
            f.invoke_fai(a.into(), b.into());
        }
        "stato" => {
            let d = f.get_qui();
            println!("[{}] {:?} | {} | pulsante «{}» | lavoro «{}» | errore «{}» | nota «{}» | salvato «{}» | avviso «{}» | pronto «{}»",
                d.nome, d.condizione, d.info, d.principale, d.lavoro, d.errore, d.nota, f.get_salvato(), f.get_avviso(), f.get_pronto());
        }
        "memoria" => {
            let t = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
            println!("{}", t.lines().filter(|l| l.starts_with("Pss:") || l.starts_with("Private_Dirty")).collect::<Vec<_>>().join("  "));
        }
        _ => panic!("passo sconosciuto: {s}"),
    }
    30
}

fn avanti(ui: Rc<Ui>, mut passi: std::vec::IntoIter<String>) {
    let Some(s) = passi.next() else {
        let _ = slint::quit_event_loop();
        return;
    };
    let ms = passo(&ui, &s);
    slint::Timer::single_shot(Duration::from_millis(ms), move || avanti(ui, passi));
}

fn main() {
    let passi: Vec<String> = std::env::args().skip(1).collect();
    let ui = ui::apri().unwrap();
    slint::Timer::single_shot(Duration::from_millis(300), move || avanti(ui, passi.into_iter()));
    slint::run_event_loop().unwrap();
    std::process::exit(0);
}
