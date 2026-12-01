use crate::model::{
    FamilyLine, Filters, Fragment, Response, STALE_WARN_THRESHOLD, SchemaMember, SourceStatus,
    Status, TermCoverage,
};

/// Bloque compacto de un fragmento (`n` es 1-based).
pub fn render_fragment(n: usize, f: &Fragment) -> String {
    let mut s = format!("[{n}] {}", f.origin.reference());
    if let Some(sym) = &f.symbol {
        s.push(' ');
        s.push_str(sym);
    }
    if let Some(kind) = &f.kind {
        s.push_str(&format!(" ({kind})"));
    }
    s.push_str(&format!(" {}", f.relevance.as_str()));
    if !f.matches.is_empty() {
        s.push_str(&format!(" [{}]", f.matches.join(",")));
    }
    if !f.refs.is_empty() {
        let refs: Vec<String> = f.refs.iter().map(|r| r.to_string()).collect();
        s.push_str(&format!(" refs:[{}]", refs.join(",")));
    }
    if f.truncated {
        s.push_str(" truncated");
    }
    s.push('\n');
    if f.show_sig
        && let Some(sig) = &f.signature
    {
        s.push_str("sig: ");
        s.push_str(sig);
        s.push('\n');
    }
    for h in &f.hits {
        s.push_str(&format!("{}: {}\n", h.line, h.text));
    }
    if let Some(members) = &f.schema {
        s.push_str(&render_schema(members));
    }
    if let Some(c) = &f.content {
        let mut lines = c.lines();
        match (&f.excerpts, f.origin.lines()) {
            // extracto: cada tramo con sus números reales y `…` donde se saltan líneas
            (Some(spans), Some([start, end])) => {
                let mut next = start;
                for &[a, b] in spans {
                    if a > next {
                        s.push_str("…\n");
                    }
                    for (n, line) in (a..=b).zip(lines.by_ref()) {
                        push_numbered(&mut s, n, line);
                    }
                    next = b + 1;
                }
                if next <= end {
                    s.push_str("…\n");
                }
            }
            // cada línea local lleva su número real (sin relleno); el resto, el texto tal cual
            (_, Some([start, _])) => {
                for (n, line) in (start..).zip(lines) {
                    push_numbered(&mut s, n, line);
                }
            }
            (_, None) => {
                for line in lines {
                    s.push_str(line);
                    s.push('\n');
                }
            }
        }
    }
    s
}

/// `n texto`, o solo `n` si la línea está vacía.
fn push_numbered(s: &mut String, n: u32, line: &str) {
    if line.is_empty() {
        s.push_str(&format!("{n}\n"));
    } else {
        s.push_str(&format!("{n} {line}\n"));
    }
}

/// Miembros de un contenedor: `  a-b firma` y, si es un fragmento entregado, ` [n]`.
fn render_schema(members: &[SchemaMember]) -> String {
    let mut s = String::from("members:\n");
    for m in members {
        s.push_str(&format!("  {}-{} {}", m.lines[0], m.lines[1], m.signature));
        if let Some(n) = m.fragment {
            s.push_str(&format!(" [{n}]"));
        }
        s.push('\n');
    }
    s
}

/// Línea `FAMILY: Raíz → Start[3](ref) Update[1] ✓`: entre corchetes el fragmento del
/// miembro; ✓ si lleva contenido, (ref) si no.
fn render_family(family: &FamilyLine) -> String {
    let members: Vec<String> = family
        .members
        .iter()
        .map(|m| match m.content {
            true => format!("{}[{}] ✓", m.label, m.fragment),
            false => format!("{}[{}](ref)", m.label, m.fragment),
        })
        .collect();
    let directory = family
        .directory
        .as_ref()
        .map_or(String::new(), |d| format!(" ({d})"));
    format!(
        "FAMILY: {}{} → {}\n",
        family.root,
        directory,
        members.join(" ")
    )
}

/// Línea `COVERAGE: t1 ✓2 · t2 ✓1+2ref · t3 ref1 · t4 ✗`: ✓ con los fragmentos entregados donde el
/// término se ve; `ref` con los que lo tienen solo en lo no mostrado (refs o la parte recortada).
fn render_coverage(coverage: &[TermCoverage]) -> String {
    let parts: Vec<String> = coverage
        .iter()
        .map(|c| match (c.visible, c.refs) {
            (0, 0) => format!("{} ✗", c.term),
            (v, 0) => format!("{} ✓{v}", c.term),
            (0, r) => format!("{} ref{r}", c.term),
            (v, r) => format!("{} ✓{v}+{r}ref", c.term),
        })
        .collect();
    format!("COVERAGE: {}\n", parts.join(" · "))
}

/// Línea `SOURCES: local ✓2 · wikipedia ✓3 · jira ✗ timeout`: candidatos o motivo del fallo.
fn render_sources(sources: &[SourceStatus]) -> String {
    let parts: Vec<String> = sources
        .iter()
        .map(|s| match &s.error {
            Some(reason) => format!("{} ✗ {reason}", s.name),
            None => format!("{} ✓{}", s.name, s.found),
        })
        .collect();
    format!("SOURCES: {}\n", parts.join(" · "))
}

