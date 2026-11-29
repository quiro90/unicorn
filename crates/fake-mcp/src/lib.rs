//! Acceso al servidor falso desde las pruebas de otros crates.
//!
//! `cargo test --workspace` no genera el ejecutable de un binario de otro paquete (solo su
//! arnés de pruebas), así que [`binary`] lo compila con el mismo `cargo` y el mismo directorio
//! de destino que la prueba en curso. Cargo no recompila si ya está al día, y el resultado se
//! reutiliza durante todo el proceso.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Ruta del ejecutable `fake-mcp`, compilado y al día.
pub fn binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(build)
}

fn build() -> PathBuf {
    // La prueba corre en `<target>/<perfil>/deps/`: de ahí salen el perfil y el destino.
    let exe = std::env::current_exe().expect("ruta del ejecutable de la prueba");
    let mut profile_dir = exe.parent().expect("carpeta de la prueba");
    if profile_dir.ends_with("deps") {
        profile_dir = profile_dir.parent().expect("carpeta del perfil");
    }
    let target_dir = profile_dir.parent().expect("carpeta de destino");

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args([
            "build",
            "--quiet",
            "--package",
            "fake-mcp",
            "--bin",
            "fake-mcp",
        ])
        .arg("--target-dir")
        .arg(target_dir);
    if profile_dir
        .file_name()
        .is_some_and(|name| name == "release")
    {
        command.arg("--release");
    }
    let status = command.status().expect("no se pudo ejecutar cargo");
    assert!(status.success(), "falló `cargo build -p fake-mcp`");

    let path = profile_dir.join(format!("fake-mcp{}", std::env::consts::EXE_SUFFIX));
    assert!(path.exists(), "no se generó {}", path.display());
    path
}
