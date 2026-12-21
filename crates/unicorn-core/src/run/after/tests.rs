use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::shape::parse_hit;
use super::*;

/// Un proyecto temporal con los archivos dados y la carpeta de salidas completas.
struct Project {
    dir: PathBuf,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn temp_dir() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("unicorn-after-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl Project {
    fn new(files: &[String]) -> Self {
        let dir = temp_dir();
        for f in files {
            let path = dir.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "fn main() {}\n").unwrap();
        }
        Project { dir }
    }

    fn cwd(&self) -> &Path {
        &self.dir
    }

    fn store(&self) -> PathBuf {
        self.dir.join("_after")
    }

    /// La memoria corta de un agente fijo, a `secs` segundos del comienzo.
    fn recent(&self, agent: &str, secs: u64) -> Recent {
        let file = self.dir.join("_recent.json");
        Recent::load_in(&file, self.cwd(), agent, 120, 1_000 + secs)
    }

    fn reduce(&self, command: &str, stdout: &str, topic: &[&str]) -> Option<Reduced> {
        let ran = Ran {
            command,
            cwd: self.cwd(),
            stdout,
            full: None,
            transcript: None,
        };
        let topic: Vec<String> = topic.iter().map(|s| s.to_string()).collect();
        reduce_with(
            &ran,
            &Config::default(),
            &self.store(),
            &topic,
            self.recent("other", 0),
        )
    }
}

fn many(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}/file_{i:04}.rs")).collect()
}

#[test]
fn an_unchanged_order_and_unicorn_commands_are_left_alone() {
    let files = many("src", 20);
    let p = Project::new(&files);
    assert!(
        p.reduce("Get-ChildItem -Recurse -Name", &files.join("\n"), &[])
            .is_none()
    );
    let big = many("src", 3000).join("\n");
    assert!(p.reduce("unicorn find src", &big, &[]).is_none());
    assert!(p.reduce("C:/Users/x/unicorn.exe rg a", &big, &[]).is_none());
}

#[test]
fn a_small_output_is_only_reordered() {
    let mut files = vec!["web/node_modules/pkg/a.js".to_owned()];
    files.extend(many("src", 20));
    files.push("src/opencode/config.rs".into());
    let p = Project::new(&files);
    let out = p
        .reduce(
            "Get-ChildItem -Recurse -Name",
            &files.join("\n"),
            &["opencode"],
        )
        .unwrap();
    assert_eq!(out.level, Level::Reordered);
    let lines: Vec<&str> = out.text.lines().collect();
    assert_eq!(
        lines[0],
        "-- 22 paths reordered by unicorn: most related first, nothing omitted"
    );
    // lo relacionado primero, las dependencias al final, nada afuera ni guardado aparte
    assert_eq!(lines[1], "src/opencode/config.rs");
    assert_eq!(lines[22], "web/node_modules/pkg/a.js");
    assert_eq!(lines.len(), 23);
    assert!(!p.store().exists());
}

#[test]
fn reordering_keeps_each_file_together_and_moves_what_was_seen_last() {
    let files = many("src", 6);
    let p = Project::new(&files);
    let stdout: String = (1..=2)
        .flat_map(|n| {
            files
                .iter()
                .map(move |f| format!("{f}:{n}:let a = decode({n});\n"))
        })
        .collect();
    let mut recent = p.recent("a", 0);
    recent.remember(Kind::Shown, &[files[0].clone()]);
    recent.save();
    let ran = Ran {
        command: "grep -rn decode .",
        cwd: p.cwd(),
        stdout: &stdout,
        full: None,
        transcript: None,
    };
    let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 5)).unwrap();
    assert_eq!(out.level, Level::Reordered);
    let rows: Vec<&str> = out.text.lines().skip(1).collect();
    assert_eq!(rows.len(), 12);
    let order: Vec<&str> = rows.iter().map(|r| r.split(':').next().unwrap()).collect();
    for pair in order.chunks(2) {
        assert_eq!(pair[0], pair[1], "{}", out.text);
    }
    assert_eq!(order[11], files[0], "{}", out.text);
    assert!(rows[10].ends_with("decode(1);") && rows[11].ends_with("decode(2);"));
}

