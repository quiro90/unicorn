//! Extracción en Markdown: el modelo escribe una memoria breve (un `#` por tema y una línea por
//! idea con el estado en que quedó) y Unicorn ordena después, sin LLM: lee la estructura,
//! controla que lo escrito entre comillas invertidas esté en la conversación y agrupa por tema
//! con Blink. Fecha, hora, sesión y agente los pone Unicorn desde el historial: un modelo chico
//! los inventaría.
//!
//! Las instrucciones son cortas a propósito: un modelo chico ya recibe miles de palabras de
//! conversación, cada regla de más le cuesta atención y cada palabra que escribe cuesta tiempo
//! (escribe unas 20 veces más lento de lo que lee). Valen para cualquier charla, no solo de
//! código.
use serde::Serialize;

use crate::tokenize::fold;

/// Instrucciones (en inglés; la respuesta va en el idioma del usuario, ver [`prompt`]). La salida
/// no marca quién dijo qué: con `>` / `>>` o `user:` / `ai:` un modelo de 2B atribuía mal o
/// copiaba los turnos enteros. Lo que importa para la memoria es en qué quedó cada idea. Sin
/// «propuesto»: con ese estado el modelo guardaba «el usuario propuso…» y llamaba decisión a
/// explicaciones y observaciones; una idea que vale guardar se decidió, se hizo, se descartó o
/// quedó pendiente.
pub const PROMPT: &str = "Extract the knowledge from this conversation between a user and an AI assistant.
Keep only the essentials; write names, commands, paths and key numbers exactly, in `backticks`.
Use one # per topic and one short line per central idea, saying whether it was decided, done, discarded or left pending. Only concrete facts: skip opinions, greetings, digressions, repetition and irrelevant details.

# <topic>
- <idea>

End with: Tags: <general key words of the whole conversation>
If nothing is worth remembering, reply: nothing";

/// Las instrucciones con el idioma en que tienen que salir las notas. «Use the language of the
/// conversation» no alcanzaba: con respuestas de la IA o documentos en inglés, Gemma escribía
/// notas en inglés de charlas en español. Por eso Unicorn detecta el idioma del usuario y lo
/// nombra; si no lo reconoce, pide el de los mensajes del usuario.
pub fn prompt(user_text: &str) -> String {
    let language = match language(user_text) {
        Some(name) => format!("Write every topic, line and tag in {name}."),
        None => "Write in the language of the user's messages.".to_owned(),
    };
    format!("{PROMPT}\n{language}")
}

/// Palabras muy frecuentes de cada idioma (ya plegadas). Sin las que comparten (`no`, `a`).
const SPANISH: &[&str] = &[
    "de", "la", "que", "el", "en", "y", "los", "se", "del", "las", "un", "por", "con", "una",
    "para", "es", "lo", "como", "mas", "pero", "esto", "esta", "hay", "si", "ya", "tambien",
];
const ENGLISH: &[&str] = &[
    "the", "of", "and", "to", "is", "it", "that", "for", "you", "with", "this", "are", "be", "not",
    "what", "how", "can", "do", "we", "should",
];
/// Coincidencias mínimas para decidir, y cuántas veces más tiene que tener un idioma que el otro.
const MIN_HITS: usize = 5;
const MAJORITY: usize = 2;

/// Español o inglés según lo que escribió el usuario; `None` si es poco texto, mezclado u otro
/// idioma.
pub fn language(user_text: &str) -> Option<&'static str> {
    let (mut es, mut en) = (0, 0);
    // `tokenize` descarta las palabras cortas, que son justo las que dicen el idioma
    let folded = fold(user_text);
    for word in folded.split(|c: char| !c.is_alphanumeric()) {
        es += usize::from(SPANISH.contains(&word));
        en += usize::from(ENGLISH.contains(&word));
    }
    if es + en < MIN_HITS {
        return None;
    }
    if es >= MAJORITY * en.max(1) {
        Some("Spanish")
    } else if en >= MAJORITY * es.max(1) {
        Some("English")
    } else {
        None
    }
}

