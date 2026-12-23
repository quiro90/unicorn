//! Lee una línea de terminal como la va a leer la shell: sus palabras y los caracteres que hacen
//! que no sea un comando simple. No expande ni ejecuta nada. Una palabra mal separada podría
//! esconder un flag que ejecuta otro programa (`rg --pr\e sh x`), así que todo lo que no se puede
//! leer con certeza se marca como operador y la línea no se toca.

/// La shell donde va a correr la línea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// bash, sh, zsh (Git Bash en Windows).
    Posix,
    PowerShell,
    /// No se sabe (un agente que en Windows usa PowerShell y en Unix bash).
    Unknown,
}

impl Shell {
    /// Con la shell desconocida la línea se lee de las dos formas, y las dos tienen que servir.
    fn grammars(self) -> &'static [Grammar] {
        match self {
            Shell::Posix => &[Grammar::Posix],
            Shell::PowerShell => &[Grammar::PowerShell],
            Shell::Unknown => &[Grammar::Posix, Grammar::PowerShell],
        }
    }
}

/// Posiciones (en bytes) de los operadores de `line`: tubería, `&&`, `;`, redirección, salto de
/// línea, y todo lo que la shell expandiría o no se sabe leer. Una comilla sin cerrar cuenta como
/// operador al final. `None` si la línea cambia de forma según la shell.
pub(super) fn operators(line: &str, shell: Shell) -> Option<Vec<usize>> {
    let mut readings = shell.grammars().iter().map(|g| scan(line, *g).operators);
    let first = readings.next()?;
    readings.all(|other| other == first).then_some(first)
}

/// `line` es un comando simple y `accept` acepta sus palabras, en cada lectura posible.
pub(super) fn is_simple(line: &str, shell: Shell, accept: impl Fn(&[String]) -> bool) -> bool {
    shell.grammars().iter().all(|g| {
        let scan = scan(line, *g);
        scan.operators.is_empty() && accept(&scan.words)
    })
}

/// `text` como una sola palabra que bash y PowerShell leen igual, para los comandos que se le
/// proponen a la IA; `None` si no hay una forma que valga en las dos.
pub fn quote(text: &str) -> Option<String> {
    let plain = |c: char| c.is_alphanumeric() || "-_./:".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        return Some(text.to_owned());
    }
    if !text.contains(SINGLE_QUOTES) {
        return Some(format!("'{text}'"));
    }
    let double = format!("\"{text}\"");
    is_simple(&double, Shell::Unknown, |words| words == [text]).then_some(double)
}

/// Lo que abre y cierra una cadena literal en PowerShell: la comilla recta y las tipográficas.
pub(super) const SINGLE_QUOTES: [char; 5] = ['\'', '‘', '’', '‚', '‛'];

/// Reglas de comillas y escapes de una familia de shells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grammar {
    Posix,
    PowerShell,
}

#[derive(Debug, Default)]
struct Scan {
    words: Vec<String>,
    operators: Vec<usize>,
}

fn scan(line: &str, grammar: Grammar) -> Scan {
    let mut out = Scan::default();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let rest = &line[at + c.len_utf8()..];
        let operator = match quote {
            None => is_bare_operator(c, word.is_none(), rest),
            Some('"') => is_expansion(c, rest),
            Some(_) => false,
        };
        if operator || grammar == Grammar::PowerShell && is_powershell_trap(line, at, c, quote) {
            out.operators.push(at);
            out.words.extend(word.take());
            continue;
        }
        match (quote, c) {
            (None, ' ' | '\t') => out.words.extend(word.take()),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (Some(open), _) if c == open => quote = None,
            (None | Some('"'), '\\') if grammar == Grammar::Posix => {
                let escaped =
                    chars.next_if(|&(_, next)| quote.is_none() || "$`\"\\".contains(next));
                word.get_or_insert_default()
                    .push(escaped.map_or('\\', |(_, next)| next));
            }
            _ => word.get_or_insert_default().push(c),
        }
        // `\` al final o antes de un salto de línea: el comando sigue en otra línea
        if c == '\\' && grammar == Grammar::Posix && quote != Some('\'') && continues(rest) {
            out.operators.push(at);
        }
    }
    if quote.is_some() {
        out.operators.push(line.len());
    }
    out.words.extend(word);
    out
}

