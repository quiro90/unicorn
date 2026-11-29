//! Entradas de tablas de rutas, por lenguaje: la ruta literal y, si la entrada
//! la nombra, el tipo que la atiende (servicio o handler).
//!
//! Patrón para añadir un lenguaje: una lista de [`Pattern`] y su entrada en `patterns_for`.
use std::sync::LazyLock;

use regex::Regex;

/// Una entrada de ruta encontrada en el código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteEntry {
    /// Ruta normalizada (minúsculas, sin `/` final).
    pub path: String,
    /// Servicio o handler al que apunta la entrada, si la sintaxis lo nombra.
    pub target: Option<String>,
}

/// Regex con grupo 1 = ruta y, opcionalmente, grupo 2 = destino; `target_first`
/// invierte el orden cuando el destino aparece antes que la ruta.
struct Pattern {
    re: Regex,
    target_first: bool,
}

impl Pattern {
    fn new(re: &str, target_first: bool) -> Self {
        Pattern {
            re: Regex::new(re).expect("regex de ruta válida"),
            target_first,
        }
    }
}

/// C#: `group.MapCommand<Req, Resp, XService>("/x")` y `app.MapGet("/x", Handler)`.
static CSHARP: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    vec![
        Pattern::new(r#"\bMap\w*\s*<[^()]*?(\w+)\s*>\s*\(\s*"([^"]+)""#, true),
        Pattern::new(
            r#"\bMap(?:Get|Post|Put|Delete|Patch)\s*\(\s*"([^"]+)"\s*,\s*(\w+)"#,
            false,
        ),
    ]
});

/// Dart: `GoRoute(path: '/x', ...)` y llamadas de cliente HTTP (`_http.chatPost('/x', ...)`).
static DART: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    vec![
        Pattern::new(r#"\bGoRoute\(\s*path:\s*['"]([^'"]+)['"]"#, false),
        Pattern::new(
            r#"(?i)\w*(?:post|get|put|delete|patch)\w*\(\s*['"](/[^'"]*)['"]"#,
            false,
        ),
    ]
});

/// Rust: `.route("/x", get(handler))`.
static RUST: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    vec![Pattern::new(
        r#"\.route\(\s*"([^"]+)"\s*,\s*\w+\(\s*(\w+)"#,
        false,
    )]
});

fn patterns_for(file_path: &str) -> &'static [Pattern] {
    let lower = file_path.to_lowercase();
    if lower.ends_with(".cs") {
        &CSHARP
    } else if lower.ends_with(".dart") {
        &DART
    } else if lower.ends_with(".rs") {
        &RUST
    } else {
        &[]
    }
}

/// Minúsculas, sin consulta ni `/` final; `None` si no parece una ruta.
fn normalize(path: &str) -> Option<String> {
    let clean = path.split('?').next()?.trim_end_matches('/').to_lowercase();
    (clean.contains('/') && clean.chars().any(char::is_alphabetic)).then_some(clean)
}

/// Entradas de ruta del texto de un archivo `file_path`.
pub fn entries(file_path: &str, content: &str) -> Vec<RouteEntry> {
    let mut out = Vec::new();
    for pattern in patterns_for(file_path) {
        for caps in pattern.re.captures_iter(content) {
            let (path_group, target_group) = if pattern.target_first { (2, 1) } else { (1, 2) };
            let Some(path) = caps.get(path_group).and_then(|m| normalize(m.as_str())) else {
                continue;
            };
            out.push(RouteEntry {
                path,
                target: caps.get(target_group).map(|m| m.as_str().to_string()),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, target: Option<&str>) -> RouteEntry {
        RouteEntry {
            path: path.into(),
            target: target.map(String::from),
        }
    }

    #[test]
    fn csharp_map_command_points_to_its_service() {
        let src = r#"group.MapCommand<LocationShareStartRequest, LocationShareStartResponse, StartLocationShareService>("/locations/start")
            .Produces<X>(200);"#;
        assert_eq!(
            entries("Routes.cs", src),
            vec![entry("/locations/start", Some("StartLocationShareService"))]
        );
    }

    #[test]
    fn csharp_minimal_api_points_to_its_handler() {
        let src = r#"app.MapGet("/health/", HealthHandler);"#;
        assert_eq!(
            entries("Program.cs", src),
            vec![entry("/health", Some("HealthHandler"))]
        );
    }

    #[test]
    fn dart_router_and_http_client_have_a_path_only() {
        let src = "GoRoute(path: '/home', builder: b),\nawait _http.chatPost(\n  '/locations/start',\n  body);";
        assert_eq!(
            entries("router.dart", src),
            vec![entry("/home", None), entry("/locations/start", None)]
        );
    }

    #[test]
    fn rust_route_points_to_its_handler() {
        let src = r#"Router::new().route("/users/:id", get(show_user))"#;
        assert_eq!(
            entries("main.rs", src),
            vec![entry("/users/:id", Some("show_user"))]
        );
    }

    #[test]
    fn other_languages_and_non_routes_yield_nothing() {
        assert!(entries("notes.md", r#"Map<A>("/x/y")"#).is_empty());
        assert!(entries("a.cs", r#"MapCommand<A, B>("plain")"#).is_empty());
    }
}
