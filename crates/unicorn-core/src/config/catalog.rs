//! Lo ajustable de `unicorn.toml`: cada clave numérica con su rango y dónde la muestra el
//! Manager, el catálogo con valores por defecto y actuales, y las reglas de valor.
use anyhow::{Context, Result, bail};
use serde::Serialize;

use super::*;

impl Config {
    /// Cada clave numérica ajustable (`sección.clave`) con su valor, en el orden de [`BOUNDS`].
    pub fn numbers(&self) -> Vec<(&'static str, f64)> {
        let (o, s, r, m, w, c) = (
            &self.output,
            &self.search,
            &self.recall,
            &self.semantic,
            &self.web.limits,
            &self.sessions_cloud,
        );
        let n = |v: usize| v as f64;
        vec![
            ("output.max_candidates", n(o.max_candidates)),
            ("output.min_tokens", n(o.min_tokens)),
            ("output.max_tokens", n(o.max_tokens)),
            ("output.search_high_percent", n(o.search_high_percent)),
            ("output.search_rest_percent", n(o.search_rest_percent)),
            ("output.list_percent", n(o.list_percent)),
            ("output.related_tokens", n(o.related_tokens)),
            ("output.related_max", n(o.related_max)),
            ("search.test_weight", weight(s.test_weight)),
            ("search.noise_weight", weight(s.noise_weight)),
            ("search.docs_weight", weight(s.docs_weight)),
            ("search.omit_unrelated_from", n(s.omit_unrelated_from)),
            ("strikes.empty", f64::from(self.strikes.empty)),
            ("strikes.weak", f64::from(self.strikes.weak)),
            ("semantic.candidates", n(m.candidates)),
            ("semantic.timeout_secs", m.timeout.as_secs_f64()),
            ("semantic.idle_minutes", m.idle_minutes as f64),
            ("search.max_files", n(s.max_files)),
            ("run.max_lines", n(self.run.max_lines)),
            ("run.timeout_secs", self.run.timeout.as_secs_f64()),
            ("web.top", n(w.top)),
            ("web.suggestions", n(w.suggestions)),
            ("web.footer_tokens", n(w.footer_tokens)),
            ("web.log_limit", n(w.log_limit)),
            ("web.answer_tokens", n(w.answer_tokens)),
            ("web.answer_top", n(w.answer_top)),
            ("web.answer_suggestions", n(w.answer_suggestions)),
            ("web.answer_content_tokens", n(w.answer_content_tokens)),
            ("web.candidates", n(w.candidates)),
            ("web.api_penalty_minutes", n(w.api_penalty_minutes)),
            ("web.api_quota_hours", n(w.api_quota_hours)),
            ("web.timeout_secs", w.timeout.as_secs_f64()),
            ("web.page_bytes", n(w.page_bytes)),
            ("output.often_used_max", n(o.often_used_max)),
            ("memory.relations_mb", self.memory.relations_mb as f64),
            ("memory.recent_secs", self.memory.recent_secs as f64),
            ("recall.points", n(r.points)),
            ("recall.extracts", n(r.extracts)),
            ("sessions_cloud.response_secs", c.response_secs as f64),
            ("sessions_cloud.penalty_minutes", n(c.penalty_minutes)),
            ("sessions_cloud.quota_hours", n(c.quota_hours)),
        ]
    }
}

/// Un peso `f32` como lo escribió la persona (`0.6`, no `0.6000000238`).
fn weight(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 1000.0
}

/// Una clave numérica ajustable: dónde la muestra el Manager, su unidad, su rango y su paso.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bound {
    pub key: &'static str,
    /// Pestaña (`search`, `web` o `memory`) y grupo dentro de ella. El Manager junta en un
    /// grupo solo las claves seguidas: las de un mismo grupo van juntas.
    pub tab: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    /// Admite decimales.
    pub float: bool,
    /// Los valores válidos son múltiplos de este paso; el Manager avanza de a uno.
    pub step: f64,
}

impl Bound {
    /// El mismo rango con otro paso.
    const fn by(self, step: f64) -> Bound {
        Bound { step, ..self }
    }

    /// `value` es un múltiplo del paso (con margen para el redondeo de `f32`).
    pub fn fits_step(&self, value: f64) -> bool {
        let steps = value / self.step;
        (steps - steps.round()).abs() < 1e-6
    }
}

