//! La terminal: si hay color y de 24 bits, y su tamaño. Todo el código propio de cada sistema
//! (consola de Windows, `ioctl` en Unix) está acá.
use std::io::IsTerminal;

#[derive(Debug, Clone, Copy)]
pub(super) struct Term {
    /// Salida a una terminal con color (si no: texto plano).
    pub(super) color: bool,
    /// Colores de 24 bits: hacen falta para la mascota.
    pub(super) truecolor: bool,
    pub(super) width: usize,
    pub(super) height: usize,
}

impl Term {
    /// Salida redirigida (IA, archivo, pipe): texto plano y sin límite de ancho.
    pub(super) fn plain() -> Self {
        Term {
            color: false,
            truecolor: false,
            width: usize::MAX,
            height: 0,
        }
    }

    pub(super) fn detect() -> Self {
        if !std::io::stdout().is_terminal() {
            return Term::plain();
        }
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
            || std::env::var("TERM").is_ok_and(|t| t == "dumb");
        let color = !no_color && enable_vt();
        // la consola de Windows con secuencias VT activas ya acepta 24 bits
        let truecolor = color
            && (cfg!(windows)
                || anstyle_query::truecolor()
                || std::env::var_os("WT_SESSION").is_some()
                || env_has(
                    "TERM_PROGRAM",
                    &["vscode", "iterm", "wezterm", "hyper", "ghostty"],
                )
                || env_has(
                    "TERM",
                    &["kitty", "alacritty", "direct", "wezterm", "ghostty"],
                ));
        let (width, height) =
            size().unwrap_or_else(|| (env_num("COLUMNS", 80), env_num("LINES", 24)));
        Term {
            color,
            truecolor,
            width,
            height,
        }
    }
}

/// La variable `name` contiene (sin mayúsculas) alguno de `values`.
fn env_has(name: &str, values: &[&str]) -> bool {
    std::env::var(name).is_ok_and(|v| {
        let v = v.to_ascii_lowercase();
        values.iter().any(|x| v.contains(x))
    })
}

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Activa las secuencias VT de la consola; `false` si no se puede.
#[cfg(windows)]
fn enable_vt() -> bool {
    anstyle_query::windows::enable_ansi_colors().unwrap_or(false)
}

#[cfg(not(windows))]
fn enable_vt() -> bool {
    true
}

/// Columnas y líneas visibles de la terminal de stdout.
#[cfg(windows)]
fn size() -> Option<(usize, usize)> {
    use windows_sys::Win32::System::Console::{
        CONSOLE_SCREEN_BUFFER_INFO, GetConsoleScreenBufferInfo, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    // SAFETY: llamadas de consulta a la API de consola con una estructura propia inicializada.
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(handle, &mut info) == 0 {
            return None;
        }
        let w = i32::from(info.srWindow.Right) - i32::from(info.srWindow.Left) + 1;
        let h = i32::from(info.srWindow.Bottom) - i32::from(info.srWindow.Top) + 1;
        (w > 0 && h > 0).then_some((w as usize, h as usize))
    }
}

#[cfg(unix)]
fn size() -> Option<(usize, usize)> {
    // SAFETY: ioctl de solo lectura sobre stdout con una estructura propia inicializada.
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) != 0 || ws.ws_col == 0 {
            return None;
        }
        Some((usize::from(ws.ws_col), usize::from(ws.ws_row)))
    }
}

#[cfg(not(any(windows, unix)))]
fn size() -> Option<(usize, usize)> {
    None
}