#[test]
fn a_mixed_output_keeps_its_other_lines_on_top() {
    let files = many("src", 300);
    let p = Project::new(&files);
    let mut stdout = String::from("== searching decode\nfound in:\n");
    for f in &files {
        for n in 1..=4 {
            stdout.push_str(&format!("{f}:{n}:    let value = decode(input, {n});\n"));
        }
    }
    let out = p.reduce("python scan.py decode", &stdout, &[]).unwrap();
    assert_eq!(out.level, Level::Ranked);
    // la cabecera cuenta las coincidencias, no las otras líneas
    assert!(
        out.text.starts_with("-- 1200 lines reduced by unicorn"),
        "{}",
        out.text
    );
    assert!(
        out.text
            .contains("-- 2 lines of other output, as is:\n== searching decode\nfound in:\n"),
        "{}",
        out.text
    );
    assert!(out.text.contains("-- high relevance"), "{}", out.text);
    // pequeña: las otras líneas arriba y el resto, reordenado
    let small: String = stdout.lines().take(12).map(|l| format!("{l}\n")).collect();
    let mut recent = p.recent("b", 0);
    recent.remember(Kind::Shown, &[files[0].clone()]);
    recent.save();
    let ran = Ran {
        command: "python scan.py decode",
        cwd: p.cwd(),
        stdout: &small,
        full: None,
        transcript: None,
    };
    let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("b", 5)).unwrap();
    assert_eq!(out.level, Level::Reordered);
    assert!(
        out.text
            .contains("== searching decode\nfound in:\n-- the rest")
    );
}

#[test]
fn mostly_text_is_left_alone_and_a_medium_output_is_reduced() {
    let files = many("src", 400);
    let p = Project::new(&files);
    let mut mostly_text = String::new();
    for (i, f) in files.iter().take(10).enumerate() {
        mostly_text.push_str(&format!("{f}:1:decode\nstep {i} done\nstep {i} checked\n"));
    }
    assert!(p.reduce("python scan.py", &mostly_text, &[]).is_none());
    // ~1700 tokens: pasa de 1,2 × el tope y se achica con los topes de siempre
    let out = p
        .reduce("Get-ChildItem -Recurse -Name", &files.join("\n"), &[])
        .unwrap();
    assert_eq!(out.level, Level::Grouped);
    assert!(out.tokens_after < out.tokens_before);
}

#[test]
fn text_without_structure_or_missing_paths_is_left_alone() {
    let p = Project::new(&many("src", 5));
    let text: String = (0..3000)
        .map(|i| format!("log line {i}: something happened\n"))
        .collect();
    assert!(p.reduce("cargo build", &text, &[]).is_none());
    // rutas de otra carpeta: no se pueden verificar
    let elsewhere = many("other", 3000).join("\n");
    assert!(p.reduce("find ../x", &elsewhere, &[]).is_none());
    // el script del explore: encabezados propios y tablas
    let mut table = String::new();
    for i in 0..800 {
        table.push_str(&format!("== C:\\Users\\x\\.config\\app{i}\nMode  Name   Length\n----  ----   ------\n-a--- a.json 120\n"));
    }
    assert!(
        p.reduce("foreach($p in $c){ Get-ChildItem $p }", &table, &[])
            .is_none()
    );
}

#[test]
fn noise_folders_are_counted_and_the_rest_listed() {
    let mut files = many("src", 40);
    files.extend(many("web/node_modules/pkg", 3000));
    let p = Project::new(&files);
    let out = p.reduce("find . -type f", &files.join("\n"), &[]).unwrap();
    assert_eq!(out.level, Level::Noise);
    assert!(out.text.contains("src/file_0000.rs"), "{}", out.text);
    assert!(
        out.text
            .contains("-- omitted 3000 lines under web/node_modules/")
    );
    assert!(!out.text.contains("pkg/file_0001.rs"));
    assert!(out.tokens_after * 3 < out.tokens_before);
}

#[test]
fn many_paths_without_topic_are_grouped_by_folder() {
    let mut files = many("src/a", 1000);
    files.extend(many("src/b", 1000));
    files.extend(many("docs", 500));
    let p = Project::new(&files);
    let out = p
        .reduce("Get-ChildItem -Recurse -Name", &files.join("\n"), &[])
        .unwrap();
    assert_eq!(out.level, Level::Grouped);
    assert!(
        out.text
            .contains("-- 2500 paths in 3 folders (grouped by folder):"),
        "{}",
        out.text
    );
    assert!(out.text.contains(
        "src/a/ (1000): file_0000.rs, file_0001.rs, file_0002.rs, file_0003.rs, file_0004.rs, "
    ));
    assert!(out.text.contains("docs/ (500)"));
}

