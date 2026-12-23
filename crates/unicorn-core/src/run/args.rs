//! Lectura de argumentos al estilo de cada herramienta: flags (con o sin valor) y posicionales.
//! No valida nada: solo sabe qué flags consumen un valor, para no confundir un valor con el
//! patrón o con una ruta.

/// Un argumento ya clasificado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    /// Flag con su valor si lo lleva (`-A 3`, `-A3`, `--context=3`, `-g '*.rs'`).
    Flag(String, Option<String>),
    Positional(String),
}

/// Cómo escribe sus flags una herramienta.
#[derive(Debug, Clone, Copy)]
pub enum Style {
    /// `-x`, `-xVALOR`, `--largo`, `--largo=VALOR`; `--` corta las opciones (rg, grep, sed…).
    Gnu,
    /// `-Name valor` y `-Switch` sin distinguir mayúsculas (PowerShell).
    PowerShell,
    /// `find`: lo que va antes de la primera expresión son rutas; las expresiones son `-name X`.
    Find,
    /// `findstr`: `/S`, `/C:texto`; el nombre va en minúsculas (Windows no distingue).
    Slash,
}

/// Separa `args` según `style`; `takes_value(flag)` dice si el flag consume un valor.
pub fn scan(args: &[String], style: Style, takes_value: impl Fn(&str) -> bool) -> Vec<Arg> {
    if matches!(style, Style::Slash) {
        return args.iter().map(|a| slash_arg(a)).collect();
    }
    let mut out = vec![];
    let mut rest = args.iter();
    let mut options_done = false;
    while let Some(a) = rest.next() {
        if options_done || a.len() < 2 || !a.starts_with('-') {
            out.push(Arg::Positional(a.clone()));
            continue;
        }
        let gnu = matches!(style, Style::Gnu);
        if gnu && a == "--" {
            options_done = true;
            continue;
        }
        if gnu && !a.starts_with("--") {
            short_flags(&a[1..], &mut rest, &takes_value, &mut out);
            continue;
        }
        let (attached, known_as) = match style {
            Style::PowerShell => (a.split_once(':'), a.to_lowercase()),
            Style::Gnu => (a.split_once('='), a.clone()),
            _ => (None, a.clone()),
        };
        out.push(match attached {
            Some((name, value)) => Arg::Flag(name.to_owned(), Some(value.to_owned())),
            None if takes_value(&known_as) => Arg::Flag(a.clone(), rest.next().cloned()),
            None => Arg::Flag(a.clone(), None),
        });
    }
    out
}

/// `-inA3`: flags cortos juntos; el primero que toma valor se queda con el resto o, si no queda
/// nada, con el argumento siguiente.
fn short_flags(
    bundle: &str,
    rest: &mut std::slice::Iter<String>,
    takes_value: &impl Fn(&str) -> bool,
    out: &mut Vec<Arg>,
) {
    let mut left = bundle;
    while let Some(c) = left.chars().next() {
        let after = &left[c.len_utf8()..];
        let name = format!("-{c}");
        if takes_value(&name) {
            let attached = (!after.is_empty()).then(|| after.to_owned());
            out.push(Arg::Flag(name, attached.or_else(|| rest.next().cloned())));
            return;
        }
        // `-5` (grep: contexto) o `-n5`: dígitos sueltos son el valor de `-NUM`
        if c.is_ascii_digit() {
            let end = left
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(left.len());
            out.push(Arg::Flag("-NUM".into(), Some(left[..end].to_owned())));
            left = &left[end..];
        } else {
            out.push(Arg::Flag(name, None));
            left = after;
        }
    }
}

/// `/S` → `/s`; `/C:texto` → (`/c`, `texto`); lo que no empieza con `/` (o no es un nombre de
/// letras, como `/a/b`) es posicional.
fn slash_arg(a: &str) -> Arg {
    let Some(body) = a.strip_prefix('/') else {
        return Arg::Positional(a.to_owned());
    };
    let (name, value) = match body.split_once(':') {
        Some((n, v)) => (n, Some(v.to_owned())),
        None => (body, None),
    };
    if name.is_empty() || name.len() > 7 || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Arg::Positional(a.to_owned());
    }
    Arg::Flag(format!("/{}", name.to_lowercase()), value)
}

