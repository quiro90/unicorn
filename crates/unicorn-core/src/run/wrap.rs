//! ¿Conviene anteponer `unicorn` a una línea que la IA mandó a su terminal? Lo usa
//! `unicorn hook pre-tool`: solo un comando simple, de lectura, con una herramienta que en esa
//! shell significa lo mismo que en Unicorn. Ante la duda, no se toca.
use super::split::{Shell, is_simple, operators};
use super::tool::{self, Tool};

/// Cómo se invoca `program` (`unicorn` o la ruta del binario) en `shell`. Una ruta con
/// espacios va entre comillas, y en PowerShell con `&` (sin él, la cadena entre comillas no se
/// ejecuta). Sin saber la shell no hay forma común: queda `unicorn`, que depende del PATH.
pub fn invocation(program: &str, shell: Shell) -> String {
    if !program.contains([' ', '\t']) {
        return program.to_owned();
    }
    match shell {
        Shell::Posix => format!("\"{program}\""),
        Shell::PowerShell => format!("& \"{program}\""),
        Shell::Unknown => "unicorn".to_owned(),
    }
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
    "fd",
    "fdfind",
    "git grep",
];
/// En PowerShell son alias de cmdlets (`ls` es `Get-ChildItem`), y `find` y `tree` de Windows
/// son otros programas.
const POSIX_ONLY: &[&str] = &["find", "ls", "cat", "tree"];
/// En bash, `type` y `dir` son otra cosa.
const POWERSHELL_ONLY: &[&str] = &["dir", "type", "gc"];
/// Solo fuera de bash: Git Bash convierte `/S` en una ruta (`S:/`).
const NOT_POSIX: &[&str] = &["findstr"];

/// La línea con `unicorn` (cómo se invoca en esa shell) delante de cada comando de lectura, o
/// `None` si no se toca. Acepta las cadenas que los agentes escriben para ahorrar turnos: partes
/// unidas por `&&`, `;` o salto de línea, donde cada parte es una lectura de [`read_part`] o un
/// `cd DIR` (se conserva: la carpeta puede quedar para la próxima llamada).
///
/// Todo o nada: `unicorn` sale con 0 aunque `rg` no encuentre nada, así que envolver una sola
/// parte de `rg -q x && rm y` cambiaría si corre el `rm`. Entre lecturas solo cambia lo que se ve.
pub fn rewrite(line: &str, shell: Shell, unicorn: &str) -> Option<String> {
    let mut out = String::new();
    let mut reads = false;
    for (part, separator) in split_chain(line.trim(), shell)? {
        if is_cd(part, shell) {
            out.push_str(part);
        } else {
            out.push_str(&format!("{unicorn} {}", read_part(part, shell)?));
            reads = true;
        }
        out.push_str(separator);
    }
    reads.then(|| out.trim_end().to_owned())
}

/// Una lectura con lo que los agentes le agregan: `2>/dev/null`/`2>&1`/`2>$null` al final
/// (Unicorn ya informa los errores) y un único `| head -N` o `| Select-Object -First N` (Unicorn
/// ya limita la salida). Devuelve el comando sin eso, o `None` si no es una lectura.
fn read_part(part: &str, shell: Shell) -> Option<String> {
    let core = strip_head_pipe(part, shell)?;
    let core = powershell_alias(strip_stderr(core), shell);
    wraps(&core, shell).then_some(core)
}

/// Las partes de una cadena, cada una con el separador que la sigue (`" && "`, `"; "`, el salto
/// de línea, o `""` al final). Los demás operadores quedan dentro de la parte y los decide
/// [`read_part`]. `None` con una parte vacía, salvo la última después de `;` o un salto de línea.
fn split_chain(line: &str, shell: Shell) -> Option<Vec<(&str, &'static str)>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut skip_to = 0;
    for at in operators(line, shell)? {
        if at < skip_to {
            continue;
        }
        let rest = &line[at..];
        let (separator, len) = if rest.starts_with("&&") {
            (" && ", 2)
        } else if rest.starts_with(';') {
            ("; ", 1)
        } else if rest.starts_with("\r\n") {
            ("\r\n", 2)
        } else if rest.starts_with('\n') {
            ("\n", 1)
        } else {
            continue;
        };
        parts.push((line[start..at].trim(), separator));
        start = at + len;
        skip_to = start;
    }
    let last = line[start..].trim();
    let trailing_ok = matches!(parts.last(), Some((_, sep)) if *sep != " && ");
    if !(last.is_empty() && trailing_ok) {
        parts.push((last, ""));
    }
    let any_empty = parts.iter().any(|(part, _)| part.is_empty());
    (!any_empty).then_some(parts)
}

