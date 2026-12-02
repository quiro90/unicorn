//! Separa una línea de comando en argumentos, como una shell POSIX sin expandir nada: comillas
//! simples (literales), dobles (con `\"` y `\\`) y barra invertida fuera de comillas. No hay
//! variables, globs, tuberías ni redirecciones: Unicorn nunca pasa la línea por una shell.
use anyhow::{Result, bail};

pub fn split_command(line: &str) -> Result<Vec<String>> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut started = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => cur.push(c),
                        None => bail!("falta cerrar una comilla simple"),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') if matches!(chars.peek(), Some('"' | '\\')) => {
                            cur.push(chars.next().unwrap_or('\\'))
                        }
                        Some(c) => cur.push(c),
                        None => bail!("falta cerrar una comilla doble"),
                    }
                }
            }
            // la barra invertida solo escapa lo que una shell interpretaría: en Windows es el
            // separador de rutas
            '\\' if matches!(chars.peek(), Some(' ' | '"' | '\'' | '\\')) => {
                started = true;
                cur.push(chars.next().unwrap_or('\\'));
            }
            c if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                started = true;
                cur.push(c);
            }
        }
    }
    if started {
        out.push(cur);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::split_command;

    fn split(s: &str) -> Vec<String> {
        split_command(s).unwrap()
    }

    #[test]
    fn quotes_group_and_nothing_expands() {
        assert_eq!(
            split(r#"rg -i "fn decode|batch" src/ --words 'page bytes'"#),
            [
                "rg",
                "-i",
                "fn decode|batch",
                "src/",
                "--words",
                "page bytes"
            ]
        );
        assert_eq!(
            split("rg $HOME *.rs | cat > x"),
            ["rg", "$HOME", "*.rs", "|", "cat", ">", "x"]
        );
        assert_eq!(split(r#"rg "a \"b\" c""#), ["rg", r#"a "b" c"#]);
        assert_eq!(split("rg ''"), ["rg", ""]);
    }

    #[test]
    fn windows_paths_keep_their_backslashes() {
        assert_eq!(
            split(r"Get-Content C:\src\a.rs"),
            ["Get-Content", r"C:\src\a.rs"]
        );
        assert_eq!(split(r"cat a\ b.txt"), ["cat", "a b.txt"]);
    }

    #[test]
    fn an_open_quote_is_an_error() {
        assert!(split_command("rg 'abc").is_err());
        assert!(split_command("rg \"abc").is_err());
    }
}