/// Un tema extraído (`#`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Note {
    pub title: String,
    /// Una idea por línea, sin viñeta.
    pub lines: Vec<String>,
    pub tags: Vec<String>,
    /// Fragmentos entre comillas invertidas.
    pub code: usize,
    /// Los que no están en la conversación (inventados o mal copiados).
    pub unverified: Vec<String>,
}

/// Lee la respuesta del modelo. Sin `#`, todo queda como un tema sin título; con `nothing`,
/// ninguno. Descarta lo que repite la plantilla del prompt (`# <topic>`, `- <idea>`).
pub fn parse(markdown: &str) -> Vec<Note> {
    let text = super::transcript::strip_tagged(markdown, "think");
    let text = text.trim().trim_matches('`').trim();
    if text.is_empty() || matches!(normalize(text).as_str(), "nothing" | "nada") {
        return vec![];
    }
    let mut notes: Vec<Note> = Vec::new();
    // tags que llegaron antes de cualquier título
    let mut loose_tags: Vec<String> = Vec::new();
    // un bloque de código (a veces el modelo copia un prompt o un comando largo) no es una idea:
    // sus líneas y las cercas se saltean
    let mut in_code = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if line.is_empty() || in_code {
            continue;
        }
        if let Some(rest) = tag_line(line) {
            // pueden venir al final de todo o por tema: cada tema junta los suyos
            let target = match notes.last_mut() {
                Some(n) => &mut n.tags,
                None => &mut loose_tags,
            };
            for tag in split_tags(rest) {
                if !target.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    target.push(tag);
                }
            }
            continue;
        }
        if let Some(title) = heading(line) {
            notes.push(Note {
                title: title.to_owned(),
                ..Note::default()
            });
            continue;
        }
        // viñetas, citas o `##` sueltos: la línea vale igual
        let text = without_markers(line);
        if text.is_empty() || is_template(text) {
            continue;
        }
        if notes.is_empty() {
            notes.push(Note::default());
        }
        notes
            .last_mut()
            .expect("hay una nota")
            .lines
            .push(text.to_owned());
    }
    notes.retain(|n| !is_template(&n.title) && (!n.title.is_empty() || !n.lines.is_empty()));
    for note in &mut notes {
        note.title = note.title.trim_matches(['<', '>']).trim().to_owned();
    }
    // los tags del final son de toda la conversación: valen para cada tema que no trajo los suyos
    let shared = notes.last().map(|n| n.tags.clone()).unwrap_or_default();
    for note in &mut notes {
        // un tag entre `<…>` es siempre un eco de una plantilla, aunque sea de un prompt viejo
        // citado en la conversación
        let placeholder = |t: &String| t.starts_with('<') && t.ends_with('>');
        note.tags.retain(|t| !placeholder(t));
        if note.tags.is_empty() {
            note.tags = shared.iter().filter(|t| !placeholder(t)).cloned().collect();
        }
        for tag in &loose_tags {
            if !note.tags.contains(tag) {
                note.tags.push(tag.clone());
            }
        }
    }
    notes
}

/// Controla que cada fragmento entre comillas invertidas esté en `source` (el texto que leyó
/// el modelo), sin importar mayúsculas ni puntuación.
pub fn verify(notes: &mut [Note], source: &str) {
    let haystack = normalize(source);
    for note in notes {
        // sin letras ni números (`>`, `@'...'@`) no hay nada que comparar sin puntuación
        let spans: Vec<(String, String)> = note
            .lines
            .iter()
            .flat_map(|l| code_spans(l))
            .map(|s| (normalize(&s), s))
            .filter(|(wanted, _)| !wanted.is_empty())
            .collect();
        note.code = spans.len();
        note.unverified = spans
            .into_iter()
            .filter(|(wanted, _)| !haystack.contains(wanted))
            .map(|(_, s)| s)
            .collect();
    }
}