/// Un entero, de a 1.
const fn int(
    key: &'static str,
    tab: &'static str,
    group: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
) -> Bound {
    Bound {
        key,
        tab,
        group,
        unit,
        min,
        max,
        float: false,
        step: 1.0,
    }
}

/// Un decimal, de a 0,5 (veces un tope, segundos); los pesos y los umbrales finos usan
/// [`Bound::by`].
const fn float(
    key: &'static str,
    tab: &'static str,
    group: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
) -> Bound {
    Bound {
        key,
        tab,
        group,
        unit,
        min,
        max,
        float: true,
        step: 0.5,
    }
}

/// Rangos de lo ajustable. Los pesos internos calibrados con `admin eval` (BM25F, bonos, MMR,
/// umbrales) no están: cambiarlos rompe las mediciones.
pub const BOUNDS: &[Bound] = &[
    int(
        "output.max_candidates",
        "search",
        "output",
        "results",
        1.0,
        30.0,
    ),
    int(
        "output.min_tokens",
        "search",
        "output",
        "tokens",
        200.0,
        3000.0,
    )
    .by(100.0),
    int(
        "output.max_tokens",
        "search",
        "output",
        "tokens",
        1500.0,
        16000.0,
    )
    .by(500.0),
    int(
        "output.search_high_percent",
        "search",
        "output",
        "percent",
        10.0,
        80.0,
    )
    .by(5.0),
    int(
        "output.search_rest_percent",
        "search",
        "output",
        "percent",
        0.0,
        50.0,
    )
    .by(5.0),
    int(
        "output.list_percent",
        "search",
        "output",
        "percent",
        10.0,
        90.0,
    )
    .by(5.0),
    int(
        "output.related_tokens",
        "search",
        "extras",
        "tokens",
        0.0,
        600.0,
    ),
    int(
        "output.related_max",
        "search",
        "extras",
        "results",
        0.0,
        6.0,
    ),
    float("search.test_weight", "search", "noise", "weight", 0.1, 1.0).by(0.05),
    float("search.noise_weight", "search", "noise", "weight", 0.1, 1.0).by(0.05),
    float("search.docs_weight", "search", "noise", "weight", 0.1, 1.0).by(0.05),
    int(
        "search.omit_unrelated_from",
        "search",
        "noise",
        "files",
        1.0,
        20.0,
    ),
    int("strikes.empty", "search", "strikes", "searches", 1.0, 10.0),
    int("strikes.weak", "search", "strikes", "searches", 1.0, 10.0),
    int(
        "semantic.candidates",
        "search",
        "semantic",
        "results",
        10.0,
        90.0,
    ),
    float(
        "semantic.timeout_secs",
        "search",
        "semantic",
        "secs",
        2.0,
        60.0,
    ),
    // más de 10 minutos no: los modelos ocupan ~330 MB mientras el daemon vive
    int(
        "semantic.idle_minutes",
        "search",
        "semantic",
        "minutes",
        0.0,
        10.0,
    ),
    int("search.max_files", "search", "run", "files", 50.0, 2000.0),
    int("run.max_lines", "search", "run", "lines", 500.0, 50000.0),
    float("run.timeout_secs", "search", "run", "secs", 5.0, 120.0),
    int("web.top", "web", "web", "results", 1.0, 10.0),
    int("web.suggestions", "web", "web", "results", 0.0, 15.0),
    int("web.footer_tokens", "web", "web", "tokens", 0.0, 300.0),
    int("web.log_limit", "web", "web", "entries", 0.0, 500.0),
    int(
        "web.answer_tokens",
        "web",
        "answers",
        "tokens",
        300.0,
        6000.0,
    )
    .by(100.0),
    int("web.answer_top", "web", "answers", "results", 0.0, 5.0),
    int(
        "web.answer_suggestions",
        "web",
        "answers",
        "results",
        0.0,
        15.0,
    ),
    int(
        "web.answer_content_tokens",
        "web",
        "answers",
        "tokens",
        100.0,
        2000.0,
    ),
    int("web.candidates", "web", "sources", "results", 1.0, 20.0),
    int(
        "web.api_penalty_minutes",
        "web",
        "sources",
        "minutes",
        1.0,
        1440.0,
    ),
    int("web.api_quota_hours", "web", "sources", "hours", 1.0, 168.0),
    float("web.timeout_secs", "web", "sources", "secs", 1.0, 30.0),
    int(
        "web.page_bytes",
        "web",
        "sources",
        "bytes",
        65536.0,
        8_388_608.0,
    )
    // de a 64 KB: el Manager la muestra en KB
    .by(65536.0),
    int(
        "output.often_used_max",
        "memory",
        "files",
        "files",
        0.0,
        6.0,
    ),
    int(
        "memory.relations_mb",
        "memory",
        "files",
        "mb",
        *RELATIONS_MB.start() as f64,
        *RELATIONS_MB.end() as f64,
    ),
    int("memory.recent_secs", "memory", "files", "secs", 30.0, 900.0),
    int("recall.points", "memory", "recall", "results", 1.0, 40.0),
    int("recall.extracts", "memory", "recall", "results", 0.0, 20.0),
    int(
        "sessions_cloud.response_secs",
        "memory",
        "cloud",
        "secs",
        3.0,
        60.0,
    ),
    int(
        "sessions_cloud.penalty_minutes",
        "memory",
        "cloud",
        "minutes",
        1.0,
        1440.0,
    ),
    int(
        "sessions_cloud.quota_hours",
        "memory",
        "cloud",
        "hours",
        1.0,
        168.0,
    ),
];