#[test]
fn paths_relative_to_a_folder_named_in_the_command_are_rebased() {
    let files = many("crates/core", 2500);
    let p = Project::new(&files);
    let relative: Vec<String> = files
        .iter()
        .map(|f| f.trim_start_matches("crates/").to_owned())
        .collect();
    let out = p
        .reduce(
            "Get-ChildItem crates -Recurse -Name",
            &relative.join("\n"),
            &[],
        )
        .unwrap();
    assert!(out.text.contains("crates/core/ (2500)"), "{}", out.text);
    // sin la carpeta en el comando no se puede verificar: queda igual
    assert!(
        p.reduce("Get-ChildItem -Recurse -Name", &relative.join("\n"), &[])
            .is_none()
    );
}

#[test]
fn a_separating_topic_puts_related_paths_first() {
    let mut files = many("src", 2000);
    files.push("src/opencode/config.rs".into());
    files.push("docs/opencode.md".into());
    let p = Project::new(&files);
    let out = p
        .reduce("ls -R", &files.join("\n"), &["opencode", "carpetas"])
        .unwrap();
    assert_eq!(out.level, Level::Ranked);
    let body: Vec<&str> = out.text.lines().collect();
    assert!(body[2].contains("opencode"), "{}", out.text);
    assert!(body[3].contains("opencode"), "{}", out.text);
    // un tema que coincide con casi todo no separa: se agrupa
    let out = p.reduce("ls -R", &files.join("\n"), &["file"]).unwrap();
    assert_eq!(out.level, Level::Grouped);
}

#[test]
fn hits_are_ranked_like_unicorn_rg_and_the_full_output_is_kept() {
    let files = many("src", 300);
    let p = Project::new(&files);
    let stdout: String = files
        .iter()
        .flat_map(|f| {
            (1..=4).map(move |n| format!("{f}:{n}:    let value = decode(input, {n});\n"))
        })
        .collect();
    let out = p
        .reduce(
            "Get-ChildItem -Recurse | Select-String -Pattern decode",
            &stdout,
            &[],
        )
        .unwrap();
    assert_eq!(out.level, Level::Ranked);
    assert!(out.text.contains("-- high relevance"), "{}", out.text);
    let first = out.text.lines().next().unwrap();
    assert!(
        first.starts_with("-- 1200 lines reduced by unicorn"),
        "{first}"
    );
    let stored: Vec<_> = std::fs::read_dir(p.store())
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .collect();
    assert_eq!(stored.len(), 1);
    assert_eq!(std::fs::read_to_string(stored[0].path()).unwrap(), stdout);
    assert!(first.contains(":1-200"), "{first}");
}

#[test]
fn a_massive_output_gets_more_room_and_a_medium_one_the_usual() {
    // ~3k tokens: el tope normal
    let files = many("src", 500);
    let p = Project::new(&files);
    let medium = p
        .reduce("ls -R", &files.join("\n"), &["file_0007"])
        .unwrap();
    // la lista lleva su propio conteo de tokens: queda cerca del tope, no exacta
    // ~25k tokens: hasta 2,5 × el tope
    let files = many("src/deep/folder", 4000);
    let p = Project::new(&files);
    let massive = p
        .reduce("ls -R", &files.join("\n"), &["file_0007"])
        .unwrap();
    assert!(
        medium.tokens_after < 1400 && massive.tokens_after >= medium.tokens_after * 3 / 2,
        "{} {}",
        medium.tokens_after,
        massive.tokens_after
    );
    assert!(massive.tokens_after <= 5200, "{}", massive.tokens_after);
}

#[test]
fn the_agents_own_full_output_file_is_the_marker() {
    let files = many("src", 3000);
    let p = Project::new(&files);
    let agent_file = p.cwd().join("tool-results").join("abc.txt");
    let stdout = files.join("\n");
    let ran = Ran {
        command: "ls -R",
        cwd: p.cwd(),
        stdout: &stdout,
        full: Some(&agent_file),
        transcript: None,
    };
    let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 0)).unwrap();
    let first = out.text.lines().next().unwrap();
    assert!(first.contains("tool-results/abc.txt:1-200"), "{first}");
    // la carpeta de salidas completas ni se crea
    let copies = std::fs::read_dir(p.store())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .count();
    assert_eq!(copies, 0);
}

