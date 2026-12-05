//! Lista blanca de comandos, palabras reservadas (`--words`, `--weight`) y lo que no se permite.
use super::args::{self, Arg, Style};

/// Qué hace la herramienta: decide cómo se lee su salida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Busca contenido: `ruta:línea:texto`.
    Search,
    /// Lista archivos.
    Files,
    /// Lee un archivo.
    Read,
    /// `web` de Unicorn.
    Web,
    /// `curl` / `Invoke-WebRequest`: página informativa o descarga.
    Fetch,
}

/// Herramienta reconocida, con su nombre canónico.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Rg,
    Grep,
    SelectString,
    Find,
    Ls,
    GetChildItem,
    Cat,
    Head,
    Tail,
    Sed,
    GetContent,
    Web,
    Curl,
    InvokeWebRequest,
    Fd,
    Tree,
    /// `git grep`: el único subcomando de git que se acepta (ver [`join_subcommand`]).
    GitGrep,
    /// `findstr` de Windows: flags con `/`.
    Findstr,
}

impl Tool {
    /// El comando como lo escribe la IA (cmdlets y alias de PowerShell sin distinguir mayúsculas).
    pub fn recognize(cmd: &str) -> Option<Tool> {
        let lower = cmd.to_lowercase();
        let lower = lower.strip_suffix(".exe").unwrap_or(&lower);
        Some(match lower {
            "rg" => Tool::Rg,
            "grep" | "egrep" | "fgrep" => Tool::Grep,
            "select-string" | "sls" => Tool::SelectString,
            "find" => Tool::Find,
            "ls" => Tool::Ls,
            "get-childitem" | "gci" | "dir" => Tool::GetChildItem,
            "cat" => Tool::Cat,
            "head" => Tool::Head,
            "tail" => Tool::Tail,
            "sed" => Tool::Sed,
            "get-content" | "gc" | "type" => Tool::GetContent,
            "web" => Tool::Web,
            "curl" => Tool::Curl,
            "invoke-webrequest" | "iwr" | "wget" => Tool::InvokeWebRequest,
            "fd" | "fdfind" => Tool::Fd,
            "tree" => Tool::Tree,
            "git grep" => Tool::GitGrep,
            "findstr" => Tool::Findstr,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Rg => "rg",
            Tool::Grep => "grep",
            Tool::SelectString => "Select-String",
            Tool::Find => "find",
            Tool::Ls => "ls",
            Tool::GetChildItem => "Get-ChildItem",
            Tool::Cat => "cat",
            Tool::Head => "head",
            Tool::Tail => "tail",
            Tool::Sed => "sed",
            Tool::GetContent => "Get-Content",
            Tool::Web => "web",
            Tool::Curl => "curl",
            Tool::InvokeWebRequest => "Invoke-WebRequest",
            Tool::Fd => "fd",
            Tool::Tree => "tree",
            Tool::GitGrep => "git grep",
            Tool::Findstr => "findstr",
        }
    }

    pub fn family(self) -> Family {
        match self {
            Tool::Rg | Tool::Grep | Tool::SelectString | Tool::GitGrep | Tool::Findstr => {
                Family::Search
            }
            Tool::Find | Tool::Ls | Tool::GetChildItem | Tool::Fd | Tool::Tree => Family::Files,
            Tool::Cat | Tool::Head | Tool::Tail | Tool::Sed | Tool::GetContent => Family::Read,
            Tool::Web => Family::Web,
            Tool::Curl | Tool::InvokeWebRequest => Family::Fetch,
        }
    }

    /// Cmdlet de PowerShell (se ejecuta con `pwsh`).
    pub fn is_powershell(self) -> bool {
        matches!(
            self,
            Tool::SelectString | Tool::GetChildItem | Tool::GetContent | Tool::InvokeWebRequest
        )
    }

    pub fn style(self) -> Style {
        match self {
            _ if self.is_powershell() => Style::PowerShell,
            Tool::Find => Style::Find,
            Tool::Findstr => Style::Slash,
            _ => Style::Gnu,
        }
    }

    /// El flag consume el valor que le sigue.
    pub fn takes_value(self, flag: &str) -> bool {
        let flags: &[&str] = match self {
            Tool::Rg => RG_VALUE_FLAGS,
            Tool::Grep => GREP_VALUE_FLAGS,
            Tool::GitGrep => GIT_GREP_VALUE_FLAGS,
            Tool::Fd => FD_VALUE_FLAGS,
            Tool::Tree => TREE_VALUE_FLAGS,
            Tool::SelectString => SELECT_STRING_VALUE_FLAGS,
            Tool::GetChildItem => GET_CHILD_ITEM_VALUE_FLAGS,
            Tool::GetContent => GET_CONTENT_VALUE_FLAGS,
            Tool::InvokeWebRequest => INVOKE_WEB_REQUEST_VALUE_FLAGS,
            Tool::Find => FIND_VALUE_FLAGS,
            Tool::Head | Tool::Tail => HEAD_TAIL_VALUE_FLAGS,
            Tool::Sed => SED_VALUE_FLAGS,
            Tool::Curl => CURL_VALUE_FLAGS,
            Tool::Ls | Tool::Cat | Tool::Web | Tool::Findstr => &[],
        };
        flags.contains(&flag)
    }

    /// Clasifica los argumentos con el estilo de la herramienta.
    pub fn scan(self, argv: &[String]) -> Vec<Arg> {
        args::scan(argv, self.style(), |f| self.takes_value(f))
    }
}

/// `git grep …` llega como dos argumentos; Unicorn lo trata como un solo comando (`"git grep"`)
/// para que `git` con cualquier otro subcomando nunca se reconozca.
pub fn join_subcommand(argv: &[String]) -> Vec<String> {
    match argv {
        [git, grep, rest @ ..] if git.eq_ignore_ascii_case("git") && grep == "grep" => {
            std::iter::once("git grep".to_owned())
                .chain(rest.iter().cloned())
                .collect()
        }
        _ => argv.to_vec(),
    }
}

/// Saca `--words X`, `--words=X`, `--weight X` y `--weight=X` estén donde estén.
pub fn reserved(argv: &[String]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut rest = vec![];
    let (mut words, mut weight) = (vec![], vec![]);
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        i += 1;
        let target = match a.split_once('=') {
            Some(("--words", v)) => {
                words.push(v.to_owned());
                continue;
            }
            Some(("--weight", v)) => {
                weight.push(v.to_owned());
                continue;
            }
            _ if a == "--words" => &mut words,
            _ if a == "--weight" => &mut weight,
            _ => {
                rest.push(a.clone());
                continue;
            }
        };
        if let Some(v) = argv.get(i) {
            target.push(v.clone());
            i += 1;
        }
    }
    let split = |v: Vec<String>| -> Vec<String> {
        v.iter()
            .flat_map(|s| s.split([' ', ',']).map(str::to_owned).collect::<Vec<_>>())
            .filter(|s| !s.is_empty())
            .collect()
    };
    (rest, split(words), split(weight))
}