/// Palabras guardadas de las notas (lo que queda después de destilar).
pub fn words(notes: &[Note]) -> usize {
    let w = super::block::words;
    notes
        .iter()
        .map(|n| w(&n.title) + n.lines.iter().map(|l| w(l)).sum::<usize>())
        .sum()
}

/// La nota como texto, con la fecha y hora que pone Unicorn si la hay (para mostrarla); sin
/// ella, para su vector.
pub fn render(note: &Note, when: Option<&str>) -> String {
    let mut out = format!("# {}\n", note.title);
    if let Some(when) = when {
        out.push_str(&format!("## {when}\n"));
    }
    for l in &note.lines {
        out.push_str(&format!("- {l}\n"));
    }
    if !note.tags.is_empty() {
        out.push_str(&format!("Tags: {}\n", note.tags.join(", ")));
    }
    if !note.unverified.is_empty() {
        out.push_str(&format!(
            "<!-- not in the conversation: {} -->\n",
            note.unverified.join(", ")
        ));
    }
    out
}

/// `2026-12-04T13:05:00Z` → `04/12/26 13:05 UTC`.
pub fn when(at: &str) -> Option<String> {
    let (y, m, d, time) = (
        at.get(2..4)?,
        at.get(5..7)?,
        at.get(8..10)?,
        at.get(11..16)?,
    );
    Some(format!("{d}/{m}/{y} {time} UTC"))
}

/// Solo `#` abre un tema; un `##` queda como una línea más del tema.
fn heading(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    (hashes == 1)
        // `# #Título`: algunos modelos escriben el título como hashtag
        .then(|| line[1..].trim().trim_start_matches('#').trim())
        .filter(|t| !t.is_empty())
}

/// La línea sin los marcadores del comienzo (`-`, `>`, `#`, `* `). Un `*` es viñeta solo si lo
/// sigue un espacio: así la negrita que abre la idea (`**Decidido:**`) queda entera.
fn without_markers(line: &str) -> &str {
    let mut text = line.trim();
    loop {
        let rest = text.trim_start_matches(['-', '>', '#', ' ']);
        let rest = rest.strip_prefix("* ").unwrap_or(rest);
        if rest == text {
            break;
        }
        text = rest;
    }
    // solo asteriscos (`***`, `*`): un separador, no una idea
    if text.trim_matches('*').is_empty() {
        return "";
    }
    text
}

/// La plantilla repetida tal cual (`<topic>`): pasa cuando la conversación contiene el prompt.
/// Un título propio entre `<…>` no lo es.
fn is_template(text: &str) -> bool {
    let t = text.trim();
    t.starts_with('<') && t.ends_with('>') && PROMPT.contains(t)
}

/// `Tags: a, b` o `Etiquetas: a, b` (con o sin negrita, en cualquier mayúscula; Qwen a veces lo
/// escribe como título, `# Tags: …`).
fn tag_line(line: &str) -> Option<&str> {
    let plain = line.trim_start_matches(['*', '_', '-', '#', ' ']);
    let lower = plain.to_lowercase();
    ["tags:", "etiquetas:"]
        .iter()
        .find(|p| lower.starts_with(*p))
        .map(|p| plain[p.len()..].trim_start_matches(['*', '_', ' ']))
}

