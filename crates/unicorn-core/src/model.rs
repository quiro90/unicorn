use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Text,
    Regex,
    /// Compara los términos con los nombres de símbolos y devuelve la definición.
    Symbol,
}

/// Vía con la que se resolvió una consulta: un modo o una combinación del ruteo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    #[default]
    Text,
    Regex,
    Symbol,
    /// Definiciones exactas con contenido y resultados de texto solo como refs.
    Mixed,
    Semantic,
    Hybrid,
}

impl Route {
    pub fn as_str(self) -> &'static str {
        match self {
            Route::Text => "text",
            Route::Regex => "regex",
            Route::Symbol => "symbol",
            Route::Mixed => "mixed",
            Route::Semantic => "semantic",
            Route::Hybrid => "hybrid",
        }
    }
}

impl From<Mode> for Route {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Text => Route::Text,
            Mode::Regex => Route::Regex,
            Mode::Symbol => Route::Symbol,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Detail {
    /// Por defecto: ubicar. Una línea por resultado con sus líneas coincidentes (como `rg -n`);
    /// solo el primero lleva contenido, y solo si es `high` (a lo sumo `LOCATE_LINES` líneas).
    Locate,
    /// Contenido para los primeros `AUTO_CONTENT` fragmentos; el resto solo cabecera.
    Auto,
    Refs,
    Fragments,
    Full,
}

/// Umbral por defecto: relevancia media o alta.
pub const DEFAULT_MIN_SCORE: f32 = 0.5;
/// Score de `high` / `medium` (score absoluto).
pub const HIGH_SCORE: f32 = 0.75;
pub const MEDIUM_SCORE: f32 = 0.5;
/// Fragmentos con contenido en `Detail::Auto`.
pub const AUTO_CONTENT: usize = 3;
/// Familias de símbolos que se entregan como máximo: más son ruido en la salida.
pub const MAX_FAMILIES: usize = 2;
/// Presupuesto por defecto de `search` y `read`, en tokens estimados (`tokens::estimate_tokens`).
pub const DEFAULT_MAX_TOKENS: usize = 2500;
/// Presupuesto de salida por defecto en caracteres (`--max-chars`): 2500 tokens × 2.4.
pub const DEFAULT_MAX_CHARS: usize = 6000;
/// Presupuesto de `search` con `Detail::Locate` (sin `--max-chars`): ubicar cuesta poco; ver, con `read`.
pub const LOCATE_MAX_CHARS: usize = 2000;
/// Líneas de contenido del primer resultado en `Detail::Locate`.
pub const LOCATE_LINES: usize = 20;
/// Líneas coincidentes por resultado en `Detail::Locate`.
pub const LOCATE_HITS: usize = 2;
/// Caracteres de una línea coincidente (`hits`).
pub const HIT_CHARS: usize = 160;

#[derive(Debug, Clone, Serialize)]
pub struct Limits {
    pub max_files: usize,
    pub max_fragments: usize,
    pub max_fragment_lines: usize,
    pub max_tokens: usize,
    pub max_chars: Option<usize>,
    pub min_score: Option<f32>,
    pub detail: Detail,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_files: 6,
            max_fragments: 8,
            max_fragment_lines: 80,
            max_tokens: DEFAULT_MAX_TOKENS,
            max_chars: None,
            min_score: Some(DEFAULT_MIN_SCORE),
            detail: Detail::Auto,
        }
    }
}

/// Controles independientes de expansión léxica para una búsqueda.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct QueryExpansion {
    pub stem: bool,
    pub synonyms: bool,
    pub prf: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Query {
    pub text: String,
    /// Modo explícito; `None` deja que el ruteo de consulta elija la vía.
    pub mode: Option<Mode>,
    /// Vacío = no se busca en local (solo si se nombran fuentes `web` o `mcp`).
    pub paths: Vec<PathBuf>,
    /// Fuentes web nombradas (`--web`); con alguna, solo se busca en lo nombrado.
    pub web: Vec<String>,
    /// Servidores MCP nombrados (`--mcp`).
    pub mcp: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// `--kind`: solo fragmentos de esos grupos de tipo.
    pub kind: crate::scope::Kinds,
    /// `--must`: términos que todo fragmento entregado tiene que contener.
    pub must: crate::scope::Terms,
    /// `--not`: términos que descartan el fragmento que los contiene.
    pub not: crate::scope::Terms,
    /// `--prefer`: rutas cuyos candidatos suben (`PREFER_BOOST`), sin quitar los demás.
    #[serde(skip)]
    pub prefer: crate::walk::Prefer,
    /// `--near PATH[:LINE]`: el lugar que mira quien busca (siembra el grafo).
    #[serde(skip)]
    pub near: Option<crate::near::Near>,
    /// Plazo de la búsqueda de contenido (`--timeout`): al vencerse, lo leído y `partial`.
    #[serde(skip)]
    pub deadline: Option<std::time::Instant>,
    pub context: Option<String>,
    pub expansion: QueryExpansion,
    /// Recorrer archivos y carpetas ocultos (por defecto sí; `.git`, `.unicorn` y sensibles siempre fuera).
    pub hidden: bool,
    pub limits: Limits,
    /// Usa el índice (`.unicorn/index.db`) si existe; `false` fuerza la búsqueda directa.
    pub use_index: bool,
    /// Directorio del índice en lugar del `.unicorn/` del proyecto.
    pub index_dir: Option<PathBuf>,
    /// Resultados de la lista ordenada que se saltan (explícitos más memoria).
    pub offset: usize,
}

