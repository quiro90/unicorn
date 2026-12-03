//! `unicorn admin stats`: la ventana de estadísticas. Es para la persona, no para la IA: va en
//! el idioma de `[ui] language` y, en una terminal con color, lleva la mascota animada.
//!
//! Disposición: cabecera; a la izquierda, cada sección con su título y la métrica debajo, y al
//! final los links de donación; a la derecha, el unicornio y una frase al azar. Nunca se corta
//! texto: si el unicornio no entra a la derecha va arriba, y si tampoco entra, no se muestra.
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use unicorn_core::config::Config;
use unicorn_core::stats::{self, Project, Stats};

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

const DONATIONS: [&str; 2] = [
    "☕ https://cafecito.app/juanquiroga",
    "💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE",
];

const PHRASES_ES: [&str; 13] = [
    "Vivo para ahorrar tus tokens. Mi creador vive gastándolos. ¡Ayudalo!",
    "¡Hermoso día! Qué lindo es recibir ayuda, ¿no? Mi creador piensa lo mismo.",
    "Yo te doy un poquito de magia. Dale a mi creador un poquito de esperanza.",
    "Yo me alimento de los tokens que te ahorro. Mi creador vive de la esperanza de que alguien le done un dólar.",
    "¿Sabías que, para ahorrar los tokens de tu agente, mi creador tuvo que gastar los de otro? Irónico, ¿no?",
    "¡Mi creador me hizo con mucho cariño para ayudarte! ¡Una donación también es una forma de devolver ese cariño!",
    "No puedo decirte exactamente cuántos tokens te ahorro, pero sé que con pocos dólares podés ayudar mucho a mi creador.",
    "¡Mi creador me enseñó a ser eficiente! Ahora estoy intentando enseñarle a él.",
    "Mi creador lleva horas enseñándome a ahorrar tokens. Creo que no entiende cómo funciona el ahorro.",
    "Mi creador dice que soy un proyecto de código abierto. Creo que su billetera también.",
    "Hoy aprendí a ahorrar todavía más tokens. Mi creador tuvo que comprar más tokens. ¡Estoy muy orgulloso de él!",
    "Mi creador dice que el tiempo es dinero. Lleva meses trabajando en mí. No entiendo dónde está el dinero.",
    "Mi creador dice que la felicidad no se compra con dinero.\nCreo que está intentando justificar algo.",
];

const PHRASES_EN: [&str; 13] = [
    "I live to save your tokens. My creator lives to spend them. Help him out!",
    "Beautiful day! Isn't it nice to get some help? My creator thinks so too.",
    "I give you a little magic. Give my creator a little hope.",
    "I feed on the tokens I save you. My creator lives on the hope that someone will donate a dollar.",
    "Did you know my creator had to spend another agent's tokens to save yours? Ironic, isn't it?",
    "My creator made me with lots of love to help you! A donation is a little way to give that love back!",
    "I can't tell you exactly how many tokens I save you, but I know a few dollars could really help my creator.",
    "My creator taught me how to be efficient! Now I'm trying to teach him.",
    "My creator has spent hours teaching me how to save tokens. I don't think he understands how saving works.",
    "My creator says I'm an open-source project. I think his wallet is open too.",
    "Today I learned how to save even more tokens. My creator had to buy more tokens. I'm so proud of him!",
    "My creator says time is money. He's been working on me for months. I don't understand where the money is.",
    "My creator says money can't buy happiness.\nI think he's trying to justify something.",
];

// ---- mascota ----

