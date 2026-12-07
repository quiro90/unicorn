//! Instantáneas del esquema estructural: cada `fixtures/syntax/<nombre>.fixture`
//! se analiza como `<nombre>` y se compara con `<nombre>.outline`.
//! Con `UNICORN_BLESS=1` se reescriben las instantáneas en vez de comparar.
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use unicorn_core::syntax::{Outline, outline};

#[test]
fn outline_snapshots_match() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/syntax");
    let bless = std::env::var_os("UNICORN_BLESS").is_some();
    let mut failures = Vec::new();
    for fixture in fixtures(&dir) {
        let name = fixture.file_stem().unwrap().to_string_lossy().to_string();
        // los fixtures se guardan con fin de línea LF (`.gitattributes`); por las dudas se normaliza
        let text = fs::read_to_string(&fixture).unwrap().replace("\r\n", "\n");
        let got = render(outline(&name, &text).as_ref());
        let snap = dir.join(format!("{name}.outline"));
        if bless {
            fs::write(&snap, &got).unwrap();
            continue;
        }
        let want = fs::read_to_string(&snap)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if got != want {
            failures.push(format!("{name}:\n{}", diff(&want, &got)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn fixtures(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "fixture"))
        .collect();
    out.sort();
    assert!(!out.is_empty(), "sin fixtures en {}", dir.display());
    out
}

/// Una línea por definición y por cabecera, con filas 1-based para leerlas en el editor.
fn render(o: Option<&Outline>) -> String {
    let Some(o) = o else {
        return "(sin esquema)\n".to_string();
    };
    let mut s = String::new();
    for d in &o.defs {
        let _ = writeln!(
            s,
            "{}-{} @{} {} {} | {} |{}{}",
            d.start + 1,
            d.end + 1,
            d.decl + 1,
            d.kind,
            d.symbol,
            d.signature,
            if d.is_test { " test" } else { "" },
            if d.has_children { " parent" } else { "" },
        );
    }
    for (a, b) in &o.headers {
        let _ = writeln!(s, "header {}-{}", a + 1, b + 1);
    }
    s
}

/// Líneas que faltan (`-`) y que sobran (`+`), en orden.
fn diff(want: &str, got: &str) -> String {
    let w: Vec<&str> = want.lines().collect();
    let g: Vec<&str> = got.lines().collect();
    let mut out = String::new();
    for l in w.iter().filter(|l| !g.contains(l)) {
        let _ = writeln!(out, "- {l}");
    }
    for l in g.iter().filter(|l| !w.contains(l)) {
        let _ = writeln!(out, "+ {l}");
    }
    out
}
