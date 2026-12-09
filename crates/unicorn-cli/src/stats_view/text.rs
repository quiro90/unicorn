//! Textos de la ventana: idioma, números, fechas, ancho y ajuste de línea, frases y links.
use std::time::{SystemTime, UNIX_EPOCH};

use unicorn_core::stats::Kind;

/// Links de donación: siempre al final, también en texto plano.
pub(super) const DONATIONS: [&str; 2] = [
    "☕ https://cafecito.app/juanquiroga",
    "💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE",
];

/// Frases del usuario (spec `unicorn-stats`, paso 04); se muestra una al azar.
pub(super) const PHRASES_ES: [&str; 13] = [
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

pub(super) const PHRASES_EN: [&str; 13] = [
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

/// Idioma de la ventana (`[ui] language`): español o inglés, nunca los dos juntos.
#[derive(Clone, Copy)]
pub(super) struct Lang {
    pub(super) es: bool,
}

impl Lang {
    pub(super) fn t(self, es: &'static str, en: &'static str) -> &'static str {
        if self.es { es } else { en }
    }

    /// Un decimal, con coma en español.
    pub(super) fn dec(self, x: f64) -> String {
        let s = format!("{x:.1}");
        if self.es { s.replace('.', ",") } else { s }
    }

    /// `412`, `4,2 k`, `410 k`, `1,9 M`.
    pub(super) fn compact(self, n: u64) -> String {
        let n_f = n as f64;
        match n {
            0..1_000 => n.to_string(),
            1_000..10_000 => format!("{} k", self.dec(n_f / 1e3)),
            10_000..1_000_000 => format!("{} k", (n_f / 1e3).round()),
            1_000_000..10_000_000 => format!("{} M", self.dec(n_f / 1e6)),
            _ => format!("{} M", (n_f / 1e6).round()),
        }
    }

    pub(super) fn ms(self, ms: u64) -> String {
        if ms < 1_000 {
            format!("{ms} ms")
        } else {
            format!("{} s", self.dec(ms as f64 / 1e3))
        }
    }

    /// Nombre de un tipo de llamada de las estadísticas.
    pub(super) fn kind(self, kind: Kind) -> &'static str {
        match kind {
            Kind::Search => self.t("búsqueda", "search"),
            Kind::List => self.t("listado", "list"),
            Kind::Read => self.t("lectura", "read"),
            Kind::Document => self.t("documento", "document"),
            Kind::Web => "web",
            Kind::Other => self.t("otros", "other"),
            Kind::Hook => self.t("salidas de la IA", "AI outputs"),
        }
    }

    /// Una frase al azar en este idioma (semilla con la hora, sin crate de azar).
    pub(super) fn phrase(self) -> &'static str {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as usize ^ d.as_secs() as usize);
        let phrases = if self.es { &PHRASES_ES } else { &PHRASES_EN };
        phrases[seed % phrases.len()]
    }
}

/// `AAAA-MM-DD` (UTC) de segundos desde 1970.
pub(super) fn date(secs: u64) -> String {
    use unicorn_core::calendar;
    calendar::date(calendar::day_of(secs as i64))
}

/// Columnas que ocupa un texto sin secuencias de escape (los emoji ocupan 2).
pub(super) fn width(s: &str) -> usize {
    s.chars()
        .map(|c| {
            let u = c as u32;
            if u >= 0x1F300 || u == 0x2615 { 2 } else { 1 }
        })
        .sum()
}

/// Parte `text` en líneas de hasta `max` columnas, por palabras (respeta los `\n`).
pub(super) fn wrap(text: &str, max: usize) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_match_by_language_and_wrap_by_words() {
        const RIGHT: usize = 30;
        assert_eq!(PHRASES_ES.len(), PHRASES_EN.len());
        for p in PHRASES_ES.iter().chain(&PHRASES_EN) {
            let lines = wrap(p, RIGHT);
            assert!((1..=5).contains(&lines.len()), "{p}");
            assert!(lines.iter().all(|l| width(l) <= RIGHT), "{lines:?}");
            assert_eq!(lines.join(" "), p.replace('\n', " "));
        }
        // el salto pedido en la frase 13 se respeta aunque entre en una línea
        assert_eq!(wrap(PHRASES_ES[12], 200).len(), 2);
        let es = Lang { es: true }.phrase();
        assert!(PHRASES_ES.contains(&es) && !PHRASES_EN.contains(&es));
        assert!(PHRASES_EN.contains(&Lang { es: false }.phrase()));
    }

    #[test]
    fn numbers_dates_and_widths() {
        let es = Lang { es: true };
        assert_eq!(es.compact(412), "412");
        assert_eq!(es.compact(4_200), "4,2 k");
        assert_eq!(es.compact(410_000), "410 k");
        assert_eq!(es.compact(1_900_000), "1,9 M");
        assert_eq!(Lang { es: false }.compact(1_900_000), "1.9 M");
        assert_eq!((es.ms(38), es.ms(1_400)), ("38 ms".into(), "1,4 s".into()));
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_764_633_600), "2025-12-02");
        assert_eq!((width("ab"), width("☕ x"), width("💌")), (2, 4, 2));
    }
}
