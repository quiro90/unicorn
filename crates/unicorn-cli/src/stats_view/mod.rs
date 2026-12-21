//! `unicorn stats` y `unicorn admin stats`: la ventana de estadísticas. Es para la persona, no para la IA: va en
//! el idioma de `[ui] language` y, en una terminal con color, lleva la mascota animada.
//!
//! - [`sections`]: qué se muestra (títulos y métricas en es/en).
//! - [`layout`]: cómo se acomoda (dos columnas, mascota a la derecha, arriba u oculta).
//! - [`pet`]: el unicornio en pixel art y su animación.
//! - [`term`]: color, 24 bits y tamaño de la terminal.
//! - [`text`]: idioma, números, fechas, ajuste de línea, frases y links de donación.
mod layout;
mod pet;
mod sections;
mod term;
mod text;

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use unicorn_core::config::Config;
use unicorn_core::stats::{self, Project, Stats};

use layout::{Window, layout};
use pet::Frame;
use term::Term;
use text::Lang;

#[derive(clap::Args)]
pub struct StatsArgs {
    /// Carpeta del proyecto (por defecto, la actual).
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Todos los proyectos: el total y una línea por proyecto.
    #[arg(long)]
    all: bool,
    /// Borra las estadísticas del proyecto (con --all, todas).
    #[arg(long)]
    reset: bool,
}

/// `unicorn stats`: el atajo de solo lectura. Sin ruta, todos los proyectos; no borra nada.
#[derive(clap::Args)]
pub struct ViewArgs {
    /// Carpeta de un proyecto (sin ella, todos los proyectos).
    path: Option<PathBuf>,
    /// Todos los proyectos (lo mismo que sin ruta).
    #[arg(long)]
    all: bool,
}

/// La ventana de `unicorn stats`: la misma de `admin stats`, sin `--reset`.
pub fn view(a: ViewArgs) -> Result<String> {
    run(StatsArgs {
        all: a.all || a.path.is_none(),
        path: a.path.unwrap_or_else(|| PathBuf::from(".")),
        reset: false,
    })
}

/// Nombre corto de un proyecto (su última carpeta).
fn short_name(key: &str) -> String {
    key.trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(key)
        .to_owned()
}

pub fn run(a: StatsArgs) -> Result<String> {
    let root = stats::project_root(&a.path);
    let lang = Lang {
        es: Config::load(&a.path).is_ok_and(|c| c.ui.language == "es"),
    };
    let say = |es, en| format!("{}\n", lang.t(es, en));
    let name = short_name(&stats::key(&root));
    if a.reset {
        let ok = stats::reset((!a.all).then_some(root.as_path()));
        return Ok(match (ok, a.all) {
            (false, _) => say(
                "No se pudieron reiniciar las estadísticas (¿otra ejecución las está usando?).",
                "Could not reset the stats (is another run using them?).",
            ),
            (true, true) => say(
                "Estadísticas de todos los proyectos reiniciadas.",
                "Stats for every project reset.",
            ),
            (true, false) => format!(
                "{} {name} {}.\n",
                lang.t("Estadísticas de", "Stats for"),
                lang.t("reiniciadas", "reset")
            ),
        });
    }
    let data = match stats::file().map(|f| stats::load_from(&f).map_err(|e| (f, e))) {
        None => Stats::default(),
        Some(Ok(s)) => s,
        Some(Err((file, e))) => {
            return Ok(format!(
                "{} {}: {e}\n",
                lang.t("No se pudo leer", "Could not read"),
                file.display()
            ));
        }
    };
    let (project, scope, list) = if a.all {
        let mut list: Vec<(String, &Project)> = data
            .projects
            .iter()
            .map(|(k, p)| (short_name(k), p))
            .collect();
        list.sort_by_key(|(_, p)| std::cmp::Reverse(p.last.max(p.since)));
        let scope = format!(
            "{} ({})",
            lang.t("todos los proyectos", "all projects"),
            data.projects.len()
        );
        (data.total(), scope, list)
    } else {
        let p = data
            .projects
            .get(&stats::key(&root))
            .cloned()
            .unwrap_or_default();
        (
            p,
            format!("{} {name}", lang.t("proyecto", "project")),
            vec![],
        )
    };
    if project.queries == 0 && project.index_runs == 0 {
        return Ok(say(
            "Sin estadísticas todavía: se guardan a medida que usás unicorn.",
            "No stats yet: they are saved as you use unicorn.",
        ));
    }
    let window = sections::window(&project, lang, &scope, &list);
    let phrase = lang.phrase();
    let term = Term::detect();
    if !term.color {
        let mut s = layout(&window, phrase, term, Frame::Still).join("\n");
        s.push('\n');
        return Ok(s);
    }
    show(&window, phrase, term);
    Ok(String::new())
}