/// `cd DIR` o `Set-Location DIR`, sin nada más.
fn is_cd(part: &str, shell: Shell) -> bool {
    is_simple(part, shell, |argv| {
        argv.len() == 2 && matches!(argv[0].to_lowercase().as_str(), "cd" | "set-location")
    })
}

/// En PowerShell `ls` y `cat` son alias de `Get-ChildItem` y `Get-Content`: se escribe el cmdlet,
/// así Unicorn lee los flags como PowerShell (`ls -Recurse`) y hace lo mismo que el alias.
fn powershell_alias(line: &str, shell: Shell) -> String {
    let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
    let cmdlet = match first.to_lowercase().as_str() {
        "ls" if shell == Shell::PowerShell => "Get-ChildItem",
        "cat" if shell == Shell::PowerShell => "Get-Content",
        _ => return line.to_owned(),
    };
    format!("{cmdlet} {rest}").trim_end().to_owned()
}

/// Sin pipe, la línea; con un único pipe a `head -N` o `Select-Object -First N`, lo de antes;
/// con cualquier otro pipe, `None` (cambia lo que se ve).
fn strip_head_pipe(line: &str, shell: Shell) -> Option<&str> {
    let pipe = operators(line, shell)?
        .into_iter()
        .find(|&at| line[at..].starts_with('|'));
    let Some(at) = pipe else {
        return Some(line);
    };
    is_simple(&line[at + 1..], shell, |argv| is_limit(argv, shell)).then_some(line[..at].trim_end())
}

/// `head -20`, `head -n 20`, `head -n20`, `head --lines=20` (bash) o `Select-Object -First 20`
/// (PowerShell): solo cortan las primeras líneas.
fn is_limit(argv: &[String], shell: Shell) -> bool {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let posix = shell != Shell::PowerShell;
    let powershell = shell != Shell::Posix;
    match args.as_slice() {
        ["head"] => posix,
        ["head", n] => {
            posix
                && (n.strip_prefix('-').is_some_and(number)
                    || n.strip_prefix("-n").is_some_and(number)
                    || n.strip_prefix("--lines=").is_some_and(number))
        }
        ["head", "-n" | "--lines", n] => posix && number(n),
        [cmd, flag, n] => {
            powershell
                && matches!(cmd.to_lowercase().as_str(), "select-object" | "select")
                && flag.eq_ignore_ascii_case("-first")
                && number(n)
        }
        _ => false,
    }
}

/// Quita la redirección de errores del final (`2>/dev/null`, `2>&1`, `2>$null`). El `2` tiene que
/// estar suelto: en `rg x2>&1` es parte del patrón. Si estaba dentro de comillas, lo que queda
/// tiene una comilla abierta y [`wraps`] lo rechaza.
fn strip_stderr(line: &str) -> &str {
    let mut line = line.trim_end();
    loop {
        let rest = ["/dev/null", "&1", "$null"]
            .iter()
            .find_map(|target| line.strip_suffix(target))
            .and_then(|rest| rest.trim_end().strip_suffix("2>"))
            .filter(|rest| rest.ends_with([' ', '\t']));
        match rest {
            Some(rest) => line = rest.trim_end(),
            None => return line,
        }
    }
}

/// La línea se puede pasar por Unicorn sin cambiar lo que hace.
fn wraps(line: &str, shell: Shell) -> bool {
    is_simple(line, shell, |argv| is_read(argv, shell))
}