/// Lo único que no se ejecuta: espera para siempre y la IA pierde el turno. Lo demás pasa a la
/// herramienta real; quien decide si una acción necesita permiso es el agente, no Unicorn.
pub fn refusal(tool: Tool, parsed: &[Arg]) -> Option<String> {
    match tool {
        Tool::Tail if args::has(parsed, &["-f", "-F", "--follow"]) => {
            Some("tail -f never ends: use tail -n N".into())
        }
        _ => None,
    }
}

/// No es una lectura (escribe, borra o ejecuta otro programa): se ejecuta la herramienta real
/// tal cual y su salida vuelve sin rankear. Rankearla daría "0 resultados" y un strike falso.
pub fn is_direct(tool: Tool, parsed: &[Arg]) -> bool {
    let has = |names: &[&str]| args::has(parsed, names);
    match tool {
        Tool::Find => has(&[
            "-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprintf", "-fprint0",
            "-fls",
        ]),
        Tool::Rg => has(&["--pre", "--pre-glob", "--hostname-bin"]),
        Tool::Fd => has(&["-x", "--exec", "-X", "--exec-batch"]),
        Tool::Tree => has(&["-o"]),
        Tool::GitGrep => has(&["-O", "--open-files-in-pager"]),
        Tool::Sed => !sed_prints_only(parsed),
        _ => false,
    }
}

/// Flags de `sed` que solo cambian cómo se lee. GNU sed acepta abreviaturas (`--in-pl` es
/// `--in-place`), así que cualquier otro flag cuenta como "no es solo lectura".
const SED_FLAGS: &[&str] = &[
    "-n",
    "--quiet",
    "--silent",
    "-e",
    "--expression",
    "-E",
    "-r",
    "--regexp-extended",
    "-z",
    "--null-data",
    "--zero-terminated",
    "-u",
    "--unbuffered",
    "--posix",
    "--debug",
    "--help",
    "--version",
];

/// `sed` que solo imprime: `-n` con scripts `A,Bp`, `Ap`, `A,$p` o `/re/p`, y flags de lectura.
fn sed_prints_only(parsed: &[Arg]) -> bool {
    let unknown_flag = parsed
        .iter()
        .any(|a| matches!(a, Arg::Flag(n, _) if !SED_FLAGS.contains(&n.as_str())));
    if unknown_flag {
        return false;
    }
    let mut scripts = args::values(parsed, &["-e", "--expression"]);
    if scripts.is_empty() {
        scripts = args::positionals(parsed).into_iter().take(1).collect();
    }
    let printing = |s: &str| {
        s.split([';', '\n']).all(|part| {
            let p = part.trim();
            let addr = p.strip_suffix('p').unwrap_or("x");
            !addr.is_empty()
                && (addr
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ',' || c == '$')
                    || is_regex_address(addr))
        })
    };
    !scripts.is_empty() && scripts.iter().all(|s| printing(s))
}