/// Una entrada del catálogo que lee el Manager (`unicorn settings`): lo ajustable con su rango,
/// su valor por defecto y el del archivo del usuario.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Setting {
    pub key: &'static str,
    pub tab: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    /// `int`, `float` o `globs`.
    pub kind: &'static str,
    /// Rango del valor; en `globs`, cuántos patrones como mucho.
    pub min: f64,
    pub max: f64,
    /// Paso del valor; en `globs`, 1.
    pub step: f64,
    pub default: serde_json::Value,
    pub value: serde_json::Value,
}

/// El catálogo con los valores de `cfg`, en el orden de [`BOUNDS`], con las exclusiones justo
/// después de la prioridad por tipo de archivo (`noise`): las dos deciden qué archivos entran.
pub fn catalog(cfg: &Config) -> Vec<Setting> {
    let defaults = Config::default().numbers();
    let json = |b: &Bound, v: f64| {
        if b.float {
            serde_json::json!(v)
        } else {
            serde_json::json!(v as i64)
        }
    };
    let mut out: Vec<Setting> = BOUNDS
        .iter()
        .zip(defaults)
        .zip(cfg.numbers())
        .map(|((b, (_, default)), (_, value))| Setting {
            key: b.key,
            tab: b.tab,
            group: b.group,
            unit: b.unit,
            kind: if b.float { "float" } else { "int" },
            min: b.min,
            max: b.max,
            step: b.step,
            default: json(b, default),
            value: json(b, value),
        })
        .collect();
    let after_noise = out
        .iter()
        .rposition(|s| s.group == "noise")
        .map_or(out.len(), |i| i + 1);
    out.insert(
        after_noise,
        Setting {
            key: "search.exclude",
            tab: "search",
            group: "exclude",
            unit: "globs",
            kind: "globs",
            min: 0.0,
            max: MAX_EXCLUDE as f64,
            step: 1.0,
            default: serde_json::json!(Search::default().exclude),
            value: serde_json::json!(cfg.search.exclude),
        },
    );
    out
}

/// El rango de `key`.
pub fn bound(key: &str) -> Option<&'static Bound> {
    BOUNDS.iter().find(|b| b.key == key)
}

/// `5`, no `5.0`; `0.1` tal cual.
pub(super) fn number_text(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        v.to_string()
    }
}

/// Las exclusiones son líneas de `.gitignore`: como mucho [`MAX_EXCLUDE`], no vacías y válidas.
pub(super) fn validate_exclude(globs: &[String]) -> Result<()> {
    if globs.len() > MAX_EXCLUDE {
        bail!("search.exclude takes at most {MAX_EXCLUDE} patterns");
    }
    let mut builder = ignore::gitignore::GitignoreBuilder::new("");
    for g in globs {
        if g.trim().is_empty() {
            bail!("search.exclude: empty pattern");
        }
        builder
            .add_line(None, g)
            .with_context(|| format!("search.exclude: invalid pattern `{g}`"))?;
    }
    Ok(())
}