#[test]
fn what_the_agent_already_saw_leaves_the_next_output() {
    let mut files = many("src/a", 1500);
    files.extend(many("src/b", 1500));
    let p = Project::new(&files);
    let stdout = files.join("\n");
    let run = |agent: &str, secs: u64, stdout: &str| {
        let ran = Ran {
            command: "Get-ChildItem -Recurse -Name",
            cwd: p.cwd(),
            stdout,
            full: None,
            transcript: None,
        };
        reduce_with(
            &ran,
            &Config::default(),
            &p.store(),
            &[],
            p.recent(agent, secs),
        )
        .unwrap()
    };
    let first = run("a", 0, &stdout);
    assert!(first.text.contains("file_0000.rs"), "{}", first.text);
    // otro comando del mismo agente dentro de la ventana: lo no visto
    let only_a: String = many("src/a", 1500).join("\n");
    let seen = first
        .text
        .lines()
        .find(|line| line.starts_with("src/a/ "))
        .map_or(0, |line| line.matches("file_").count());
    assert!(seen > 0, "{}", first.text);
    let second = run("a", 40, &only_a);
    assert!(
        second.text.contains(&format!(
            "-- already shown 40 s ago; showing the {} paths not shown then",
            1500 - seen
        )),
        "{}",
        second.text
    );
    assert!(!second.text.contains("file_0000.rs"), "{}", second.text);
    // otro agente: la página de siempre
    let other = run("b", 41, &stdout);
    assert!(!other.text.contains("already shown"), "{}", other.text);
    assert!(other.text.contains("file_0000.rs"), "{}", other.text);
    // pasada la ventana, es un pedido nuevo
    let later = run("a", 40 + 121, &stdout);
    assert!(!later.text.contains("already shown"), "{}", later.text);
}

#[test]
fn when_the_agent_saw_everything_the_output_goes_as_is() {
    let files = many("src", 1500);
    let p = Project::new(&files);
    let stdout = files.join("\n");
    let ran = Ran {
        command: "ls -R",
        cwd: p.cwd(),
        stdout: &stdout,
        full: None,
        transcript: None,
    };
    let mut recent = p.recent("a", 0);
    recent.remember(Kind::Shown, &files);
    recent.save();
    let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 5)).unwrap();
    assert!(
        out.text
            .contains("-- all already shown 5 s ago: the output as is, up to the limit"),
        "{}",
        out.text
    );
    assert!(out.text.contains("src/file_0000.rs\n"), "{}", out.text);
}

#[test]
fn patterns_come_from_the_command() {
    assert_eq!(
        command_patterns(
            "Get-ChildItem -Recurse -Filter '*config*' | Select-String -Pattern \"api key\""
        ),
        ["*config*", "api key"]
    );
    assert_eq!(
        command_patterns("cd src && grep -rn decode . | sort"),
        ["decode"]
    );
    assert_eq!(
        command_patterns("foreach ($f in $x) { rg -i 'fn main' $f }"),
        ["fn main"]
    );
    assert!(command_patterns("cargo test").is_empty());
}

#[test]
fn topic_words_skip_stopwords_and_short_words() {
    let words = topic_words("dime dónde está la configuración de opencode en windows");
    assert!(words.contains(&"opencode".to_owned()), "{words:?}");
    assert!(words.contains(&"windows".to_owned()), "{words:?}");
    assert!(!words.iter().any(|w| w == "de" || w == "la"), "{words:?}");
}

#[test]
fn hits_parse_windows_and_context_lines() {
    let cwd = Path::new("C:/repo");
    let hit = parse_hit("C:\\repo\\src\\a.rs:12:fn x() {", cwd).unwrap();
    assert_eq!(
        (hit.line, hit.text.as_str(), hit.context),
        (12, "fn x() {", false)
    );
    assert!(parse_hit("src/a.rs:13-  y", cwd).unwrap().context);
    assert!(parse_hit("error: 12: bad", cwd).is_none());
}

#[test]
fn old_full_outputs_are_removed() {
    let p = Project::new(&[]);
    let dir = p.store();
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("1.txt");
    std::fs::write(&old, "x").unwrap();
    let past = SystemTime::now() - KEEP_FULL - Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(past)
        .unwrap();
    let kept = store_full(&dir, "new").unwrap();
    assert!(!old.exists() && kept.exists());
}