impl Query {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            mode: None,
            paths: vec![PathBuf::from(".")],
            web: vec![],
            mcp: vec![],
            include: vec![],
            exclude: vec![],
            kind: crate::scope::Kinds::default(),
            must: crate::scope::Terms::default(),
            not: crate::scope::Terms::default(),
            prefer: crate::walk::Prefer::default(),
            near: None,
            deadline: None,
            context: None,
            expansion: QueryExpansion::default(),
            hidden: true,
            limits: Limits::default(),
            use_index: true,
            index_dir: None,
            offset: 0,
        }
    }
}

/// Referencia canónica a un resultado: `path:a-b`, `web:<url normalizada>` o `mcp:<server>:<id>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Ref(String);

impl Ref {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Ref {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// De dónde viene un resultado. En JSON va aplanado en su portador, con `origin` como etiqueta.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(tag = "origin", rename_all = "lowercase")]
pub enum Origin {
    Local {
        /// Ruta relativa con separador '/'.
        path: String,
        /// `[inicio, fin]`, 1-based, inclusivo.
        lines: [u32; 2],
    },
    Web {
        /// Nombre de la fuente web que lo devolvió.
        source: String,
        url: String,
    },
    Mcp {
        /// Nombre del servidor MCP.
        server: String,
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
}

impl Origin {
    pub fn local(path: impl Into<String>, start: u32, end: u32) -> Self {
        Origin::Local {
            path: path.into(),
            lines: [start, end],
        }
    }

    /// Identifica el documento: la ruta, la URL o el id. Dos rangos del mismo archivo lo comparten.
    pub fn path(&self) -> &str {
        match self {
            Origin::Local { path, .. } => path,
            Origin::Web { url, .. } => url,
            Origin::Mcp { id, .. } => id,
        }
    }

    /// Rango de líneas; solo los resultados locales lo tienen.
    pub fn lines(&self) -> Option<[u32; 2]> {
        match self {
            Origin::Local { lines, .. } => Some(*lines),
            _ => None,
        }
    }

    /// Cambia el rango de un resultado local; en los demás no hace nada.
    pub fn set_lines(&mut self, new: [u32; 2]) {
        if let Origin::Local { lines, .. } = self {
            *lines = new;
        }
    }

    /// Referencia canónica: la usan la deduplicación, la memoria y `read`.
    pub fn reference(&self) -> Ref {
        Ref(match self {
            Origin::Local { path, lines } => format!("{path}:{}-{}", lines[0], lines[1]),
            Origin::Web { url, .. } => format!("web:{}", normalize_url(url)),
            Origin::Mcp { server, id, .. } => format!("mcp:{server}:{id}"),
        })
    }
}

/// URL sin fragmento ni barra final, con esquema y host en minúsculas.
pub fn normalize_url(url: &str) -> String {
    let url = url.trim().split('#').next().unwrap_or_default();
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let (host, tail) = rest
        .find(['/', '?'])
        .map_or((rest, ""), |i| rest.split_at(i));
    let tail = tail.strip_suffix('/').unwrap_or(tail);
    let head = if scheme.is_empty() {
        String::new()
    } else {
        format!("{}://", scheme.to_lowercase())
    };
    format!("{head}{}{tail}", host.to_lowercase())
}

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    #[serde(flatten)]
    pub origin: Origin,
    pub content: String,
    pub symbol: Option<String>,
    pub kind: Option<String>,
    pub matches: Vec<String>,
    /// Primera línea de la declaración (sin cuerpo, hasta 100 caracteres).
    pub signature: Option<String>,
    /// Algún término de la consulta aparece en el símbolo o en la firma.
    pub name_match: bool,
    /// 1-based: línea de la declaración (decide si se muestra `sig:`).
    #[serde(skip)]
    pub decl_line: u32,
    /// Miembros directos de un contenedor (clase, struct, impl) entregado entero;
    /// base de su esquema cuando el cuerpo no cabe.
    #[serde(skip)]
    pub members: Vec<Member>,
}

impl Candidate {
    /// Resultado de una fuente externa (web o MCP): el título va en `symbol` y la descripción
    /// en `content`.
    pub fn external(origin: Origin, title: String, description: String) -> Self {
        Self {
            origin,
            content: description,
            symbol: Some(title),
            kind: None,
            matches: vec![],
            signature: None,
            name_match: false,
            decl_line: 0,
            members: vec![],
        }
    }