/// Una sola dirección `/re/`: la primera `/` sin escapar después de la inicial tiene que ser la
/// última. `/x/e comando/` es la dirección `/x/` y el comando `e` (ejecuta): no es solo lectura.
fn is_regex_address(addr: &str) -> bool {
    let Some(body) = addr.strip_prefix('/') else {
        return false;
    };
    let mut escaped = false;
    for (i, c) in body.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '/' => return i > 0 && i + 1 == body.len(),
            _ => {}
        }
    }
    false
}

// Flags que consumen el valor que les sigue, por herramienta (ver `Tool::takes_value`).
const RG_VALUE_FLAGS: &[&str] = &[
    "-e",
    "--regexp",
    "-f",
    "--file",
    "-g",
    "--glob",
    "--iglob",
    "-t",
    "--type",
    "-T",
    "--type-not",
    "-A",
    "--after-context",
    "-B",
    "--before-context",
    "-C",
    "--context",
    "-m",
    "--max-count",
    "-M",
    "--max-columns",
    "-j",
    "--threads",
    "-d",
    "--max-depth",
    "--maxdepth",
    "-E",
    "--encoding",
    "-r",
    "--replace",
    "--sort",
    "--sortr",
    "--color",
    "--colors",
    "--context-separator",
    "--field-context-separator",
    "--field-match-separator",
    "--path-separator",
    "--max-filesize",
    "--type-add",
    "--type-clear",
    "--engine",
    "--ignore-file",
    "--pre",
    "--pre-glob",
];
const GREP_VALUE_FLAGS: &[&str] = &[
    "-e",
    "--regexp",
    "-f",
    "--file",
    "-A",
    "--after-context",
    "-B",
    "--before-context",
    "-C",
    "--context",
    "-m",
    "--max-count",
    "--include",
    "--exclude",
    "--exclude-dir",
    "-d",
    "--directories",
    "-D",
    "--devices",
    "--label",
];
const GIT_GREP_VALUE_FLAGS: &[&str] = &[
    "-e",
    "-f",
    "-A",
    "--after-context",
    "-B",
    "--before-context",
    "-C",
    "--context",
    "-m",
    "--max-count",
    "--max-depth",
    "--threads",
    "-O",
    "--open-files-in-pager",
];
const FD_VALUE_FLAGS: &[&str] = &[
    "-e",
    "--extension",
    "-t",
    "--type",
    "-d",
    "--max-depth",
    "--min-depth",
    "--exact-depth",
    "-E",
    "--exclude",
    "-x",
    "--exec",
    "-X",
    "--exec-batch",
    "-c",
    "--color",
    "-j",
    "--threads",
    "-S",
    "--size",
    "--changed-within",
    "--changed-before",
    "-o",
    "--owner",
    "--base-directory",
    "--path-separator",
    "--search-path",
    "--max-results",
    "--ignore-file",
    "--format",
];
const TREE_VALUE_FLAGS: &[&str] = &[
    "-L",
    "-P",
    "-I",
    "-o",
    "-H",
    "-T",
    "--filelimit",
    "--timefmt",
    "--charset",
    "--sort",
];
const SELECT_STRING_VALUE_FLAGS: &[&str] = &[
    "-pattern",
    "-path",
    "-literalpath",
    "-include",
    "-exclude",
    "-context",
    "-encoding",
];
const GET_CHILD_ITEM_VALUE_FLAGS: &[&str] = &[
    "-path",
    "-literalpath",
    "-filter",
    "-include",
    "-exclude",
    "-depth",
    "-attributes",
];
const GET_CONTENT_VALUE_FLAGS: &[&str] = &[
    "-path",
    "-literalpath",
    "-totalcount",
    "-head",
    "-first",
    "-tail",
    "-last",
    "-encoding",
    "-readcount",
    "-delimiter",
];
const INVOKE_WEB_REQUEST_VALUE_FLAGS: &[&str] = &[
    "-uri",
    "-outfile",
    "-method",
    "-body",
    "-infile",
    "-headers",
    "-useragent",
    "-timeoutsec",
    "-maximumredirection",
];
const FIND_VALUE_FLAGS: &[&str] = &[
    "-name",
    "-iname",
    "-path",
    "-ipath",
    "-wholename",
    "-iwholename",
    "-regex",
    "-iregex",
    "-type",
    "-maxdepth",
    "-mindepth",
    "-newer",
    "-mtime",
    "-mmin",
    "-size",
    "-perm",
    "-user",
    "-group",
    "-printf",
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "-fprint",
    "-fprintf",
    "-fprint0",
    "-fls",
];
const HEAD_TAIL_VALUE_FLAGS: &[&str] = &["-n", "--lines", "-c", "--bytes"];
const SED_VALUE_FLAGS: &[&str] = &["-e", "--expression", "-f", "--file"];
const CURL_VALUE_FLAGS: &[&str] = &[
    "-o",
    "--output",
    "-d",
    "--data",
    "--data-raw",
    "--data-binary",
    "--data-urlencode",
    "-F",
    "--form",
    "-T",
    "--upload-file",
    "-X",
    "--request",
    "-H",
    "--header",
    "-A",
    "--user-agent",
    "-e",
    "--referer",
    "-u",
    "--user",
    "-K",
    "--config",
    "-m",
    "--max-time",
    "--connect-timeout",
    "-w",
    "--write-out",
    "-b",
    "--cookie",
    "-c",
    "--cookie-jar",
    "-x",
    "--proxy",
    "--retry",
    "-r",
    "--range",
    "--output-dir",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn reserved_words_are_removed_anywhere() {
        let (rest, words, weight) = reserved(&s(&[
            "-i",
            "--words",
            "page bytes",
            "decode",
            "--weight=src/,Decode",
            "src/",
        ]));
        assert_eq!(rest, s(&["-i", "decode", "src/"]));
        assert_eq!(words, s(&["page", "bytes"]));
        assert_eq!(weight, s(&["src/", "Decode"]));
    }

    #[test]
    fn commands_are_recognized_with_their_aliases() {
        assert_eq!(Tool::recognize("SLS"), Some(Tool::SelectString));
        assert_eq!(Tool::recognize("gci"), Some(Tool::GetChildItem));
        assert_eq!(Tool::recognize("rg.exe"), Some(Tool::Rg));
        assert_eq!(Tool::recognize("rm"), None);
    }

    #[test]
    fn only_tail_follow_is_refused() {
        let refused = |tool: Tool, a: &[&str]| refusal(tool, &tool.scan(&s(a))).is_some();
        assert!(refused(Tool::Tail, &["-f", "log"]));
        assert!(!refused(Tool::Tail, &["-n", "5", "log"]));
        assert!(!refused(Tool::Sed, &["-i", "s/a/b/", "f"]));
        assert!(!refused(Tool::Find, &[".", "-delete"]));
        assert!(!refused(Tool::Rg, &["--pre", "sh", "x"]));
    }

    #[test]
    fn what_is_not_a_read_goes_direct() {
        let direct = |tool: Tool, a: &[&str]| is_direct(tool, &tool.scan(&s(a)));
        assert!(direct(Tool::Find, &[".", "-name", "*.rs", "-delete"]));
        assert!(direct(Tool::Find, &[".", "-exec", "rm", "{}", ";"]));
        assert!(direct(Tool::Rg, &["--pre", "sh", "x"]));
        assert!(direct(Tool::Rg, &["--hostname-bin=sh", "x"]));
        assert!(direct(Tool::Sed, &["-i", "s/a/b/", "f"]));
        assert!(direct(Tool::Sed, &["s/a/b/w out", "f"]));
        assert!(direct(Tool::Sed, &["-n", "1e echo x", "f"]));
        // `/re/` seguido de otro comando: `e` ejecuta, `w` escribe
        assert!(direct(Tool::Sed, &["-n", "/a/e touch x/p", "f"]));
        assert!(direct(
            Tool::Sed,
            &[
                "-n",
                "1p
1e touch x",
                "f"
            ]
        ));
        // abreviaturas de GNU sed y flags que no son de lectura
        assert!(direct(Tool::Sed, &["-n", "--in-pl", "1p", "f"]));
        assert!(direct(Tool::Sed, &["-n", "-i.bak", "1p", "f"]));
        // lecturas: se rankean como siempre
        assert!(!direct(Tool::Sed, &["-n", "10,20p", "f"]));
        assert!(!direct(Tool::Sed, &["-n", "5p;9,$p", "f"]));
        assert!(!direct(Tool::Sed, &["-n", "/fn main/p", "f"]));
        assert!(!direct(Tool::Sed, &["-n", r"/a\/b/p", "f"]));
        assert!(!direct(Tool::Sed, &["-nE", "-e", "/a+/p", "-e", "3p", "f"]));
        assert!(!direct(Tool::Find, &[".", "-name", "*.rs"]));
        assert!(!direct(Tool::Rg, &["-n", "x"]));
    }
}
