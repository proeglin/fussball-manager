//! Bettet alle `data/leagues/*.json` und `data/schedules/*.json` und `data/squads/*.json` ein. Neue Liga = neue Datei, kein Codeeingriff.
use std::{env, fs, path::Path};

fn embed(dir: &Path, const_name: &str) -> String {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|_| panic!("{} fehlt", dir.display()))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "json"))
        .collect();
    files.sort();
    let mut out = format!("pub const {const_name}: &[(&str, &str)] = &[\n");
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        out.push_str(&format!(
            "    ({:?}, include_str!({:?})),\n",
            name,
            f.to_str().unwrap()
        ));
    }
    out.push_str("];\n");
    out
}

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let data = Path::new(&manifest).join("data");
    let mut out = embed(&data.join("leagues"), "EMBEDDED_LEAGUES");
    out.push_str(&embed(&data.join("schedules"), "EMBEDDED_SCHEDULES"));
    out.push_str(&embed(&data.join("squads"), "EMBEDDED_SQUADS"));
    out.push_str(&embed(&data.join("competitions"), "EMBEDDED_COMPETITIONS"));
    let out_dir = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out_dir).join("embedded_leagues.rs"), out).unwrap();
}