/// Valor del primer flag que está en `names`.
pub fn value<'a>(args: &'a [Arg], names: &[&str]) -> Option<&'a str> {
    args.iter().find_map(|a| match a {
        Arg::Flag(n, Some(v)) if names.contains(&n.as_str()) => Some(v.as_str()),
        _ => None,
    })
}

/// Todos los valores de los flags en `names`, en orden.
pub fn values<'a>(args: &'a [Arg], names: &[&str]) -> Vec<&'a str> {
    args.iter()
        .filter_map(|a| match a {
            Arg::Flag(n, Some(v)) if names.contains(&n.as_str()) => Some(v.as_str()),
            _ => None,
        })
        .collect()
}

/// Algún flag de `names` está presente.
pub fn has(args: &[Arg], names: &[&str]) -> bool {
    args.iter()
        .any(|a| matches!(a, Arg::Flag(n, _) if names.contains(&n.as_str())))
}

/// Como [`values`], sin distinguir mayúsculas (PowerShell).
pub fn values_ci<'a>(args: &'a [Arg], names: &[&str]) -> Vec<&'a str> {
    args.iter()
        .filter_map(|a| match a {
            Arg::Flag(n, Some(v)) if names.iter().any(|x| x.eq_ignore_ascii_case(n)) => {
                Some(v.as_str())
            }
            _ => None,
        })
        .collect()
}

pub fn positionals(args: &[Arg]) -> Vec<&str> {
    args.iter()
        .filter_map(|a| match a {
            Arg::Positional(p) => Some(p.as_str()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn slash_flags_are_lowercased_and_carry_their_value() {
        let got = scan(
            &s(&["/S", "/n", "/C:fn decode", "/OFF", "pat", "*.rs", "/a/b"]),
            Style::Slash,
            |_| false,
        );
        assert_eq!(
            got,
            vec![
                Arg::Flag("/s".into(), None),
                Arg::Flag("/n".into(), None),
                Arg::Flag("/c".into(), Some("fn decode".into())),
                Arg::Flag("/off".into(), None),
                Arg::Positional("pat".into()),
                Arg::Positional("*.rs".into()),
                Arg::Positional("/a/b".into()),
            ]
        );
    }

    #[test]
    fn gnu_short_flags_group_and_take_values() {
        let takes = |f: &str| matches!(f, "-A" | "-g" | "-e" | "--glob");
        let got = scan(
            &s(&["-inA3", "-g", "*.rs", "--glob=*.md", "pat", "--", "-x"]),
            Style::Gnu,
            takes,
        );
        assert_eq!(
            got,
            vec![
                Arg::Flag("-i".into(), None),
                Arg::Flag("-n".into(), None),
                Arg::Flag("-A".into(), Some("3".into())),
                Arg::Flag("-g".into(), Some("*.rs".into())),
                Arg::Flag("--glob".into(), Some("*.md".into())),
                Arg::Positional("pat".into()),
                Arg::Positional("-x".into()),
            ]
        );
    }

    #[test]
    fn digits_are_a_context_count() {
        let got = scan(&s(&["-5", "x"]), Style::Gnu, |_| false);
        assert_eq!(got[0], Arg::Flag("-NUM".into(), Some("5".into())));
    }

    #[test]
    fn powershell_parameters_ignore_case() {
        let takes = |f: &str| f == "-pattern" || f == "-path";
        let got = scan(
            &s(&["-Pattern", "x", "-Path:src", "-Recurse"]),
            Style::PowerShell,
            takes,
        );
        assert_eq!(value(&got, &["-Pattern"]), Some("x"));
        assert_eq!(values_ci(&got, &["-path"]), vec!["src"]);
        assert!(got.contains(&Arg::Flag("-Recurse".into(), None)));
    }
}
