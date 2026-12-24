//! Fingerprints the source files the season simulation depends on (`SIM_FINGERPRINT`), so
//! `opponents::cache_key` changes with the code and a stale `gauntlet_cache.json` is rebuilt.

use std::path::Path;

/// Files that can't change a simulated season (user interface, the playtest AI).
const SKIP: &[&str] = &["app.rs", "ui.rs", "main.rs", "lab.rs", "synergy.rs", "theme_packs.rs"];

fn main() {
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir("src")
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "rs"))
                .filter(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    !SKIP.contains(&name)
                })
                .collect()
        })
        .unwrap_or_default();
    // Card abilities are read through the playtest compiler (restrict.rs).
    files.push(Path::new("src/playtest/compile.rs").to_path_buf());
    files.sort();
    let mut h: u64 = 0xcbf29ce484222325;
    for f in &files {
        // Line endings don't count, so a Windows checkout hashes the same.
        let text = std::fs::read_to_string(f)
            .unwrap_or_default()
            .replace('\r', "");
        let label = f.to_string_lossy().replace('\\', "/");
        for b in label.bytes().chain(text.bytes()) {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    sim_literals();
    extra_sets();
    // Any change under src (new files too) re-runs this.
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rustc-env=SIM_FINGERPRINT={:016x}", h);
}

/// The new sets in `sets/`, compiled into the program (`sets::BUILT_IN`).
fn extra_sets() {
    println!("cargo:rerun-if-changed=sets");
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest")).join("sets");
    let mut codes: Vec<String> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".json").map(String::from))
                .collect()
        })
        .unwrap_or_default();
    codes.sort();
    let include = |f: String| {
        let p = dir.join(f);
        if p.exists() {
            format!("include_str!({:?})", p.to_string_lossy())
        } else {
            "\"\"".to_string()
        }
    };
    let mut out = format!(
        "const INDEX: &str = {};\npub const BUILT_IN: &[(&str, &str, &str)] = &[\n",
        include("index.tsv".into())
    );
    for c in &codes {
        out += &format!(
            "    ({:?}, {}, {}),\n",
            c,
            include(format!("{c}.json")),
            include(format!("{c}.tokens.tsv"))
        );
    }
    out += "];\n";
    let to = std::env::var("OUT_DIR").expect("OUT_DIR");
    std::fs::write(Path::new(&to).join("extra_sets.rs"), out).expect("write");
}

/// The text literals the simulator reads off abilities (`playtest::coverage::sim_literals`),
/// extracted here so the program carries the list instead of its own source files (the web
/// build is downloaded: about 1.8 MB smaller).
fn sim_literals() {
    let srcs = [
        "src/playtest/combat.rs",
        "src/playtest/state.rs",
        "src/playtest/mod.rs",
        "src/playtest/ai.rs",
        "src/playtest/resolve.rs",
        "src/playtest/compile.rs",
        "src/playtest/targets.rs",
        "src/restrict.rs",
    ];
    let mut out: Vec<String> = Vec::new();
    for f in srcs {
        let s = std::fs::read_to_string(f).unwrap_or_default();
        for pat in [
            "contains(\"",
            "starts_with(\"",
            "split(\"",
            "find(\"",
            "strip_prefix(\"",
        ] {
            for part in s.split(pat).skip(1) {
                if let Some(lit) = part.split('"').next() {
                    // Short words ("flying", "draw") would match anything.
                    if lit.len() >= 12 && !lit.contains('\\') {
                        out.push(lit.to_string());
                    }
                }
            }
        }
        // `has!(t, "phrase")`: a phrase read from the text's precomputed facts.
        for part in s.split("has!(").skip(1) {
            if let Some(lit) = part.split('"').nth(1) {
                if lit.len() >= 12 && !lit.contains('\\') {
                    out.push(lit.to_string());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    let dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    // Separated by NUL: a source literal can span lines, never hold a NUL.
    std::fs::write(Path::new(&dir).join("sim_literals.txt"), out.join("\0")).expect("write");
}
