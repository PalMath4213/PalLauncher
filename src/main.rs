#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--version") {
        return println!("PalLauncher {}", env!("CARGO_PKG_VERSION"));
    }
    pallauncher::me::passa_la_mano();
    if let Err(e) = pallauncher::ui::apri().and_then(|_| slint::run_event_loop()) {
        eprintln!("PalLauncher: {e}");
        std::process::exit(1);
    }
    std::process::exit(0); // senza aspettare le richieste ancora in corso
}
