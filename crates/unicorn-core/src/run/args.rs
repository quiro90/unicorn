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
    let mut out = vec![];
    let mut i = 0;
    let mut options_done = false;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if matches!(style, Style::Slash) {
            out.push(slash_arg(a));
            continue;
        }
        let is_flag = !options_done && a.len() > 1 && a.starts_with('-') && a != "-";
        if !is_flag {
            out.push(Arg::Positional(a.clone()));
            continue;
        }
        if a == "--" && matches!(style, Style::Gnu) {
            options_done = true;
            continue;
        }
        match style {
            Style::Gnu if a.starts_with("--") => {
                if let Some((name, value)) = a.split_once('=') {
                    out.push(Arg::Flag(name.to_owned(), Some(value.to_owned())));
                } else if takes_value(a) && i < args.len() {
                    out.push(Arg::Flag(a.clone(), Some(args[i].clone())));
                    i += 1;
                } else {
                    out.push(Arg::Flag(a.clone(), None));
                }
            }
            Style::Gnu => {
                // `-inA3`: flags cortos juntos; el primero que toma valor se queda con el resto
                let chars: Vec<char> = a[1..].chars().collect();
                let mut k = 0;
                while k < chars.len() {
                    let name = format!("-{}", chars[k]);
                    k += 1;
                    if takes_value(&name) {
                        let rest: String = chars[k..].iter().collect();
                        if !rest.is_empty() {
                            out.push(Arg::Flag(name, Some(rest)));
                        } else if i < args.len() {
                            out.push(Arg::Flag(name, Some(args[i].clone())));
                            i += 1;
                        } else {
                            out.push(Arg::Flag(name, None));
                        }
                        break;
                    }
                    // `-5` (grep: contexto) o `-n5`: dígitos sueltos son el valor de `-NUM`
                    if chars[k - 1].is_ascii_digit() {
                        let digits: String = chars[k - 1..]
                            .iter()
                            .take_while(|c| c.is_ascii_digit())
                            .collect();
                        k += digits.len() - 1;
                        out.push(Arg::Flag("-NUM".into(), Some(digits)));
                        continue;
                    }
                    out.push(Arg::Flag(name, None));
                }
            }
            Style::PowerShell => {
                let (name, value) = match a.split_once(':') {
                    Some((n, v)) => (n.to_owned(), Some(v.to_owned())),
                    None => (a.clone(), None),
                };
                if value.is_some() {
                    out.push(Arg::Flag(name, value));
                } else if takes_value(&name.to_lowercase()) && i < args.len() {
                    out.push(Arg::Flag(name, Some(args[i].clone())));
                    i += 1;
                } else {
                    out.push(Arg::Flag(name, None));
                }
            }
            Style::Slash => unreachable!("resuelto arriba"),
            Style::Find => {
                if takes_value(a) && i < args.len() {
                    out.push(Arg::Flag(a.clone(), Some(args[i].clone())));
                    i += 1;
                } else {
                    out.push(Arg::Flag(a.clone(), None));
                }
            }
        }
    }
    out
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