/// El unicornio (`assets/unicorn.pet.png` llevado a 28×26 píxeles). Cada letra es un color de
/// [`color`]; espacio = transparente; `#` = ojo.
const SPRITE: [&str; 26] = [
    "       f                    ",
    "   aa  gf   aa              ",
    "  aaea gf  aaea             ",
    "  aaea ff  aeea             ",
    "  ajjjjgffjaeea             ",
    "  jjlllgffkkeea             ",
    " jjhhhkjffkkada             ",
    " jhhhhkkkkkaaanm            ",
    " hhhiiaaaaaabnmmf           ",
    " hhiaaaaaaaabnmmf           ",
    "   ba#aaa#aabnmffd    dddd  ",
    " aaaaaaaaaaabnmffd   dddddd ",
    "aaaaaaaaaaaaacnffd  ddffffdd",
    "apapaaaaaaaaccffdd  dffffffd",
    "aaaaaaaaaaacccfddcaacfhhhffd",
    " aaaaaaaaaccaafddaaaachhhhfd",
    "  aaaaaacccaaacddaaaaakjhhfd",
    "    ccccaaaaaacddaaaaaajjhf ",
    "    bbbbaaaaaaaccaaaaaajjhf ",
    "    baaaaaaaaaaaaaaaaaajjh  ",
    "    baaaaaaaaaaaaaaaaaajj   ",
    "    bbaaaaaaaaaaaaaaaac     ",
    "     bbbcaaacaaaacaaab      ",
    "     abbcaaacbbbbcaaa       ",
    "     aab aaa bbbb aaa       ",
    "     oo  ooo   oo ooo       ",
];
const SPRITE_WIDTH: usize = 28;
/// Filas del cuerpo que bajan un píxel al "respirar" (las patas, desde la 22, quedan quietas).
const BREATH_ROWS: usize = 22;

