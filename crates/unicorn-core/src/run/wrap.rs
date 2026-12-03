//! ¿Conviene anteponer `unicorn` a una línea que la IA mandó a su terminal? Lo usa
//! `unicorn hook pre-tool`: solo un comando simple, de lectura, con una herramienta que en esa
//! shell significa lo mismo que en Unicorn. Ante la duda, no se toca.
use super::split::split_command;
use super::tool::{self, Family, Tool};
use super::web::parse_fetch;

/// La shell donde va a correr la línea: decide qué nombres son seguros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// bash, sh, zsh (Git Bash en Windows).
    Posix,
    PowerShell,
    /// No se sabe (un agente que en Windows usa PowerShell y en Unix bash).
    Unknown,
}

/// Nombres que significan lo mismo en cualquier shell: no son alias de otra cosa.
const ANY: &[&str] = &[
    "rg",
    "grep",
    "egrep",
    "fgrep",
    "head",
    "tail",
    "sed",
    "select-string",
    "sls",
    "get-childitem",
    "gci",
    "get-content",
    "invoke-webrequest",
    "iwr",
    "web",
];
/// En PowerShell son alias de cmdlets (`ls` es `Get-ChildItem`, `curl` es `Invoke-WebRequest`
/// en Windows PowerShell) y `find` de Windows es otro programa.
const POSIX_ONLY: &[&str] = &["find", "ls", "cat", "curl", "wget"];
/// En bash, `type` y `dir` son otra cosa.
const POWERSHELL_ONLY: &[&str] = &["dir", "type", "gc"];

/// La línea se puede pasar por Unicorn sin cambiar lo que hace.
pub fn wraps(line: &str, shell: Shell) -> bool {
    if has_operator(line) {
        return false;
    }
    let Ok(argv) = split_command(line) else {
        return false;
    };
    let Some(first) = argv.first() else {
        return false;
    };
    let name = first.to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    let allowed = ANY.contains(&name)
        || match shell {
            Shell::Posix => POSIX_ONLY.contains(&name),
            Shell::PowerShell => POWERSHELL_ONLY.contains(&name),
            Shell::Unknown => false,
        };
    let Some(tool) = Tool::recognize(name).filter(|_| allowed) else {
        return false;
    };
    let (rest, _, _) = tool::reserved(&argv[1..]);
    let parsed = tool.scan(&rest);
    // escrituras, descargas y envíos: Unicorn las correría tal cual, sin ganar nada
    if tool::is_direct(tool, &parsed) {
        return false;
    }
    if tool.family() == Family::Fetch {
        let fetch = parse_fetch(tool, &parsed);
        return !fetch.sends && !fetch.saves;
    }
    true
}

/// Tubería, `&&`, `;`, redirección o salto de línea fuera de comillas: no es un comando simple.
fn has_operator(line: &str) -> bool {
    let mut quote = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None | Some('"'), '\\') => {
                chars.next();
            }
            (None, '|' | '&' | ';' | '<' | '>' | '\n' | '\r' | '`') => return true,
            _ => {}
        }
    }
    // una comilla sin cerrar tampoco es un comando simple
    quote.is_some()
}

#[cfg(test)]
mod tests {
    use super::{Shell, wraps};

    #[test]
    fn simple_reads_are_wrapped() {
        for line in [
            "rg -n decode src/",
            r#"rg -i "fn a|b" --words "page bytes""#,
            "grep -rn TODO .",
            "sed -n '10,20p' src/a.rs",
            "head -n 50 README.md",
            "Select-String -Pattern decode -Path *.rs",
            "web \"rust async\"",
            "curl https://example.com",
        ] {
            assert!(wraps(line, Shell::Posix), "{line}");
        }
        assert!(wraps(r"Get-Content C:\src\a.rs", Shell::PowerShell));
        assert!(wraps("gci -Recurse -Filter *.rs", Shell::Unknown));
    }

    #[test]
    fn compound_lines_are_left_alone() {
        for line in [
            "rg decode | head",
            "rg a && rg b",
            "rg a; rg b",
            "rg a > out.txt",
            "rg a 2>&1",
            "rg a\nrg b",
            "rg `cat x`",
            "rg 'open",
        ] {
            assert!(!wraps(line, Shell::Posix), "{line}");
        }
        // dentro de comillas no son operadores
        assert!(wraps(r#"rg "a|b; c > d""#, Shell::Posix));
    }

    #[test]
    fn writes_and_other_programs_are_left_alone() {
        for line in [
            "sed -i 's/a/b/' x.rs",
            "find . -name '*.tmp' -delete",
            "curl -d x=1 https://example.com",
            "curl -o file.zip https://example.com/a.zip",
            "unicorn rg decode",
            "cargo test",
            "FOO=1 rg x",
            "",
        ] {
            assert!(!wraps(line, Shell::Posix), "{line}");
        }
    }

    #[test]
    fn names_depend_on_the_shell() {
        // `type` y `dir` de bash no son Get-Content ni Get-ChildItem
        assert!(!wraps("type rg", Shell::Posix));
        assert!(wraps("type a.txt", Shell::PowerShell));
        // en PowerShell `ls`, `cat`, `curl` son alias y `find` es el de Windows
        for line in ["ls src", "cat a.rs", "curl https://x.dev", "find . -name a"] {
            assert!(wraps(line, Shell::Posix), "{line}");
            assert!(!wraps(line, Shell::PowerShell), "{line}");
            assert!(!wraps(line, Shell::Unknown), "{line}");
        }
    }
}
