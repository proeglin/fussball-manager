//! Bettet alle `data/leagues/*.json` ein. Neue Liga = neue Datei, kein Codeeingriff.
use std::{env, fs, path::Path};

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let dir = Path::new(&manifest).join("data").join("leagues");
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("data/leagues fehlt")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "json"))
        .collect();
    files.sort();

    let mut out = String::from("pub const EMBEDDED_LEAGUES: &[(&str, &str)] = &[\n");
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        out.push_str(&format!("    ({:?}, include_str!({:?})),\n", name, f.to_str().unwrap()));
    }
    out.push_str("];\n");

    let out_dir = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out_dir).join("embedded_leagues.rs"), out).unwrap();
}