/// Una lectura con una herramienta que en `shell` es la que Unicorn conoce.
fn is_read(argv: &[String], shell: Shell) -> bool {
    let argv = tool::join_subcommand(argv);
    let Some(first) = argv.first() else {
        return false;
    };
    // `unzip -l`, `tar -tf`, `tar -xOf`…: Unicorn los responde leyendo el comprimido
    if super::archives::translate(&argv).is_some() {
        return true;
    }
    let name = tool::command_name(first);
    let name = name.as_str();
    let allowed = ANY.contains(&name)
        || match shell {
            Shell::Posix => POSIX_ONLY.contains(&name),
            Shell::PowerShell => POWERSHELL_ONLY.contains(&name) || NOT_POSIX.contains(&name),
            Shell::Unknown => NOT_POSIX.contains(&name),
        };
    let Some(tool) = Tool::recognize(name).filter(|_| allowed) else {
        return false;
    };
    let (rest, _, _) = tool::reserved(&argv[1..]);
    // escrituras y otros programas: Unicorn las correría tal cual, sin ganar nada
    !tool::is_direct(tool, &rest)
}

#[cfg(test)]
mod tests {
    use super::{Shell, invocation, rewrite, wraps};

    fn posix(line: &str) -> Option<String> {
        rewrite(line, Shell::Posix, "unicorn")
    }

    #[test]
    fn a_path_with_spaces_is_quoted_for_its_shell() {
        let spaced = "C:/Users/Ana B/.unicorn/bin/unicorn.exe";
        assert_eq!(
            invocation(spaced, Shell::Posix),
            "\"C:/Users/Ana B/.unicorn/bin/unicorn.exe\""
        );
        assert_eq!(
            invocation(spaced, Shell::PowerShell),
            "& \"C:/Users/Ana B/.unicorn/bin/unicorn.exe\""
        );
        assert_eq!(invocation(spaced, Shell::Unknown), "unicorn");
        let plain = "/home/ana/.unicorn/bin/unicorn";
        assert_eq!(invocation(plain, Shell::Unknown), plain);
        assert_eq!(invocation("unicorn", Shell::PowerShell), "unicorn");
    }