/// Formato `compact` (por defecto).
/// `FILTER: +lib/ -*.md · kind: const (12 files, 3 dirs out) · no match: nada/`
pub fn render_filters(f: &Filters) -> String {
    let mut groups: Vec<String> = Vec::new();
    let paths: Vec<String> = f
        .include
        .iter()
        .map(|g| format!("+{g}"))
        .chain(f.exclude.iter().map(|g| format!("-{g}")))
        .collect();
    if !paths.is_empty() {
        groups.push(paths.join(" "));
    }
    if !f.kind.is_empty() {
        groups.push(format!("kind: {}", f.kind.join(" ")));
    }
    if !f.must.is_empty() {
        groups.push(format!("must: {}", f.must.join(", ")));
    }
    if !f.not.is_empty() {
        groups.push(format!("not: {}", f.not.join(", ")));
    }
    if !f.prefer.is_empty() {
        groups.push(format!("prefer: {}", f.prefer.join(" ")));
    }
    if let Some(n) = &f.near {
        groups.push(format!("near: {n}"));
    }
    let mut s = format!("FILTER: {}", groups.join(" · "));
    if f.has_path_filters() {
        s.push_str(&format!(
            " ({} files, {} dirs out)",
            f.excluded_files, f.excluded_dirs
        ));
    }
    if !f.unmatched.is_empty() {
        s.push_str(&format!(" · no match: {}", f.unmatched.join(", ")));
    }
    s.push('\n');
    s
}

pub fn render_compact(r: &Response) -> String {
    if !r.verbose {
        return render_lean(r);
    }
    let mut s = String::new();
    s.push_str(&format!("QUERY: {}\n", r.query));
    s.push_str(&format!(
        "STATUS: {}  ROUTE: {}\n",
        r.status.as_str(),
        r.route.as_str()
    ));
    s.push_str(&format!(
        "FILES: {}/{}  FRAGMENTS: {}/{}  CHARS: {}/{}  LIMIT: {}\n",
        r.files.delivered,
        r.files.found,
        r.fragments_count.delivered,
        r.fragments_count.found,
        r.chars.used,
        r.chars.budget,
        r.limit.map_or("none", |l| l.as_str()),
    ));
    if r.below_min > 0 {
        s.pop();
        s.push_str(&format!("  LOW: {}\n", r.below_min));
    }
    if let Some(c) = r.cut {
        s.pop();
        s.push_str(&format!("  CUT: {}\n", c.as_str()));
    }
    if r.stale > 0 {
        s.pop();
        s.push_str(&format!("  STALE: {}\n", r.stale));
    }
    if r.offset > 0 {
        s.pop();
        s.push_str(&format!("  OFFSET: {}\n", r.offset));
        if r.status == Status::Empty {
            s.push_str("HINT: no more results at this offset; use --fresh to start over\n");
        }
    }
    if r.stale > STALE_WARN_THRESHOLD {
        s.push_str(&format!(
            "WARNING: {} files changed since the last index; run `unicorn index`\n",
            r.stale
        ));
    }
    // avisos del motor semántico (p. ej. `SEMANTIC: timeout`) van en la cabecera
    for warning in r
        .warnings
        .iter()
        .filter(|w| w.starts_with("SEMANTIC:") || w.starts_with("NOTE:"))
    {
        s.push_str(warning);
        s.push('\n');
    }
    if let Some(f) = &r.filters {
        s.push_str(&render_filters(f));
    }
    if !r.sources.is_empty() {
        s.push_str(&render_sources(&r.sources));
    }
    if !r.coverage.is_empty() {
        s.push_str(&render_coverage(&r.coverage));
    }
    if !r.expanded.is_empty() {
        s.push_str("EXPANDED: +");
        s.push_str(&r.expanded.join(",+"));
        s.push('\n');
    }
    if !r.suggestions.is_empty() {
        s.push_str("TRY: ");
        s.push_str(&r.suggestions.join(", "));
        s.push('\n');
    }
    for family in &r.families {
        s.push_str(&render_family(family));
    }
    for (i, f) in r.fragments.iter().enumerate() {
        s.push_str(&render_fragment(i + 1, f));
    }
    // los avisos (archivos binarios/grandes omitidos) solo viajan en JSON
    if r.omitted_count > 0 {
        s.push_str("OMITTED: ");
        s.push_str(&r.omitted.join(", "));
        let rest = r.omitted_count.saturating_sub(r.omitted.len());
        if rest > 0 {
            s.push_str(&format!(" (+{rest})"));
        }
        s.push('\n');
    }
    s
}