/// Imprime la ventana y, si entra en la pantalla, anima la mascota unos 2–3 s.
fn show(window: &Window, phrase: &str, term: Term) {
    let mut out = std::io::stdout().lock();
    let first = layout(window, phrase, term, Frame::Still);
    let _ = writeln!(out, "{}", first.join("\n"));
    let _ = out.flush();
    if !term.truecolor || first.len() + 1 >= term.height {
        return;
    }
    for (wait, frame) in pet::ANIMATION {
        std::thread::sleep(Duration::from_millis(wait));
        let view = layout(window, phrase, term, frame);
        // volver al inicio de la ventana y redibujarla
        let _ = write!(out, "\x1b[{}F", view.len());
        for l in &view {
            let _ = writeln!(out, "{l}\x1b[K");
        }
        let _ = out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::text::{DONATIONS, PHRASES_EN, PHRASES_ES};
    use super::*;
    use unicorn_core::stats::{Kind, Usage};

    const ES: Lang = Lang { es: true };
    const EN: Lang = Lang { es: false };

    fn usage(calls: u64, raw: u64, out: u64) -> Usage {
        Usage { calls, raw, out }
    }

    fn sample_project() -> Project {
        Project {
            since: 1_764_633_600, // 2025-12-02
            last: 1_764_700_000,
            queries: 412,
            ms_total: 15_656,
            ms_hist: [0, 0, 0, 10, 100, 250, 40, 12, 0, 0, 0, 0, 0, 0, 0, 0],
            files: 1_730,
            parts: 2_513,
            searches: 229,
            tries_min: 1,
            tries_max: 3,
            tries_cur: 1,
            cache_hit: 300,
            cache_miss: 120,
            index_runs: 12,
            index_ms: 16_800,
            kinds: [
                (Kind::Search, usage(300, 1_900_000, 300_000)),
                (Kind::Read, usage(100, 600_000, 100_000)),
                (Kind::Document, usage(12, 120_000, 10_000)),
                (Kind::Hook, usage(7, 60_000, 8_000)),
            ]
            .into(),
            ..Project::default()
        }
    }

    /// Terminal con color de 24 bits y `width` columnas.
    fn term(width: usize) -> Term {
        Term {
            color: true,
            truecolor: true,
            width,
            height: 200,
        }
    }

    /// Sin secuencias de escape.
    fn strip(s: &str) -> String {
        regex::Regex::new("\x1b\\[[0-9;]*[A-Za-z]")
            .unwrap()
            .replace_all(s, "")
            .into_owned()
    }

    fn plain_view(w: &Window, lang: Lang) -> String {
        let phrase = if lang.es {
            PHRASES_ES[0]
        } else {
            PHRASES_EN[0]
        };
        layout(w, phrase, Term::plain(), Frame::Still).join("\n")
    }

    #[test]
    fn plain_view_is_exact_in_both_languages() {
        let p = sample_project();
        let es = plain_view(&sections::window(&p, ES, "proyecto x", &[]), ES);
        assert_eq!(
            es,
            "🦄 Unicorn · stats
proyecto x · desde 2025-12-02
Búsquedas locales: qué tan rápido y cuánto texto se ahorró tu agente.

Consultas
412 en 229 búsquedas
1,8 intentos por búsqueda (mín 1, máx 3)

Tiempo
38 ms promedio · p95 ≤ 100 ms

Por consulta
4,2 archivos · 6,1 fragmentos

Tokens entregados
~410 k (promedio ~995 por consulta)

Tokens ahorrados
~2,3 M · 84 % de lo que habría recibido
búsqueda: ~1,6 M · 84 % (300 llamadas)
lectura: ~500 k · 83 % (100 llamadas)
documento: ~110 k · 92 % (12 llamadas)
salidas de la IA: ~52 k · 87 % (7 llamadas)

Caché
71 % aciertos (300 de 420)

Índice
12 actualizaciones · 1,4 s promedio

☕ https://cafecito.app/juanquiroga
💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"
        );
        let en = plain_view(&sections::window(&p, EN, "project x", &[]), EN);
        assert_eq!(
            en,
            "🦄 Unicorn · stats
project x · since 2025-12-02
Local searches: how fast, and how much text your agent didn't have to read.

Queries
412 in 229 searches
1.8 tries per search (min 1, max 3)

Time
38 ms average · p95 ≤ 100 ms

Per query
4.2 files · 6.1 snippets

Tokens delivered
~410 k (average ~995 per query)

Tokens saved
~2.3 M · 84 % of what it would have received
search: ~1.6 M · 84 % (300 calls)
read: ~500 k · 83 % (100 calls)
document: ~110 k · 92 % (12 calls)
AI outputs: ~52 k · 87 % (7 calls)

Cache
71 % hits (300 of 420)

Index
12 updates · 1.4 s average

☕ https://cafecito.app/juanquiroga
💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"
        );
    }

    #[test]
    fn empty_cache_single_index_run_and_project_list() {
        let a = sample_project();
        let b = Project {
            last: 1_764_800_000,
            cache_hit: 0,
            cache_miss: 0,
            index_runs: 1,
            index_ms: 900,
            ..sample_project()
        };
        let list = [("unicorn".to_owned(), &a), ("otro".to_owned(), &b)];
        let text = plain_view(&sections::window(&b, ES, "todos", &list), ES);
        assert!(text.contains("Caché\nsin uso todavía\n"), "{text}");
        assert!(
            text.contains("Índice\n1 actualización · 900 ms promedio\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "Proyectos\nunicorn · 412 consultas · 2025-12-02\notro · 412 consultas · 2025-12-03\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn text_is_never_cut_and_the_pet_moves_or_hides() {
        let window = sections::window(&sample_project(), ES, "proyecto unicorn", &[]);
        for w in [20, 60, 80, 120] {
            let view: Vec<String> = layout(&window, PHRASES_ES[12], term(w), Frame::Still)
                .iter()
                .map(|l| strip(l))
                .collect();
            let text = view.join("\n");
            for l in window.texts().chain(DONATIONS) {
                assert!(text.contains(l), "ancho {w}: falta {l:?}");
            }
            let has_pet = text.contains('▀');
            let pet_beside_text = view
                .iter()
                .any(|l| l.contains('▀') && l.chars().any(char::is_alphabetic));
            match w {
                20 => assert!(!has_pet, "ancho 20: oculta"),
                60 => assert!(has_pet && !pet_beside_text, "ancho 60: arriba"),
                _ => assert!(has_pet && pet_beside_text, "ancho {w}: a la derecha"),
            }
            // las filas con mascota entran en la terminal
            assert!(
                view.iter()
                    .filter(|l| l.contains('▀'))
                    .all(|l| text::width(l) <= w)
            );
            // la frase sale con la mascota, en un solo idioma
            assert_eq!(text.contains("justificar algo"), has_pet, "ancho {w}");
            assert!(!text.contains("justify"));
            // los links de donación cierran siempre la ventana
            assert_eq!(view[view.len() - 2..], DONATIONS.map(String::from));
        }
    }

    #[test]
    fn redirected_output_is_plain_text_with_donations_and_no_pet() {
        let window = sections::window(&sample_project(), EN, "project x", &[]);
        let view = plain_view(&window, EN);
        assert!(!view.contains('\x1b') && !view.contains('▀'), "{view}");
        assert!(view.ends_with(&format!("\n\n{}\n{}", DONATIONS[0], DONATIONS[1])));
        assert!(!PHRASES_EN.iter().any(|p| view.contains(p)));
    }

    #[test]
    fn short_project_names() {
        assert_eq!(short_name("C:/Users/x/Desarrollo/unicorn"), "unicorn");
        assert_eq!(short_name("/home/x/repo/"), "repo");
        assert_eq!(short_name("/"), "/");
    }
}