fn split_tags(text: &str) -> Vec<String> {
    text.split([',', ';'])
        .map(|t| {
            t.trim()
                .trim_matches(['#', '*', '`', '\'', '"', '.'])
                .trim()
        })
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

fn code_spans(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Texto comparable: sin tildes ni mayúsculas, solo letras y números separados por un espacio.
pub(super) fn normalize(text: &str) -> String {
    let folded = fold(text);
    let mut out = String::with_capacity(folded.len());
    for c in folded.chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str = "# Programación Rust\n\
        - Se propusieron `iced` y `egui`; se eligió `egui`.\n\
        * Se corrió `cargo add egui-nuevo`.\n\
        Queda pendiente el tema oscuro.\n\
        # Release\n\
        - Se subió la versión a `0.4.3`; se habló de `>` y `>>`.\n\
        # **Tags:** rust, ui, 'release', <key words>\n";

    #[test]
    fn topics_lines_and_shared_tags_are_read() {
        let notes = parse(REPLY);
        assert_eq!(notes.len(), 2);
        let n = &notes[0];
        assert_eq!(n.title, "Programación Rust");
        assert_eq!(n.lines.len(), 3);
        assert_eq!(n.lines[2], "Queda pendiente el tema oscuro.");
        // los tags del final valen para los dos temas
        assert_eq!(n.tags, vec!["rust", "ui", "release"]);
        assert_eq!(notes[1].tags, n.tags);
    }

    #[test]
    fn backticks_are_checked_against_the_conversation() {
        let mut notes = parse(REPLY);
        verify(
            &mut notes,
            "user: ¿Iced o egui? ai: Probemos EGUI. version 0.4.3",
        );
        assert_eq!(notes[0].code, 4);
        assert_eq!(notes[0].unverified, vec!["cargo add egui-nuevo"]);
        assert!(notes[1].unverified.is_empty());
        let md = render(&notes[0], when("2026-12-04T10:00:00Z").as_deref());
        assert!(md.starts_with("# Programación Rust\n## 04/12/26 10:00 UTC\n- Se propusieron"));
        assert!(md.contains("not in the conversation: cargo add egui-nuevo"));
    }

    #[test]
    fn code_blocks_are_not_ideas() {
        let notes = parse(
            "# Prompt\n- Se propuso esta estructura:\n```\nExtract the knowledge\n```\n- Se eligió.",
        );
        assert_eq!(
            notes[0].lines,
            vec!["Se propuso esta estructura:", "Se eligió."]
        );
    }

    #[test]
    fn markers_are_dropped_but_the_bold_that_opens_an_idea_stays() {
        let notes = parse(
            "# Tema\n- **Decidido:** usar X\n* **Hecho:** Y\n- idea\n* idea\n> idea\n## idea\n-idea\n---\n***\n-",
        );
        assert_eq!(
            notes[0].lines,
            vec![
                "**Decidido:** usar X",
                "**Hecho:** Y",
                "idea",
                "idea",
                "idea",
                "idea",
                "idea"
            ]
        );
    }

    #[test]
    fn the_prompt_names_the_language_of_the_user() {
        let es = "¿Cómo quedó el prompt? Quiero que las notas estén en el idioma de la charla y que no se pierda nada.";
        assert_eq!(language(es), Some("Spanish"));
        assert!(prompt(es).ends_with("Write every topic, line and tag in Spanish."));
        let en = "How should we store the notes? I think that SQLite is the right choice for this.";
        assert_eq!(language(en), Some("English"));
        // poco texto u otro idioma: el del usuario, sin nombrarlo
        assert_eq!(language("ok"), None);
        assert!(prompt("Wie geht es dir heute").ends_with("the language of the user's messages."));
        assert!(prompt(es).starts_with(PROMPT));
    }

    #[test]
    fn nothing_reasoning_and_the_template_are_dropped() {
        assert!(parse("Nothing.").is_empty());
        assert!(parse("nada").is_empty());
        assert!(parse("<think>hmm</think>\nnothing").is_empty());
        let notes = parse(
            "# <topic>\n- <idea>\n# #<Real>\n- <idea>\n- algo\n\
             Etiquetas: <general key words of the whole conversation>, x",
        );
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].title, "Real");
        assert_eq!(notes[0].lines, vec!["algo"]);
        assert_eq!(notes[0].tags, vec!["x"]);
        let loose = parse("Solo texto sin títulos.");
        assert_eq!(loose[0].lines[0], "Solo texto sin títulos.");
    }
}
