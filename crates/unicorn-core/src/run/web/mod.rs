//! `unicorn web "consulta"`, `web FUENTE "consulta"`, `web URL ["pregunta"]` y la captura de
//! `curl`/`Invoke-WebRequest`: las páginas informativas pasan por el lector de Unicorn (sin LLM,
//! solo los párrafos que responden); las descargas las hace la herramienta real y se confirman.
use std::path::Path;

use anyhow::Result;

use super::args::{self, Arg};
use super::tool::Tool;
use crate::config::Config;

/// Extensiones que son descargas, no páginas.
const DOWNLOAD_EXTS: &[&str] = &[
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "bmp",
    "ico",
    "svg",
    "tif",
    "tiff",
    "avif",
    "heic",
    "mp3",
    "wav",
    "ogg",
    "flac",
    "mp4",
    "mov",
    "avi",
    "mkv",
    "webm",
    "zip",
    "gz",
    "tgz",
    "bz2",
    "xz",
    "7z",
    "rar",
    "tar",
    "zst",
    "exe",
    "msi",
    "dmg",
    "pkg",
    "deb",
    "rpm",
    "apk",
    "appimage",
    "iso",
    "img",
    "bin",
    "dll",
    "so",
    "dylib",
    "jar",
    "war",
    "whl",
    "gguf",
    "safetensors",
    "onnx",
    "pt",
    "pth",
    "ckpt",
    "pdf",
    "docx",
    "xlsx",
    "pptx",
    "woff",
    "woff2",
    "ttf",
    "otf",
    "wasm",
];

/// Una URL apunta a un archivo para descargar, por su extensión.
pub fn looks_like_download(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    name.rsplit_once('.')
        .is_some_and(|(_, e)| DOWNLOAD_EXTS.contains(&e))
}

/// Lo que pidió `curl`/`Invoke-WebRequest`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fetch {
    pub url: Option<String>,
    /// Guarda en un archivo (`-o`, `-O`, `--output`, `-OutFile`).
    pub saves: bool,
    /// No es una lectura simple (envía datos, otro método o lee configuración): se ejecuta la
    /// herramienta real tal cual.
    pub sends: bool,
}

/// Lee los argumentos de `curl` o `Invoke-WebRequest`.
pub fn parse_fetch(tool: Tool, parsed: &[Arg]) -> Fetch {
    let mut f = Fetch::default();
    let positional = args::positionals(parsed);
    match tool {
        Tool::Curl => {
            f.url = args::value(parsed, &["--url"])
                .or_else(|| positional.iter().copied().find(|p| p.contains("://")))
                .or(positional.first().copied())
                .map(str::to_owned);
            f.saves = args::has(
                parsed,
                &[
                    "-o",
                    "--output",
                    "-O",
                    "--remote-name",
                    "--remote-name-all",
                    "-J",
                    "--output-dir",
                ],
            );
            let method = args::value(parsed, &["-X", "--request"]).map(str::to_uppercase);
            if args::has(
                parsed,
                &[
                    "-d",
                    "--data",
                    "--data-raw",
                    "--data-binary",
                    "--data-urlencode",
                    "--json",
                    "-F",
                    "--form",
                    "-T",
                    "--upload-file",
                ],
            ) || method.as_deref().is_some_and(|m| m != "GET" && m != "HEAD")
                || args::has(parsed, &["-K", "--config"])
            {
                f.sends = true;
            }
        }
        Tool::InvokeWebRequest => {
            f.url = args::values_ci(parsed, &["-uri"])
                .first()
                .copied()
                .or(positional.first().copied())
                .map(str::to_owned);
            f.saves = !args::values_ci(parsed, &["-outfile"]).is_empty();
            let method = args::values_ci(parsed, &["-method"])
                .first()
                .map(|m| m.to_lowercase());
            if !args::values_ci(parsed, &["-body", "-infile"]).is_empty()
                || method.as_deref().is_some_and(|m| m != "get" && m != "head")
            {
                f.sends = true;
            }
        }
        _ => {}
    }
    f
}

/// La IA pasa la pregunta como texto suelto o con `--words`.
#[cfg(feature = "web")]
fn question(rest: &[String], words: &[String]) -> String {
    rest.iter()
        .chain(words)
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(not(feature = "web"))]
pub fn execute(
    tool: Tool,
    _argv: &[String],
    _words: &[String],
    _weight: &[String],
    _cwd: &Path,
    _config: &Config,
) -> Result<String> {
    Ok(format!(
        "-- error ({}): needs a build with the `web` feature\n",
        tool.name()
    ))
}

#[cfg(feature = "web")]
pub use online::execute;

#[cfg(feature = "web")]
mod online;

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn downloads_are_detected_by_flags_and_extension() {
        let f = parse_fetch(
            Tool::Curl,
            &Tool::Curl.scan(&s(&["-sLO", "https://x.dev/logo.png"])),
        );
        assert!(f.saves);
        assert_eq!(f.url.as_deref(), Some("https://x.dev/logo.png"));
        let page = parse_fetch(
            Tool::Curl,
            &Tool::Curl.scan(&s(&["-s", "https://x.dev/docs"])),
        );
        assert!(!page.saves && !page.sends);
        assert!(looks_like_download("https://x.dev/a/model.gguf?download=1"));
        assert!(!looks_like_download("https://x.dev/a/guide.html"));
        let iwr = parse_fetch(
            Tool::InvokeWebRequest,
            &Tool::InvokeWebRequest.scan(&s(&["-Uri", "https://x.dev/a.zip", "-OutFile", "a.zip"])),
        );
        assert!(iwr.saves);
    }

    #[test]
    fn sending_data_goes_to_the_real_tool() {
        let sends = |a: &[&str]| parse_fetch(Tool::Curl, &Tool::Curl.scan(&s(a))).sends;
        assert!(sends(&["-d", "x=1", "https://x.dev"]));
        assert!(sends(&["--json", "{}", "https://x.dev"]));
        assert!(sends(&["-X", "POST", "https://x.dev"]));
        assert!(sends(&["-K", "cfg", "https://x.dev"]));
        assert!(!sends(&["-X", "GET", "https://x.dev"]));
        let iwr = parse_fetch(
            Tool::InvokeWebRequest,
            &Tool::InvokeWebRequest.scan(&s(&["-Uri", "https://x.dev", "-Method", "Post"])),
        );
        assert!(iwr.sends);
    }

    #[cfg(feature = "web")]
    #[test]
    fn sources_are_chosen_by_the_shape_of_the_query() {
        let a = |q: &str| online::auto_sources(q)[0].clone();
        assert_eq!(a("error[E0499]: cannot borrow"), "stackoverflow");
        assert_eq!(a("ggml-org/llama.cpp latest release"), "github");
        assert_eq!(a("how does speculative decoding work"), "ddg");
        assert_eq!(a("crate for toml parsing"), "crates");
    }
}