#[test]
fn fewer_than_five_rows_are_left_alone() {
    let mut files = many("src", 4);
    files.push("src/opencode/config.rs".into());
    let p = Project::new(&files);
    let five = p.reduce(
        "Get-ChildItem -Recurse -Name",
        &files.join(
            "
",
        ),
        &["opencode"],
    );
    assert_eq!(five.unwrap().level, Level::Reordered);
    let four = files[1..].join(
        "
",
    );
    assert!(
        p.reduce("Get-ChildItem -Recurse -Name", &four, &["opencode"])
            .is_none()
    );
}

#[test]
fn other_lines_over_half_the_limit_leave_the_output_alone() {
    let files = many("src", 450);
    let p = Project::new(&files);
    let with_rest = |rest: usize| {
        let mut stdout: String = (0..rest)
            .map(|i| {
                format!(
                    "log: step {i:04} finished without problems
"
                )
            })
            .collect();
        for f in &files {
            stdout.push_str(&format!(
                "{f}:1:    let value = decode(input);
"
            ));
        }
        p.reduce("python scan.py decode", &stdout, &[])
    };
    assert!(with_rest(20).is_some());
    assert!(with_rest(290).is_none());
}

#[test]
fn a_reduction_heavier_than_the_original_is_dropped_with_its_copy() {
    let files = many("src", 8);
    let p = Project::new(&files);
    let stdout: String = files
        .iter()
        .map(|f| {
            format!(
                "{f}:1:let x = decode();
"
            )
        })
        .collect();
    // la cabecera lleva la ruta de la copia: con la carpeta a un largo fijo pesa igual en todos
    // los sistemas (la temporal es corta en Linux, larga en Windows y macOS)
    let used = p.cwd().to_string_lossy().chars().count() + 1;
    let store = p.cwd().join("_".repeat(150 - used));
    let mut config = Config::default();
    // el techo es el tamaño original y la cabecera se lleva casi todo: la página mínima ya no
    // entra, la salida pesa más que la original y se descarta junto con la copia
    config.output.min_tokens = 10;
    config.output.max_tokens = 500;
    config.output.search_high_percent = 80;
    config.output.search_rest_percent = 20;
    let ran = Ran {
        command: "grep -rn decode .",
        cwd: p.cwd(),
        stdout: &stdout,
        full: None,
        transcript: None,
    };
    assert!(reduce_with(&ran, &config, &store, &[], p.recent("a", 0)).is_none());
    // la copia se llegó a guardar y se borró
    assert!(store.is_dir());
    assert_eq!(std::fs::read_dir(&store).unwrap().count(), 0);
}

#[test]
fn excluded_paths_leave_small_and_large_outputs_unless_named() {
    let mut files = many("src", 20);
    files.extend(many(".git/hooks", 6));
    let p = Project::new(&files);
    let stdout = files.join("\n");
    let small = p.reduce("python list.py", &stdout, &[]).unwrap();
    assert!(!small.text.contains(".git/"), "{}", small.text);
    assert!(
        small
            .text
            .starts_with("-- 20 paths reordered by unicorn: most related first\n"),
        "{}",
        small.text
    );
    // el comando la nombra: no falta ninguna
    if let Some(named) = p.reduce("python list.py .git", &stdout, &[]) {
        assert_eq!(
            named.text.matches(".git/hooks").count(),
            6,
            "{}",
            named.text
        );
        assert!(named.text.contains("nothing omitted"), "{}", named.text);
    }
    files.extend(many("src/b", 2000));
    let p = Project::new(&files);
    let large = p.reduce("python list.py", &files.join("\n"), &[]).unwrap();
    assert!(!large.text.contains(".git"), "{}", large.text);
}

#[test]
fn only_the_shown_paths_are_remembered() {
    // `b.rs` aparece dentro de `lib.rs`: no por eso se vio
    let mut files = vec!["src/b.rs".to_owned(), "src/lib.rs".to_owned()];
    files.extend(many("src", 1500));
    let p = Project::new(&files);
    let stdout: String = files
        .iter()
        .flat_map(|f| (1..=3).map(move |n| format!("{f}:{n}:    let value = decode({n});\n")))
        .collect();
    let ran = Ran {
        command: "grep -rn decode .",
        cwd: p.cwd(),
        stdout: &stdout,
        full: None,
        transcript: None,
    };
    let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 0)).unwrap();
    let recent = p.recent("a", 1);
    for f in &files {
        let shown = out
            .text
            .lines()
            .any(|l| l.starts_with(&format!("{f}:")) || l.contains(&format!("] {f}:")));
        assert_eq!(
            recent.age(Kind::Shown, f).is_some(),
            shown,
            "{f}\n{}",
            out.text
        );
    }
}