    #[test]
    fn rewrite_keeps_cd_and_drops_limits_and_stderr() {
        for (line, out) in [
            ("rg -n decode src/", "unicorn rg -n decode src/"),
            ("  rg x  ", "unicorn rg x"),
            ("cd src && rg -n decode", "cd src && unicorn rg -n decode"),
            (
                r#"cd "my dir" && cat a.rs"#,
                r#"cd "my dir" && unicorn cat a.rs"#,
            ),
            ("rg x | head -20", "unicorn rg x"),
            ("rg x | head -n 5", "unicorn rg x"),
            ("rg x | head -n5", "unicorn rg x"),
            ("rg x | head", "unicorn rg x"),
            ("rg x 2>/dev/null", "unicorn rg x"),
            ("rg x 2> /dev/null", "unicorn rg x"),
            ("grep -rn x . 2>&1 | head -50", "unicorn grep -rn x ."),
            (
                "cd src && rg -n decode 2>/dev/null | head -20",
                "cd src && unicorn rg -n decode",
            ),
            (r#"rg "a | head""#, r#"unicorn rg "a | head""#),
        ] {
            assert_eq!(posix(line).as_deref(), Some(out), "{line}");
        }
        assert_eq!(
            rewrite(
                "Get-Content a.rs | Select-Object -First 50",
                Shell::PowerShell,
                "unicorn"
            )
            .as_deref(),
            Some("unicorn Get-Content a.rs")
        );
        assert_eq!(
            rewrite("Select-String x *.rs 2>$null", Shell::PowerShell, "u").as_deref(),
            Some("u Select-String x *.rs")
        );
    }

    #[test]
    fn powershell_aliases_become_their_cmdlet() {
        let ps = |line: &str| rewrite(line, Shell::PowerShell, "unicorn");
        assert_eq!(
            ps("ls -Recurse src").as_deref(),
            Some("unicorn Get-ChildItem -Recurse src")
        );
        assert_eq!(ps("ls").as_deref(), Some("unicorn Get-ChildItem"));
        assert_eq!(
            ps("cat a.rs | Select-Object -First 20").as_deref(),
            Some("unicorn Get-Content a.rs")
        );
        assert_eq!(ps("type a.rs").as_deref(), Some("unicorn type a.rs"));
        // `curl` es Invoke-WebRequest o curl.exe según la versión: no se toca
        assert_eq!(ps("curl https://x.dev"), None);
        // en bash siguen siendo ls y cat
        assert_eq!(posix("ls src").as_deref(), Some("unicorn ls src"));
    }

    #[test]
    fn archive_tools_are_wrapped_only_to_look() {
        for shell in [Shell::Posix, Shell::PowerShell, Shell::Unknown] {
            assert_eq!(
                rewrite("unzip -l b.zip", shell, "u").as_deref(),
                Some("u unzip -l b.zip")
            );
            assert_eq!(
                rewrite("tar -xzOf l.tgz app.log", shell, "u").as_deref(),
                Some("u tar -xzOf l.tgz app.log")
            );
            for line in [
                "unzip b.zip",
                "tar -xzf l.tgz",
                "7z x p.7z",
                "Expand-Archive b.zip",
            ] {
                assert_eq!(rewrite(line, shell, "u"), None, "{line}");
            }
        }
    }

    #[test]
    fn chains_of_reads_are_rewritten_part_by_part() {
        for (line, out) in [
            (
                r#"cd "/c/my dir" && ls src/web/ src/; grep -n "^##\|^|" docs/f.md | head -50"#,
                r#"cd "/c/my dir" && unicorn ls src/web/ src/; unicorn grep -n "^##\|^|" docs/f.md"#,
            ),
            ("rg a src; rg b docs", "unicorn rg a src; unicorn rg b docs"),
            ("rg a;rg b", "unicorn rg a; unicorn rg b"),
            (
                "cd a && rg x && cat b.rs 2>/dev/null",
                "cd a && unicorn rg x && unicorn cat b.rs",
            ),
            ("rg a\nrg b", "unicorn rg a\nunicorn rg b"),
            ("rg a\r\nrg b", "unicorn rg a\r\nunicorn rg b"),
            ("rg a; cd b && ls;", "unicorn rg a; cd b && unicorn ls;"),
            ("cd src; rg a", "cd src; unicorn rg a"),
            ("rg x 2>&1; rg y", "unicorn rg x; unicorn rg y"),
        ] {
            assert_eq!(posix(line).as_deref(), Some(out), "{line}");
        }
        assert_eq!(
            rewrite(
                "Get-Content a.txt; Select-String x b.txt | Select-Object -First 5",
                Shell::PowerShell,
                "unicorn"
            )
            .as_deref(),
            Some("unicorn Get-Content a.txt; unicorn Select-String x b.txt")
        );
    }

    #[test]
    fn rewrite_leaves_other_compounds_alone() {
        for line in [
            "rg x | tail -5",
            "rg x | sort",
            "rg x | wc -l",
            "rg x | head -20 | sort",
            "rg x || head",
            "cat f | grep x",
            "rg x > out.txt",
            "rg x 2>/dev/null > out.txt",
            "cd a b && rg x",
            "pushd src && rg x",
            "cd src && cargo test",
            r#"rg "x 2>/dev/null"#,
            "rg x | Select-Object -First 5",
            // una parte que no es lectura deja toda la cadena como está
            "cargo build && rg x",
            "rg -q x && rm y",
            "rg a; rg b | sort",
            "rg a || rg b",
            "rg a & rg b",
            "rg a;; rg b",
            "; rg a",
            "rg a &&",
            "cd a && cd b",
            "cd a",
        ] {
            assert_eq!(posix(line), None, "{line}");
        }
        // `head` no es de PowerShell
        assert_eq!(rewrite("rg x | head -5", Shell::PowerShell, "u"), None);
    }

    #[test]
    fn simple_reads_are_wrapped() {
        for line in [
            "rg -n decode src/",
            r#"rg -i "fn a|b" --words "page bytes""#,
            "grep -rn TODO .",
            "sed -n '10,20p' src/a.rs",
            "head -n 50 README.md",
            "Select-String -Pattern decode -Path *.rs",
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
            // la web no es de Unicorn: va tal cual
            "curl https://example.com",
            "web \"rust async\"",
            "unicorn rg decode",
            "cargo test",
            "FOO=1 rg x",
            "",
        ] {
            assert!(!wraps(line, Shell::Posix), "{line}");
        }
    }

    #[test]
    fn new_tools_are_wrapped_where_they_mean_the_same() {
        for line in [
            "fd decode src",
            "fdfind -e rs",
            "git grep -n decode",
            "tree -L 2 src",
        ] {
            assert!(wraps(line, Shell::Posix), "{line}");
        }
        assert!(wraps("git grep -n decode", Shell::PowerShell));
        assert!(wraps("findstr /S /N decode *.rs", Shell::PowerShell));
        assert!(wraps("findstr /S /N decode *.rs", Shell::Unknown));
        // `tree` de Windows es otro formato; `findstr` en Git Bash recibe `/S` como ruta;
        // `git` con otro subcomando y `fd -x` no se tocan
        assert!(!wraps("tree src", Shell::PowerShell));
        assert!(!wraps("findstr /S x *.rs", Shell::Posix));
        for line in [
            "git log",
            "git status",
            "git",
            "fd -x rm",
            "tree -o out.txt",
        ] {
            assert!(!wraps(line, Shell::Posix), "{line}");
        }
    }

    #[test]
    fn a_hidden_program_or_write_is_never_rewritten() {
        for line in [
            r"rg --pr\e sh x",
            "rg {--pre,sh} x",
            r#"rg --pre$IFS"sh" x"#,
            r#"rg "$(touch x)" src"#,
            "rg $(touch x) src",
            "rg <(touch x) src",
            "rg $'a' src",
            r#"cd "$(touch x)" && rg a"#,
            "cd .>out && rg a",
            "cd a # b && rg x",
            "git grep --open=sh x",
            "git grep -nOsh x",
            "tree -R -L 2",
            "tree -Lo 2 out.txt",
            "tree -L2o out.txt",
            "rg x2>&1",
        ] {
            assert_eq!(posix(line), None, "{line}");
        }
        for line in [
            "rg x ’; Set-Content out.txt si; echo ‘",
            r#"rg "a\" --pre sh "b""#,
            r#"rg "a"--pre sh x"#,
            r#"rg "b --pre sh x" , y"#,
            "fd x,\nrg -x sh",
            "rg --% '|touch x'",
            "rg \"$(touch x)\"",
        ] {
            assert_eq!(rewrite(line, Shell::PowerShell, "u"), None, "{line}");
            assert_eq!(rewrite(line, Shell::Unknown, "u"), None, "{line}");
        }
        // bash leería `--pre`, PowerShell no
        assert_eq!(rewrite(r"rg --pr\e sh x", Shell::Unknown, "u"), None);
    }

    #[test]
    fn patterns_with_shell_characters_are_still_rewritten() {
        for line in [
            r#"rg "foo$" src"#,
            "rg 'a$(b)' src",
            r#"rg "(a|b)" src"#,
            r"find . -name \*.rs",
            "cat a.rs#Foo",
            "git grep --only-matching x",
        ] {
            assert_eq!(posix(line), Some(format!("unicorn {line}")), "{line}");
        }
        assert_eq!(
            rewrite(r"Get-Content C:\src\a.rs", Shell::Unknown, "u").as_deref(),
            Some(r"u Get-Content C:\src\a.rs")
        );
    }

    #[test]
    fn names_depend_on_the_shell() {
        // `type` y `dir` de bash no son Get-Content ni Get-ChildItem
        assert!(!wraps("type rg", Shell::Posix));
        assert!(wraps("type a.txt", Shell::PowerShell));
        // en PowerShell `ls` y `cat` son alias y `find` es el de Windows
        for line in ["ls src", "cat a.rs", "find . -name a"] {
            assert!(wraps(line, Shell::Posix), "{line}");
            assert!(!wraps(line, Shell::PowerShell), "{line}");
            assert!(!wraps(line, Shell::Unknown), "{line}");
        }
    }
}
