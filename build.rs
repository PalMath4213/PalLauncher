use std::{env, fmt::Write, fs, path::Path};

fn main() {
    slint_build::compile("ui/app.slint").unwrap();
    schede();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        risorse();
    }
}

/// Icona e versione dentro pallauncher.exe.
fn risorse() {
    println!("cargo:rerun-if-changed=pacchetti/windows/icona.ico");
    let (v, out) = (env::var("CARGO_PKG_VERSION").unwrap(), env::var("OUT_DIR").unwrap());
    let n = v.replace('.', ",") + ",0";
    let testo = format!(
        r#"1 ICON "pacchetti/windows/icona.ico"
1 VERSIONINFO
FILEVERSION {n}
PRODUCTVERSION {n}
{{ BLOCK "StringFileInfo" {{ BLOCK "040904b0" {{
     VALUE "ProductName", "PalLauncher"
     VALUE "FileDescription", "PalLauncher"
     VALUE "FileVersion", "{v}"
     VALUE "ProductVersion", "{v}"
     VALUE "OriginalFilename", "pallauncher.exe"
     VALUE "LegalCopyright", "GPL-3.0"
   }} }}
   BLOCK "VarFileInfo" {{ VALUE "Translation", 0x409, 1200 }} }}
"#
    );
    let (rc, o) = (Path::new(&out).join("icona.rc"), Path::new(&out).join("icona.o"));
    fs::write(&rc, testo).unwrap();
    assert!(std::process::Command::new("x86_64-w64-mingw32-windres").arg(&rc).arg(&o).status().expect("windres").success());
    println!("cargo:rustc-link-arg-bins={}", o.display());
}

/// Le schede della cartella `schede` finiscono nel programma: servono finché il repository di
/// un'app non ha la sua, e al primo avvio senza internet.
fn schede() {
    println!("cargo:rerun-if-changed=schede");
    let base = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("schede");
    let mut testo = String::from("pub static INTERNE: &[(&str, &str, &[u8])] = &[\n");
    let mut repo: Vec<_> = fs::read_dir(&base).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    repo.sort();
    for r in repo {
        for f in fs::read_dir(&r).unwrap().flatten().map(|e| e.path()) {
            let nome = |p: &Path| p.file_name().unwrap().to_str().unwrap().to_owned();
            writeln!(testo, "    ({:?}, {:?}, include_bytes!({:?})),", nome(&r), nome(&f), f).unwrap();
        }
    }
    testo.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("schede.rs"), testo).unwrap();
}
