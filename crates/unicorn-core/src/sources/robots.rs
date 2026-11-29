//! Intérprete mínimo de `robots.txt` (RFC 9309): grupos por `User-agent`, `Allow` y
//! `Disallow` con `*` y `$`; gana la regla más larga y, a igual largo, `Allow`.

/// Reglas aplicables a un agente.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Robots {
    /// `(permite, patrón)`.
    rules: Vec<(bool, String)>,
}

impl Robots {
    /// Reglas de `text` para el producto `agent`; sin grupo propio valen las de `*`.
    pub fn parse(text: &str, agent: &str) -> Self {
        let agent = agent.to_ascii_lowercase();
        let (mut own, mut any) = (Vec::new(), Vec::new());
        // Los `User-agent` seguidos abren un mismo grupo; la primera regla lo cierra.
        let mut group: Vec<String> = Vec::new();
        let mut in_rules = false;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or_default().trim();
            let Some((field, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match field.trim().to_ascii_lowercase().as_str() {
                "user-agent" => {
                    if in_rules {
                        group.clear();
                        in_rules = false;
                    }
                    group.push(value.to_ascii_lowercase());
                }
                field @ ("allow" | "disallow") => {
                    in_rules = true;
                    // `Disallow:` vacío no restringe nada.
                    if value.is_empty() {
                        continue;
                    }
                    let rule = (field == "allow", value.to_owned());
                    if group.iter().any(|g| g == "*") {
                        any.push(rule.clone());
                    }
                    if group.iter().any(|g| g != "*" && agent.contains(g.as_str())) {
                        own.push(rule);
                    }
                }
                _ => {}
            }
        }
        Self {
            rules: if own.is_empty() { any } else { own },
        }
    }

    /// `path` incluye la consulta (`/a/b?x=1`).
    pub fn allows(&self, path: &str) -> bool {
        self.rules
            .iter()
            .filter(|(_, pattern)| matches(pattern.as_bytes(), path.as_bytes()))
            .max_by_key(|(allow, pattern)| (pattern.len(), *allow))
            .is_none_or(|(allow, _)| *allow)
    }
}

/// `pattern` (con `*` y `$` final) coincide con el comienzo de `path`.
fn matches(pattern: &[u8], path: &[u8]) -> bool {
    match pattern.split_first() {
        None => true,
        Some((b'$', [])) => path.is_empty(),
        Some((b'*', rest)) => (0..=path.len()).any(|i| matches(rest, &path[i..])),
        Some((c, rest)) => path.first() == Some(c) && matches(rest, &path[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TXT: &str = "
User-agent: *
Disallow: /private
Allow: /private/open
Disallow: /*.json$

User-agent: unicorn
Disallow: /only-unicorn
";

    #[test]
    fn specific_group_replaces_wildcard() {
        let any = Robots::parse(TXT, "otro");
        assert!(!any.allows("/private/x"));
        assert!(any.allows("/only-unicorn"));
        let own = Robots::parse(TXT, "unicorn/0.1");
        assert!(own.allows("/private/x"));
        assert!(!own.allows("/only-unicorn/a"));
    }

    #[test]
    fn longest_rule_wins_and_wildcards_work() {
        let r = Robots::parse(TXT, "otro");
        assert!(r.allows("/private/open/doc"));
        assert!(!r.allows("/a/b.json"));
        assert!(r.allows("/a/b.json?x=1"));
        assert!(r.allows("/public"));
    }

    #[test]
    fn empty_disallow_allows_everything() {
        assert!(Robots::parse("User-agent: *\nDisallow:", "x").allows("/cualquiera"));
        assert!(Robots::parse("", "x").allows("/"));
    }
}