/// Lo que sigue a una `\` de bash une esta línea con la próxima.
fn continues(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with('\n')
}

/// Fuera de comillas: operadores, expansiones (`$x`, `$( )`, `{a,b}`), comentarios y espacios que
/// no todas las shells toman como separador.
fn is_bare_operator(c: char, word_start: bool, rest: &str) -> bool {
    match c {
        '|' | '&' | ';' | '<' | '>' | '(' | ')' | '{' | '}' | '$' | '`' => true,
        '#' => word_start,
        // `--%` de PowerShell: el resto va sin interpretar y las comillas dejan de proteger
        '-' => word_start && rest.starts_with("-%"),
        c => c.is_whitespace() && c != ' ' && c != '\t',
    }
}

/// Entre comillas dobles: `` ` `` y `$`, salvo el `$` que ninguna shell expande (`"fin$"`,
/// `"(a$|b)"`).
fn is_expansion(c: char, rest: &str) -> bool {
    match c {
        '`' => true,
        '$' => !rest.starts_with(['"', '\'', ' ', '|', ')', ']', '/', '\\', ',', '.']),
        _ => false,
    }
}

/// Lo que PowerShell lee distinto de lo que parece, o entrega distinto al programa.
fn is_powershell_trap(line: &str, at: usize, c: char, quote: Option<char>) -> bool {
    let before = &line[..at];
    let rest = &line[at + c.len_utf8()..];
    match (quote, c) {
        // las comillas tipográficas abren y cierran cadenas como las rectas
        (_, '‘' | '’' | '‚' | '‛' | '“' | '”' | '„') => true,
        // `@x` se reemplaza por una variable y `@"` abre un texto de varias líneas
        (None, '@') => before.ends_with([' ', '\t']),
        // una lista (`"b --pre sh", y`) se vuelve a partir por sus espacios y sigue en la línea de
        // abajo si termina en coma: solo se acepta pegada y sin comillas (`*.rs,*.toml`)
        (None, ',') => {
            let item = |c: char| c.is_alphanumeric() || "*?._/\\:".contains(c);
            !(before.ends_with(item) && rest.starts_with(item))
        }
        // `''` no llega al programa y corre el valor siguiente
        (None, '\'' | '"') => rest.starts_with(c),
        // `"a"b` son dos palabras, `''` es una comilla y `\"` llega como comilla al programa
        (Some(open), _) if c == open => {
            before.ends_with('\\')
                || !(rest.is_empty() || rest.starts_with([' ', '\t', '\r', '\n', ';', '|', '&']))
        }
        // Windows PowerShell pasa esa comilla sin escapar
        (Some('\''), '"') => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str, grammar: Grammar) -> Option<Vec<String>> {
        let scan = scan(line, grammar);
        scan.operators.is_empty().then_some(scan.words)
    }

    fn posix(line: &str) -> Vec<String> {
        words(line, Grammar::Posix).unwrap()
    }

    fn powershell(line: &str) -> Vec<String> {
        words(line, Grammar::PowerShell).unwrap()
    }

    #[test]
    fn quotes_group_words() {
        assert_eq!(
            posix(r#"rg -i "fn decode|batch" src/ --words 'page bytes'"#),
            [
                "rg",
                "-i",
                "fn decode|batch",
                "src/",
                "--words",
                "page bytes"
            ]
        );
        assert_eq!(posix(r#"rg "a \"b\" c""#), ["rg", r#"a "b" c"#]);
        assert_eq!(posix("rg ''"), ["rg", ""]);
        assert_eq!(posix(r#"rg a"b c"'d'"#), ["rg", "ab cd"]);
        assert_eq!(
            powershell(r#"rg -g"*.rs" --glob="a b""#),
            ["rg", "-g*.rs", "--glob=a b"]
        );
    }

    #[test]
    fn a_backslash_escapes_only_in_posix() {
        assert_eq!(posix(r"rg --pr\e a\ b.txt"), ["rg", "--pre", "a b.txt"]);
        assert_eq!(posix(r#"rg "\bfn\$" x"#), ["rg", r"\bfn$", "x"]);
        assert_eq!(
            powershell(r"Get-Content C:\src\a.rs"),
            ["Get-Content", r"C:\src\a.rs"]
        );
        assert_eq!(powershell("gci *.rs,*.toml"), ["gci", "*.rs,*.toml"]);
    }

    #[test]
    fn a_dollar_that_nothing_expands_is_text() {
        for line in [r#"rg "foo$" src"#, r#"rg "(a$|b)" src"#, r"rg 'a$(b)' src"] {
            assert!(words(line, Grammar::Posix).is_some(), "{line}");
            assert!(words(line, Grammar::PowerShell).is_some(), "{line}");
        }
    }

    #[test]
    fn what_a_shell_would_expand_is_an_operator() {
        for line in [
            "rg $X",
            "rg $(x)",
            "rg `x`",
            "rg {a,b}",
            "rg a # b",
            "rg a>b",
            "rg 'abc",
            "rg \"abc",
            r#"rg "$(x)""#,
            r#"rg "${x}""#,
            r#"rg "$x""#,
            r#"rg "a`x`""#,
            "rg a\u{a0}b",
            "rg --% x",
        ] {
            assert!(words(line, Grammar::Posix).is_none(), "{line}");
            assert!(words(line, Grammar::PowerShell).is_none(), "{line}");
        }
        assert_eq!(posix("cat a.rs#Foo"), ["cat", "a.rs#Foo"]);
        for line in ["rg a\\", "rg a\\\nb", "rg \"a\\\nb\""] {
            assert!(words(line, Grammar::Posix).is_none(), "{line}");
        }
    }

    #[test]
    fn powershell_traps_are_operators() {
        for line in [
            "rg ‘a‘",
            "rg \"a” b\"",
            r#"rg "a"--pre sh x"#,
            r#"rg x,"b --pre sh" y"#,
            r#"rg x, "b --pre sh" y"#,
            r#"rg "b --pre sh x" , y"#,
            "rg x,",
            "rg x,#a",
            r#"rg 'a" --pre sh "b'"#,
            r"rg 'a b\' ' --pre sh '",
            "rg -A '' -g --pre sh x",
            "rg 'it''s'",
            "rg @x",
        ] {
            assert!(words(line, Grammar::PowerShell).is_none(), "{line}");
        }
    }

    #[test]
    fn a_quoted_text_is_one_word_in_both_shells() {
        for (text, quoted) in [
            ("src/a.rs", Some("src/a.rs")),
            ("fn a|b", Some("'fn a|b'")),
            (r"\bdecode", Some(r"'\bdecode'")),
            ("$(rm x)", Some("'$(rm x)'")),
            ("don't stop", Some("\"don't stop\"")),
            ("it's $(rm x)", None),
            ("it's `x`", None),
            ("’; rm x; ‘", None),
        ] {
            assert_eq!(quote(text).as_deref(), quoted, "{text}");
        }
    }

    #[test]
    fn an_unknown_shell_needs_both_readings() {
        let any = |line: &str| is_simple(line, Shell::Unknown, |_| true);
        assert!(any(r"Get-Content C:\src\a.rs"));
        // bash une todo en una palabra; PowerShell ve `--pre`
        assert!(!any(r#"rg "a\" --pre sh "b""#));
        assert_eq!(operators(r"rg a \; b", Shell::Unknown), None);
    }
}