fn color(c: u8) -> Option<(u8, u8, u8)> {
    Some(match c {
        b'a' => (251, 228, 208), // crema
        b'b' => (229, 191, 162), // sombra
        b'c' => (204, 160, 136), // sombra oscura
        b'd' => (248, 84, 154),  // rosa
        b'e' => (248, 130, 178), // rosa claro
        b'f' => (248, 216, 64),  // amarillo
        b'g' => (240, 160, 48),  // naranja
        b'h' => (48, 192, 248),  // celeste
        b'i' => (32, 140, 200),  // azul
        b'j' => (152, 64, 224),  // violeta
        b'k' => (120, 40, 160),  // violeta oscuro
        b'l' => (208, 112, 248), // violeta claro
        b'm' => (112, 224, 192), // verde agua
        b'n' => (58, 168, 144),  // verde agua oscuro
        b'o' => (144, 64, 64),   // pezuñas
        b'p' => (160, 96, 96),   // nariz
        b'#' => (20, 20, 32),    // ojo
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Frame {
    Still,
    Breath,
    Blink,
}

fn frame_rows(frame: Frame) -> Vec<Vec<u8>> {
    let mut rows: Vec<Vec<u8>> = SPRITE.iter().map(|r| r.as_bytes().to_vec()).collect();
    match frame {
        Frame::Still => {}
        Frame::Blink => {
            for r in &mut rows {
                for c in r.iter_mut().filter(|c| **c == b'#') {
                    *c = b'c';
                }
            }
        }
        Frame::Breath => {
            // el cuerpo baja un píxel y se compacta sobre las patas
            for i in (1..BREATH_ROWS).rev() {
                rows[i] = rows[i - 1].clone();
            }
            rows[0] = vec![b' '; SPRITE_WIDTH];
        }
    }
    rows
}

/// El sprite en medios bloques: cada línea son 2 filas de píxeles (letra = arriba, fondo = abajo).
fn sprite_lines(frame: Frame) -> Vec<String> {
    let rows = frame_rows(frame);
    rows.chunks(2)
        .map(|pair| {
            let mut line = String::new();
            for x in 0..SPRITE_WIDTH {
                let top = color(pair[0][x]);
                let bottom = pair.get(1).and_then(|r| color(r[x]));
                match (top, bottom) {
                    (None, None) => line.push_str("\x1b[0m "),
                    (Some((r, g, b)), None) => {
                        line.push_str(&format!("\x1b[0m\x1b[38;2;{r};{g};{b}m▀"));
                    }
                    (None, Some((r, g, b))) => {
                        line.push_str(&format!("\x1b[0m\x1b[38;2;{r};{g};{b}m▄"));
                    }
                    (Some((r, g, b)), Some((r2, g2, b2))) => {
                        line.push_str(&format!("\x1b[38;2;{r};{g};{b}m\x1b[48;2;{r2};{g2};{b2}m▀"))
                    }
                }
            }
            line.push_str("\x1b[0m");
            line
        })
        .collect()
}

// ---- terminal ----

#[derive(Debug, Clone, Copy)]
struct Term {
    /// Salida a una terminal con color (si no: texto plano).
    color: bool,
    /// Colores de 24 bits: hacen falta para la mascota.
    truecolor: bool,
    width: usize,
    height: usize,
}

impl Term {
    fn plain() -> Self {
        Term {
            color: false,
            truecolor: false,
            width: usize::MAX,
            height: 0,
        }
    }
}

fn env_has(name: &str, values: &[&str]) -> bool {
    std::env::var(name).is_ok_and(|v| {
        let v = v.to_ascii_lowercase();
        values.iter().any(|x| v.contains(x))
    })
}

fn detect() -> Term {
    if !std::io::stdout().is_terminal() {
        return Term::plain();
    }
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
        || std::env::var("TERM").is_ok_and(|t| t == "dumb");
    #[allow(unused_mut)]
    let mut color = !no_color;
    #[cfg(windows)]
    if color {
        color = anstyle_query::windows::enable_ansi_colors().unwrap_or(false);
    }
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
    let (width, height) = size().unwrap_or_else(|| {
        let var = |n: &str, d| {
            std::env::var(n)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        (var("COLUMNS", 80), var("LINES", 24))
    });
    Term {
        color,
        truecolor,
        width,
        height,
    }
}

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

/// Columnas que ocupa un texto sin secuencias de escape (los emoji ocupan 2).
fn width(s: &str) -> usize {
    s.chars()
        .map(|c| {
            let u = c as u32;
            if u >= 0x1F300 || u == 0x2615 { 2 } else { 1 }
        })
        .sum()
}

// ---- texto ----

#[derive(Clone, Copy)]
struct Lang {
    es: bool,
}

impl Lang {
    fn t<'a>(self, es: &'a str, en: &'a str) -> &'a str {
        if self.es { es } else { en }
    }

    /// Un decimal, con coma en español.
    fn dec(self, x: f64) -> String {
        let s = format!("{x:.1}");
        if self.es { s.replace('.', ",") } else { s }
    }

    /// `412`, `4,2 k`, `410 k`, `1,9 M`.
    fn compact(self, n: u64) -> String {
        let n_f = n as f64;
        match n {
            0..1_000 => n.to_string(),
            1_000..10_000 => format!("{} k", self.dec(n_f / 1e3)),
            10_000..1_000_000 => format!("{} k", (n_f / 1e3).round()),
            1_000_000..10_000_000 => format!("{} M", self.dec(n_f / 1e6)),
            _ => format!("{} M", (n_f / 1e6).round()),
        }
    }

    fn ms(self, ms: u64) -> String {
        if ms < 1_000 {
            format!("{ms} ms")
        } else {
            format!("{} s", self.dec(ms as f64 / 1e3))
        }
    }
}

/// `AAAA-MM-DD` (UTC) de segundos desde 1970.
fn date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    // Howard Hinnant, civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Parte `text` en líneas de hasta `max` columnas, por palabras (respeta los `\n`).
fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut out = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if !line.is_empty() && width(&line) + 1 + width(word) > max {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    Header,
    Title,
    Metric,
    Note,
}

#[derive(Clone, Debug)]
struct Line {
    text: String,
    style: Style,
}

fn line(style: Style, text: impl Into<String>) -> Line {
    Line {
        text: text.into(),
        style,
    }
}

const ACCENT: (u8, u8, u8) = (46, 184, 158);

fn paint(l: &Line, term: Term) -> String {
    if !term.color || l.text.is_empty() {
        return l.text.clone();
    }
    let (r, g, b) = ACCENT;
    let accent = if term.truecolor {
        format!("\x1b[38;2;{r};{g};{b}m")
    } else {
        "\x1b[36m".to_owned()
    };
    match l.style {
        Style::Header | Style::Title => format!("\x1b[1m{accent}{}\x1b[0m", l.text),
        Style::Metric => l.text.clone(),
        Style::Note => format!("\x1b[90m{}\x1b[0m", l.text),
    }
}

/// Cabecera y secciones (sin los links de donación).
fn sections(p: &Project, lang: Lang, scope: &str, list: &[(String, &Project)]) -> Vec<Line> {
    let t = |es, en| lang.t(es, en).to_owned();
    let mut out = vec![
        line(Style::Header, "🦄 Unicorn · stats"),
        line(
            Style::Note,
            format!("{scope} · {} {}", t("desde", "since"), date(p.since)),
        ),
        line(
            Style::Note,
            t(
                "Búsquedas locales: qué tan rápido y cuánto texto se ahorró tu agente.",
                "Local searches: how fast, and how much text your agent didn't have to read.",
            ),
        ),
    ];
    let mut section = |title: String, metrics: Vec<Line>| {
        out.push(line(Style::Metric, ""));
        out.push(line(Style::Title, title));
        out.extend(metrics);
    };
    let q = p.queries.max(1) as f64;
    let (min, max) = p.tries_range();
    section(
        t("Consultas", "Queries"),
        vec![
            line(
                Style::Metric,
                format!(
                    "{} {} {} {}",
                    lang.compact(p.queries),
                    t("en", "in"),
                    lang.compact(p.searches),
                    t("búsquedas", "searches")
                ),
            ),
            line(
                Style::Metric,
                format!(
                    "{} {} ({} {min}, {} {max})",
                    lang.dec(p.queries as f64 / p.searches.max(1) as f64),
                    t("intentos por búsqueda", "tries per search"),
                    t("mín", "min"),
                    t("máx", "max"),
                ),
            ),
        ],
    );
    let p95 = match p.p95_ms() {
        Some(u64::MAX) => format!(" · p95 > {}", lang.ms(stats::BUCKETS_MS[14])),
        Some(ms) => format!(" · p95 ≤ {}", lang.ms(ms)),
        None => String::new(),
    };
    section(
        t("Tiempo", "Time"),
        vec![line(
            Style::Metric,
            format!(
                "{} {}{p95}",
                lang.ms((p.ms_total as f64 / q).round() as u64),
                t("promedio", "average")
            ),
        )],
    );
    section(
        t("Por consulta", "Per query"),
        vec![line(
            Style::Metric,
            format!(
                "{} {} · {} {}",
                lang.dec(p.files as f64 / q),
                t("archivos", "files"),
                lang.dec(p.parts as f64 / q),
                t("fragmentos", "snippets")
            ),
        )],
    );
    section(
        t("Tokens entregados", "Tokens delivered"),
        vec![line(
            Style::Metric,
            format!(
                "~{} ({} ~{} {})",
                lang.compact(p.tokens_out),
                t("promedio", "average"),
                lang.compact((p.tokens_out as f64 / q).round() as u64),
                t("por consulta", "per query")
            ),
        )],
    );
    section(
        t("Tokens evitados (estimado)", "Tokens avoided (estimate)"),
        vec![
            line(
                Style::Metric,
                format!("~{}", lang.compact(p.tokens_avoided)),
            ),
            line(
                Style::Note,
                t(
                    "archivo top de cada búsqueda no leído entero",
                    "top file of each search not read in full",
                ),
            ),
        ],
    );
    let lookups = p.cache_hit + p.cache_miss;
    section(
        t("Caché", "Cache"),
        vec![line(
            Style::Metric,
            match (p.cache_hit * 100 + lookups / 2).checked_div(lookups) {
                None => t("sin uso todavía", "not used yet"),
                Some(pct) => format!(
                    "{pct} % {} ({} {} {})",
                    t("aciertos", "hits"),
                    lang.compact(p.cache_hit),
                    t("de", "of"),
                    lang.compact(lookups)
                ),
            },
        )],
    );
    section(
        t("Índice", "Index"),
        vec![line(
            Style::Metric,
            if p.index_runs == 0 {
                t(
                    "sin actualizaciones (unicorn admin index)",
                    "no updates yet (unicorn admin index)",
                )
            } else {
                format!(
                    "{} {} · {} {}",
                    p.index_runs,
                    if p.index_runs == 1 {
                        t("actualización", "update")
                    } else {
                        t("actualizaciones", "updates")
                    },
                    lang.ms(p.index_ms / p.index_runs),
                    t("promedio", "average")
                )
            },
        )],
    );
    if !list.is_empty() {
        let rows = list
            .iter()
            .map(|(name, p)| {
                line(
                    Style::Metric,
                    format!(
                        "{name} · {} {} · {}",
                        lang.compact(p.queries),
                        t("consultas", "queries"),
                        date(p.last.max(p.since))
                    ),
                )
            })
            .collect();
        section(t("Proyectos", "Projects"), rows);
    }
    out
}

/// Arma la ventana: líneas listas para imprimir y dónde empieza el sprite (para animarlo).
fn layout(head_and_sections: &[Line], phrase: &str, term: Term, frame: Frame) -> Vec<String> {
    let header = 3.min(head_and_sections.len());
    let (head, body) = head_and_sections.split_at(header);
    let mut left: Vec<Line> = body.to_vec();
    let body_height = left.len();
    left.push(line(Style::Metric, ""));
    for d in DONATIONS {
        left.push(line(Style::Metric, d));
    }
    let mut out: Vec<String> = head.iter().map(|l| paint(l, term)).collect();
    let paint_left = |l: &Line| paint(l, term);
    if !term.truecolor {
        out.extend(left.iter().map(paint_left));
        return out;
    }
    const GAP: usize = 4;
    let right_width = SPRITE_WIDTH + 2;
    let mut right: Vec<String> = sprite_lines(frame);
    let phrase = wrap(phrase, right_width);
    right.push(String::new());
    right.extend(
        phrase
            .iter()
            .map(|p| paint(&line(Style::Note, p.as_str()), term)),
    );
    // a la derecha, centrado respecto de las secciones; solo cuentan las filas que comparten
    // línea con el unicornio (los links de abajo pueden ser más largos)
    let top = body_height.saturating_sub(right.len()) / 2;
    let shared = top..top + right.len();
    let left_width = left
        .iter()
        .enumerate()
        .filter(|(i, _)| shared.contains(i))
        .map(|(_, l)| width(&l.text))
        .max()
        .unwrap_or(0);
    if left_width + GAP + right_width <= term.width {
        let rows = left.len().max(top + right.len());
        for i in 0..rows {
            let l = left.get(i);
            let text = l.map_or(String::new(), paint_left);
            let pad = left_width.saturating_sub(l.map_or(0, |l| width(&l.text)));
            let r = i.checked_sub(top).and_then(|j| right.get(j));
            match r {
                Some(r) => out.push(format!("{text}{}{r}", " ".repeat(pad + GAP))),
                None => out.push(text),
            }
        }
    } else if term.width >= right_width {
        // arriba, como cabecera
        out.push(String::new());
        out.extend(right);
        out.extend(left.iter().map(paint_left));
    } else {
        out.extend(left.iter().map(paint_left));
    }
    out
}

fn phrase(lang: Lang) -> &'static str {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as usize ^ d.as_secs() as usize);
    let phrases = if lang.es { &PHRASES_ES } else { &PHRASES_EN };
    phrases[seed % phrases.len()]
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
    let es = Config::load(&a.path).is_ok_and(|c| c.ui.language == "es");
    let lang = Lang { es };
    let t = |es, en| lang.t(es, en).to_owned();
    let name = short_name(&stats::key(&root));
    if a.reset {
        let ok = stats::reset((!a.all).then_some(root.as_path()));
        return Ok(match (ok, a.all) {
            (false, _) => format!(
                "{}\n",
                t(
                    "No se pudieron reiniciar las estadísticas (¿otra ejecución las está usando?).",
                    "Could not reset the stats (is another run using them?)."
                )
            ),
            (true, true) => format!(
                "{}\n",
                t(
                    "Estadísticas de todos los proyectos reiniciadas.",
                    "Stats for every project reset."
                )
            ),
            (true, false) => format!(
                "{} {name} {}.\n",
                t("Estadísticas de", "Stats for"),
                t("reiniciadas", "reset")
            ),
        });
    }
    let data: Stats = match stats::file() {
        None => Stats::default(),
        Some(file) => match stats::load_from(&file) {
            Ok(s) => s,
            Err(e) => {
                return Ok(format!(
                    "{} {}: {e}\n",
                    t("No se pudo leer", "Could not read"),
                    file.display()
                ));
            }
        },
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
            t("todos los proyectos", "all projects"),
            data.projects.len()
        );
        (data.total(), scope, list)
    } else {
        let p = data
            .projects
            .get(&stats::key(&root))
            .cloned()
            .unwrap_or_default();
        (p, format!("{} {name}", t("proyecto", "project")), vec![])
    };
    if project.queries == 0 && project.index_runs == 0 {
        return Ok(format!(
            "{}\n",
            t(
                "Sin estadísticas todavía: se guardan a medida que usás unicorn.",
                "No stats yet: they are saved as you use unicorn."
            )
        ));
    }
    let lines = sections(&project, lang, &scope, &list);
    let phrase = phrase(lang);
    let term = detect();
    if !term.color {
        let mut s = layout(&lines, phrase, term, Frame::Still).join("\n");
        s.push('\n');
        return Ok(s);
    }
    show(&lines, phrase, term);
    Ok(String::new())
}

/// Imprime la ventana y, si entra en la pantalla, anima la mascota unos 2–3 s.
fn show(lines: &[Line], phrase: &str, term: Term) {
    let mut out = std::io::stdout().lock();
    let first = layout(lines, phrase, term, Frame::Still);
    let _ = writeln!(out, "{}", first.join("\n"));
    let _ = out.flush();
    if !term.truecolor || first.len() + 1 >= term.height {
        return;
    }
    let frames = [
        (Frame::Breath, 450),
        (Frame::Still, 450),
        (Frame::Blink, 160),
        (Frame::Still, 350),
        (Frame::Breath, 450),
        (Frame::Still, 0),
    ];
    let mut wait = 400;
    for (frame, next) in frames {
        std::thread::sleep(Duration::from_millis(wait));
        let view = layout(lines, phrase, term, frame);
        // volver al inicio de la ventana y redibujarla
        let _ = write!(out, "\x1b[{}F", view.len());
        for l in &view {
            let _ = writeln!(out, "{l}\x1b[K");
        }
        let _ = out.flush();
        wait = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_project() -> Project {
        Project {
            since: 1_764_633_600, // 2025-12-02
            last: 1_764_700_000,
            queries: 412,
            ms_total: 15_656,
            ms_hist: [0, 0, 0, 10, 100, 250, 40, 12, 0, 0, 0, 0, 0, 0, 0, 0],
            files: 1_730,
            parts: 2_513,
            tokens_out: 410_000,
            tokens_avoided: 1_900_000,
            searches: 229,
            tries_min: 1,
            tries_max: 3,
            tries_cur: 1,
            cache_hit: 300,
            cache_miss: 120,
            index_runs: 12,
            index_ms: 16_800,
            ..Project::default()
        }
    }

    fn term(width: usize) -> Term {
        Term {
            color: true,
            truecolor: true,
            width,
            height: 200,
        }
    }

    fn strip(s: &str) -> String {
        regex::Regex::new("\x1b\\[[0-9;]*[A-Za-z]")
            .unwrap()
            .replace_all(s, "")
            .into_owned()
    }

    #[test]
    fn sections_read_well_in_both_languages() {
        let p = sample_project();
        let es: Vec<String> = sections(&p, Lang { es: true }, "proyecto x", &[])
            .into_iter()
            .map(|l| l.text)
            .collect();
        let es = es.join("\n");
        assert!(es.contains("desde 2025-12-02"), "{es}");
        assert!(es.contains("412 en 229 búsquedas"), "{es}");
        assert!(
            es.contains("1,8 intentos por búsqueda (mín 1, máx 3)"),
            "{es}"
        );
        assert!(es.contains("38 ms promedio · p95 ≤ 100 ms"), "{es}");
        assert!(es.contains("~410 k"), "{es}");
        assert!(es.contains("~1,9 M"), "{es}");
        assert!(es.contains("71 % aciertos"), "{es}");
        assert!(es.contains("12 actualizaciones · 1,4 s promedio"), "{es}");
        let en: Vec<String> = sections(&p, Lang { es: false }, "project x", &[])
            .into_iter()
            .map(|l| l.text)
            .collect();
        let en = en.join("\n");
        assert!(
            en.contains("1.8 tries per search") && !en.contains("búsqueda"),
            "{en}"
        );
    }

    #[test]
    fn text_is_never_cut_and_the_pet_moves_or_hides() {
        let p = sample_project();
        let lines = sections(&p, Lang { es: true }, "proyecto unicorn", &[]);
        let ph = PHRASES_ES[12];
        let plain: Vec<String> = lines.iter().map(|l| l.text.clone()).collect();
        for w in [20, 60, 80, 120] {
            let view = layout(&lines, ph, term(w), Frame::Still);
            let text = view.iter().map(|l| strip(l)).collect::<Vec<_>>().join("\n");
            for l in plain.iter().chain(
                DONATIONS
                    .iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .iter(),
            ) {
                assert!(text.contains(l.as_str()), "ancho {w}: falta {l:?}");
            }
            let has_pet = text.contains('▀');
            let side = view
                .iter()
                .any(|l| strip(l).contains("Consultas") && strip(l).contains('▀'))
                || view.iter().any(|l| {
                    let s = strip(l);
                    s.contains('▀') && s.chars().any(char::is_alphabetic)
                });
            match w {
                20 => assert!(!has_pet, "ancho 20"),
                60 => assert!(has_pet && !side, "ancho 60: arriba"),
                _ => assert!(has_pet && side, "ancho {w}: a la derecha"),
            }
            // la frase sale con la mascota, en un solo idioma
            assert_eq!(text.contains("justificar algo"), has_pet, "ancho {w}");
            assert!(!text.contains("justify"));
        }
    }

    #[test]
    fn redirected_output_is_plain_text_with_donations_and_no_pet() {
        let p = sample_project();
        let lines = sections(&p, Lang { es: false }, "project x", &[]);
        let view = layout(&lines, PHRASES_EN[0], Term::plain(), Frame::Still).join("\n");
        assert!(!view.contains('\x1b') && !view.contains('▀'), "{view}");
        assert!(view.ends_with(DONATIONS[1]), "{view}");
        assert!(view.contains(&format!("\n\n{}", DONATIONS[0])));
    }

    #[test]
    fn frames_keep_the_sprite_size() {
        for f in [Frame::Still, Frame::Breath, Frame::Blink] {
            let rows = frame_rows(f);
            assert_eq!(rows.len(), 26);
            assert!(rows.iter().all(|r| r.len() == SPRITE_WIDTH));
            assert_eq!(sprite_lines(f).len(), 13);
        }
        assert!(!frame_rows(Frame::Blink).concat().contains(&b'#'));
        assert_ne!(frame_rows(Frame::Breath), frame_rows(Frame::Still));
        // las patas no se mueven
        assert_eq!(frame_rows(Frame::Breath)[25], frame_rows(Frame::Still)[25]);
    }

    #[test]
    fn phrases_match_by_language_and_wrap_by_words() {
        assert_eq!(PHRASES_ES.len(), PHRASES_EN.len());
        for p in PHRASES_ES.iter().chain(&PHRASES_EN) {
            let lines = wrap(p, SPRITE_WIDTH + 2);
            assert!((1..=5).contains(&lines.len()), "{p}");
            assert!(
                lines.iter().all(|l| width(l) <= SPRITE_WIDTH + 2),
                "{lines:?}"
            );
            assert_eq!(lines.join(" ").replace('\n', " "), p.replace('\n', " "));
        }
        assert_eq!(wrap(PHRASES_ES[12], 200).len(), 2);
    }

    #[test]
    fn numbers_and_dates() {
        let es = Lang { es: true };
        assert_eq!(es.compact(412), "412");
        assert_eq!(es.compact(4_200), "4,2 k");
        assert_eq!(es.compact(410_000), "410 k");
        assert_eq!(es.compact(1_900_000), "1,9 M");
        assert_eq!(Lang { es: false }.compact(1_900_000), "1.9 M");
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_764_633_600), "2025-12-02");
        assert_eq!(short_name("C:/Users/x/Desarrollo/unicorn"), "unicorn");
    }
}
