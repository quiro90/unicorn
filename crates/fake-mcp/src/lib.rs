//! Acceso al servidor falso desde las pruebas de otros crates.
//!
//! `cargo test --workspace` no genera el ejecutable de un binario de otro paquete (solo su
//! arnés de pruebas), así que [`binary`] lo compila con el mismo `cargo` y le pregunta la ruta
//! del ejecutable (`--message-format=json`): no depende de cómo cargo organice sus carpetas.
//! Cargo no recompila si ya está al día, y el resultado se reutiliza durante todo el proceso.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use serde_json::Value;

/// Ruta del ejecutable `fake-mcp`, compilado y al día.
pub fn binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(build)
}

fn build() -> PathBuf {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["build", "--quiet", "--message-format=json"])
        .args(["--package", "fake-mcp", "--bin", "fake-mcp"])
        // Desde el crate, cargo encuentra el workspace y su directorio de destino.
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("no se pudo ejecutar cargo");
    assert!(
        output.status.success(),
        "falló `cargo build -p fake-mcp`:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|message| {
            message["reason"] == "compiler-artifact" && message["target"]["name"] == "fake-mcp"
        })
        .and_then(|message| message["executable"].as_str().map(PathBuf::from))
        .expect("cargo no informó el ejecutable de fake-mcp")
}