    /// Primera línea (1-based) de un resultado local; 0 en los demás.
    pub fn start_line(&self) -> u32 {
        self.origin.lines().map_or(0, |l| l[0])
    }

    /// Última línea (1-based, inclusive) de un resultado local; 0 en los demás.
    pub fn end_line(&self) -> u32 {
        self.origin.lines().map_or(0, |l| l[1])
    }
}

/// Miembro de un contenedor: su símbolo, su firma y sus líneas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub symbol: String,
    pub signature: String,
    /// 1-based, inclusivo.
    pub lines: [u32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Relevance {
    /// score >= 0.75
    High,
    /// score >= 0.5
    Medium,
    Low,
}

impl Relevance {
    pub fn from_score(score: f32) -> Self {
        if score >= HIGH_SCORE {
            Relevance::High
        } else if score >= MEDIUM_SCORE {
            Relevance::Medium
        } else {
            Relevance::Low
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Relevance::High => "high",
            Relevance::Medium => "medium",
            Relevance::Low => "low",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Ranked {
    pub candidate: Candidate,
    /// 0..=1
    pub score: f32,
    pub relevance: Relevance,
    /// Por cada término de `Retrieved::terms`: aparece en el fragmento.
    #[serde(skip)]
    pub present: Vec<bool>,
    /// Entra solo por su familia (su score no llega a `min_score`): se entrega como ref, sin contenido.
    #[serde(skip)]
    pub via_family: bool,
    /// Parte de `score` que viene de ser la definición de lo buscado: el corte por salto de
    /// score se mide sin ella, así una definición arriba no deja afuera al resto.
    #[serde(skip)]
    pub boost: f32,
}

/// Símbolos relacionados por la raíz de su nombre (`LocationShare` -> Start/Update/Get/Stop).
#[derive(Debug, Clone, Serialize)]
pub struct Family {
    pub root: String,
    pub members: Vec<FamilyMember>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FamilyMember {
    /// Verbo del nombre (`Start`) o, sin verbo, el nombre entero.
    pub label: String,
    /// Archivo y primera línea (1-based) del candidato del miembro.
    pub path: String,
    pub line: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Retrieved {
    /// Ordenado por score descendente.
    pub ranked: Vec<Ranked>,
    pub files_found: usize,
    /// El mejor score queda bajo `MEDIUM_SCORE` (búsqueda probablemente errónea).
    pub low_confidence: bool,
    /// Términos principales de la consulta (solo modo `text`): base del informe de cobertura.
    pub terms: Vec<String>,
    pub expanded: Vec<String>,
    /// Vía con la que se resolvió la consulta.
    pub route: Route,
    /// Tope de tokens impuesto por la vía (símbolo exacto); `None` = solo los límites del usuario.
    pub token_cap: Option<usize>,
    /// Fragmentos con contenido impuestos por la vía (el resto, solo refs); `None` = `detail`.
    pub content_cap: Option<usize>,
    /// Familias de símbolos entre los candidatos (las más relevantes primero).
    pub families: Vec<Family>,
    pub warnings: Vec<String>,
    /// Archivos nuevos o modificados desde el último `unicorn index` (se leyeron en directo).
    pub stale: usize,
    /// Estado de cada fuente consultada; vacío si solo se buscó en local.
    pub sources: Vec<SourceStatus>,
    /// Filtros y señales que pidió quien busca, tal como se aplicaron (`FILTER:`).
    pub filters: Option<Filters>,
    /// Se venció el plazo (`--timeout`) antes de leer todo.
    pub partial: bool,
}

/// Lo que se aplicó de los filtros pedidos: patrones normalizados (relativos a la raíz),
/// cuánto dejaron fuera y qué patrones no coincidieron con nada.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Filters {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// Archivos descartados por los filtros (los de directorios podados no se cuentan).
    pub excluded_files: usize,
    /// Directorios podados durante el recorrido (no se entra en ellos).
    pub excluded_dirs: usize,
    /// Patrones tal como se escribieron que no coincidieron con ningún archivo ni directorio.
    pub unmatched: Vec<String>,
    /// `--kind` (`fn`, `const`…).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kind: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub must: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not: Vec<String>,
    /// `--prefer`, normalizado (solo reordena).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prefer: Vec<String>,
    /// `--near` como se pidió; sus términos van en `expanded`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub near: Option<String>,
}

impl Filters {
    /// Algún filtro que actúa al recorrer (tiene sentido contar lo que dejó fuera).
    pub fn has_path_filters(&self) -> bool {
        !(self.include.is_empty() && self.exclude.is_empty())
    }
}

/// Resultado de consultar una fuente: cuántos candidatos devolvió o por qué falló.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceStatus {
    pub name: String,
    pub found: usize,
    /// Motivo del fallo (`timeout`, error de la fuente).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl SourceStatus {
    pub fn found(name: impl Into<String>, found: usize) -> Self {
        Self {
            name: name.into(),
            found,
            error: None,
        }
    }

    pub fn failed(name: impl Into<String>, error: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            found: 0,
            error: Some(error.into()),
        }
    }
}

impl Retrieved {
    /// Salta los `n` primeros resultados de la lista ordenada.
    pub fn skip(&mut self, n: usize) {
        let n = n.min(self.ranked.len());
        self.ranked.drain(..n);
        self.content_cap = self.content_cap.map(|cap| cap.saturating_sub(n));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Truncated,
    Empty,
    /// Solo coincidencias débiles (bajo el umbral o búsqueda floja): lo más parecido, no evidencia.
    Weak,
    /// Se venció `--timeout`/`--files-timeout`: el resultado cubre lo recorrido hasta ahí.
    Partial,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Truncated => "truncated",
            Status::Empty => "empty",
            Status::Weak => "weak",
            Status::Partial => "partial",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LimitKind {
    Files,
    Fragments,
    Chars,
}

impl LimitKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LimitKind::Files => "files",
            LimitKind::Fragments => "fragments",
            LimitKind::Chars => "chars",
        }
    }
}

/// Motivo del corte adaptativo de resultados.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CutKind {
    /// Resultados con score muy por debajo del primero.
    ScoreGap,
}

impl CutKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CutKind::ScoreGap => "score-gap",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Count {
    pub delivered: usize,
    pub found: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
/// Caracteres de la salida compact: usados y presupuesto.
pub struct CharUsage {
    pub used: usize,
    pub budget: usize,
}

/// Cuántos fragmentos contienen un término de la consulta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TermCoverage {
    pub term: String,
    /// Entregados donde el término se ve: en las líneas, el nombre, la firma o el esquema mostrados.
    pub visible: usize,
    /// Entregados que lo contienen solo en lo que no se mostró (refs o la parte recortada).
    pub refs: usize,
    /// Entre todos los candidatos.
    pub candidates: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fragment {
    #[serde(flatten)]
    pub origin: Origin,
    pub symbol: Option<String>,
    pub kind: Option<String>,
    pub score: f32,
    pub relevance: Relevance,
    pub matches: Vec<String>,
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    pub signature: Option<String>,
    /// 1-based: otros fragmentos entregados cuyo símbolo se menciona aquí (máx. 3).
    pub refs: Vec<usize>,
    pub name_match: bool,
    /// Solo formato compact: imprimir `sig:`.
    #[serde(skip)]
    pub show_sig: bool,
    /// Contenedor cuyo cuerpo no cabe: su lista de miembros sustituye al contenido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<Vec<SchemaMember>>,
    /// Extracto: `content` son solo estos tramos `[inicio, fin]` (1-based, inclusivos), en orden.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpts: Option<Vec<[u32; 2]>>,
    /// Sin contenido: líneas que coinciden con la consulta (`Detail::Locate`), como `rg -n`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hits: Vec<Hit>,
}

/// Línea coincidente de un resultado sin contenido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    /// 1-based.
    pub line: u32,
    pub text: String,
}

impl Fragment {
    /// `[inicio, fin]` de un fragmento local; `[0, 0]` en los demás.
    pub fn lines(&self) -> [u32; 2] {
        self.origin.lines().unwrap_or_default()
    }
}

/// Miembro en el esquema de un contenedor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SchemaMember {
    pub signature: String,
    /// `[inicio, fin]`, 1-based, inclusivo.
    pub lines: [u32; 2],
    /// 1-based: fragmento entregado que es este miembro (coincide con la consulta).
    pub fragment: Option<usize>,
    /// Símbolo para enlazar con los fragmentos entregados.
    #[serde(skip)]
    pub symbol: String,
}

/// Familia entregada: sus miembros presentes entre los fragmentos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FamilyLine {
    pub root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    pub members: Vec<FamilyRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FamilyRef {
    pub label: String,
    /// 1-based: fragmento entregado de este miembro.
    pub fragment: usize,
    /// El fragmento lleva contenido (si no, es solo una ref).
    pub content: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Response {
    pub schema_version: u32,
    pub query: String,
    pub status: Status,
    pub files: Count,
    pub fragments_count: Count,
    pub chars: CharUsage,
    pub limit: Option<LimitKind>,
    pub fragments: Vec<Fragment>,
    /// Máx. 5 referencias `path:a-b Symbol`.
    pub omitted: Vec<String>,
    pub omitted_count: usize,
    /// Candidatos descartados por `min_score`.
    pub below_min: usize,
    /// Corte adaptativo aplicado (los resultados cortados no son `omitted`).
    pub cut: Option<CutKind>,
    pub cut_count: usize,
    /// Vía con la que se resolvió la consulta.
    pub route: Route,
    /// Un elemento por término de la consulta (vacío fuera del modo `text`).
    pub coverage: Vec<TermCoverage>,
    /// Búsqueda floja: nombres reales del código parecidos a la consulta (`TRY:`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub expanded: Vec<String>,
    /// Familias con al menos dos miembros entregados (máx. `MAX_FAMILIES`).
    pub families: Vec<FamilyLine>,
    pub warnings: Vec<String>,
    /// Fuentes consultadas (vacío si solo se buscó en local).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceStatus>,
    /// Archivos obsoletos del índice, leídos en directo (0 sin índice o con el índice al día).
    #[serde(skip_serializing_if = "is_zero")]
    pub stale: usize,
    /// Filtros aplicados; ausente si no se pidió ninguno.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<Filters>,
    /// Resultados saltados de la lista ordenada (`--offset` o memoria de la misma búsqueda).
    #[serde(skip_serializing_if = "is_zero")]
    pub offset: usize,
    /// Cabecera completa en compact (`--detail full`); si no, solo lo que sirve para decidir.
    #[serde(skip)]
    pub verbose: bool,
    /// Sin `--detail locate|refs` (lectura, `auto`, `fragments`): `OMITTED` lista las refs que no
    /// entraron; al ubicar, solo `MORE` con cuántas quedan.
    #[serde(skip)]
    pub list_omitted: bool,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Con más archivos obsoletos que estos, `search` avisa de que conviene `unicorn index`.
pub const STALE_WARN_THRESHOLD: usize = 50;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_canonical_per_origin() {
        let web = Origin::Web {
            source: "wiki".into(),
            url: "HTTPS://Example.com/a/b/?q=1#top".into(),
        };
        let mcp = Origin::Mcp {
            server: "jira".into(),
            id: "T-1".into(),
            url: None,
        };
        assert_eq!(
            Origin::local("src/a.rs", 3, 9).reference().as_str(),
            "src/a.rs:3-9"
        );
        assert_eq!(web.reference().as_str(), "web:https://example.com/a/b/?q=1");
        assert_eq!(mcp.reference().as_str(), "mcp:jira:T-1");
    }

    #[test]
    fn urls_differing_in_case_fragment_or_trailing_slash_are_the_same() {
        let same = [
            "https://a.dev/x",
            "HTTPS://A.dev/x/",
            "https://a.dev/x#intro",
        ];
        assert!(same.iter().all(|u| normalize_url(u) == "https://a.dev/x"));
        assert_eq!(normalize_url("https://a.dev/"), "https://a.dev");
        assert_ne!(
            normalize_url("https://a.dev/X"),
            normalize_url("https://a.dev/x")
        );
    }

    #[test]
    fn an_origin_serializes_flat_with_its_kind() {
        let json = serde_json::to_value(Origin::local("a.rs", 1, 2)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"origin": "local", "path": "a.rs", "lines": [1, 2]})
        );
        let mcp = Origin::Mcp {
            server: "jira".into(),
            id: "T-1".into(),
            url: None,
        };
        let json = serde_json::to_value(mcp).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"origin": "mcp", "server": "jira", "id": "T-1"})
        );
    }
}
