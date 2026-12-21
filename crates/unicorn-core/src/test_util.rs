//! Auxiliares de las pruebas del núcleo.
use std::path::{Path, PathBuf};

/// Ruta temporal propia de una prueba (archivo o carpeta): se borra antes de usarla y al salir,
/// también si la prueba falla.
pub(crate) struct TempPath(PathBuf);

impl TempPath {
    pub(crate) fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("unicorn-{name}-{}", std::process::id()));
        remove(&path);
        TempPath(path)
    }
}

impl std::ops::Deref for TempPath {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

fn remove(path: &Path) {
    let _ = std::fs::remove_dir_all(path);
    let _ = std::fs::remove_file(path);
}