/// Cabecera mínima (todo salvo `--detail full`): solo lo que sirve para decidir el paso
/// siguiente. `QUERY`, `ROUTE`, `FILES`, `CHARS`, `EXPANDED` y `OMITTED` quedan en JSON y en full.
fn render_lean(r: &Response) -> String {
    let mut s = format!(
        "STATUS: {}  FRAGMENTS: {}/{}",
        r.status.as_str(),
        r.fragments_count.delivered,
        r.fragments_count.found
    );
    if let Some(l) = r.limit {
        s.push_str(&format!("  LIMIT: {}", l.as_str()));
    }
    if r.offset > 0 {
        s.push_str(&format!("  OFFSET: {}", r.offset));
    }
    if r.stale > 0 {
        s.push_str(&format!("  STALE: {}", r.stale));
    }
    s.push('\n');
    if r.offset > 0 && r.status == Status::Empty {
        s.push_str("HINT: no more results at this offset; use --fresh to start over\n");
    }
    match r.status {
        Status::Weak => {
            s.push_str("WEAK: no strong match; these are only the closest, not evidence\n")
        }
        Status::Empty if r.offset == 0 => s.push_str("EMPTY: nothing matched this search\n"),
        _ => {}
    }
    if r.stale > STALE_WARN_THRESHOLD {
        s.push_str(&format!(
            "WARNING: {} files changed since the last index; run `unicorn index`\n",
            r.stale
        ));
    }
    for warning in r
        .warnings
        .iter()
        .filter(|w| w.starts_with("SEMANTIC:") || w.starts_with("NOTE:"))
    {
        s.push_str(warning);
        s.push('\n');
    }
    if let Some(f) = &r.filters {
        s.push_str(&render_filters(f));
    }
    if !r.sources.is_empty() {
        s.push_str(&render_sources(&r.sources));
    }
    // solo si algún término quedó sin ver: es lo que obliga a decidir algo
    if r.coverage.iter().any(|c| c.visible == 0) {
        s.push_str(&render_coverage(&r.coverage));
    }
    if !r.suggestions.is_empty() {
        s.push_str("TRY: ");
        s.push_str(&r.suggestions.join(", "));
        s.push('\n');
    }
    for family in &r.families {
        s.push_str(&render_family(family));
    }
    for (i, f) in r.fragments.iter().enumerate() {
        s.push_str(&render_fragment(i + 1, f));
    }
    if r.omitted_count > 0 && r.list_omitted {
        s.push_str("OMITTED: ");
        s.push_str(&r.omitted.join(", "));
        let rest = r.omitted_count.saturating_sub(r.omitted.len());
        if rest > 0 {
            s.push_str(&format!(" (+{rest})"));
        }
        s.push('\n');
    } else if r.omitted_count > 0 {
        s.push_str(&format!(
            "MORE: {} → repeat the same search for the next ones, or `unicorn read` a ref\n",
            r.omitted_count
        ));
    }
    s
}

/// Formato `json` (una línea).
pub fn render_json(r: &Response) -> String {
    serde_json::to_string(r).expect("Response es serializable")
}

/// `NAMES: 3/12 · walked 9571 · 412 ms` y una línea por archivo o directorio. `max_chars` corta
/// la lista (con `MORE`) para respetar el presupuesto de `unicorn files`.
pub fn render_names(n: &crate::files::Names, max_chars: usize) -> String {
    let mut s = format!(
        "NAMES: {}/{} · walked {} · {} ms{}\n",
        n.items.len(),
        n.found,
        n.walked,
        n.ms,
        if n.partial {
            " · partial (--timeout)"
        } else {
            ""
        }
    );
    let mut shown = 0;
    for h in &n.items {
        let line = if h.kind == "dir" {
            format!("- {} · {} files · dir\n", h.path, h.files.unwrap_or(0))
        } else {
            format!(
                "- {} · {} · {} · {}\n",
                h.path,
                crate::files::human_size(h.size),
                crate::files::ymd(h.mtime),
                h.kind
            )
        };
        if s.chars().count() + line.chars().count() > max_chars {
            break;
        }
        s.push_str(&line);
        shown += 1;
    }
    let rest = n.found - shown;
    if rest > 0 {
        s.push_str(&format!(
            "MORE: {rest} more · narrow with --include/--exclude or raise --limit\n"
        ));
    }
    s
}

/// Salida de `unicorn files`.
#[derive(serde::Serialize)]
pub struct NamesResponse<'a> {
    pub schema_version: u32,
    pub query: &'a str,
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<&'a Filters>,
    pub names: &'a crate::files::Names,
}

impl<'a> NamesResponse<'a> {
    pub fn new(names: &'a crate::files::Names, filters: Option<&'a Filters>) -> Self {
        let status = if names.partial {
            "partial"
        } else if names.found == 0 {
            "empty"
        } else {
            "ok"
        };
        Self {
            schema_version: 5,
            query: "",
            status,
            filters,
            names,
        }
    }

    pub fn compact(&self, max_chars: usize) -> String {
        let mut s = format!(
            "FILES: {}\nSTATUS: {}\n",
            self.names.patterns.join(","),
            self.status
        );
        if let Some(f) = self.filters {
            s.push_str(&render_filters(f));
        }
        let used = s.chars().count();
        s.push_str(&render_names(self.names, max_chars.saturating_sub(used)));
        s
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("NamesResponse es serializable")
    }
}
