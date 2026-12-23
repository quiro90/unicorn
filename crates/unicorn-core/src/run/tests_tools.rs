//! Pruebas de punta a punta de los comandos locales: la herramienta real y el respaldo dan lo
//! mismo, nada se inyecta, y la salida respeta los topes y sus dos niveles.
use std::path::{Path, PathBuf};

use super::analyze::{Intent, rank_lines};
use super::found::{Cut, Found, Hit};
use super::strikes::Status;
use super::tool::Tool;
use super::{builtin, exec, execute_in, execute_in_measured, real};
use crate::config::Run;
use crate::exclude::Exclusions;
use crate::stats::Kind;
use crate::tokens::estimate_tokens;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/basic")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("unicorn-run-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Lo que importa de un resultado, sin el orden de la herramienta.
fn normalized(found: &Found) -> Vec<String> {
    let mut v: Vec<String> = match found {
        Found::Lines(hits) => hits
            .iter()
            .map(|h| format!("{}:{}:{}", h.path, h.line, h.context))
            .collect(),
        Found::Files(files) => files
            .iter()
            .map(|f| f.trim_end_matches('/').to_owned())
            .collect(),
        Found::Counts(c) => c.iter().map(|(p, n)| format!("{p}:{n}")).collect(),
        Found::Content(c) => c.lines.clone(),
    };
    v.sort();
    v
}

#[test]
fn the_real_tool_and_the_fallback_agree_on_the_fixture() {
    let cwd = fixture();
    let limits = Run::default();
    let cases: &[(Tool, &[&str])] = &[
        (Tool::Grep, &["-rn", "-i", "opacity", "src", "lib"]),
        (Tool::Grep, &["-rn", "-w", "Layer", "src"]),
        (Tool::Grep, &["-rc", "opacity", "src"]),
        (Tool::Grep, &["-rl", "fn", "src"]),
        (Tool::Rg, &["-n", "-i", "opacity", "src", "lib"]),
        (Tool::Rg, &["-n", "-C", "1", "set_opacity", "src"]),
        (Tool::Rg, &["-c", "opacity", "src"]),
        (Tool::Rg, &["-l", "fn", "src"]),
        (Tool::Grep, &["-rn", "-C", "1", "set_opacity", "src"]),
        (Tool::Find, &["src", "lib", "-name", "*.rs"]),
        (Tool::Find, &["src", "-type", "f", "-name", "l*"]),
        (Tool::Head, &["-n", "3", "src/layer.rs"]),
        (Tool::Tail, &["-n", "2", "src/layer.rs"]),
        (Tool::Sed, &["-n", "2,4p", "src/layer.rs"]),
        (Tool::Sed, &["-n", "/opacity/p", "src/layer.rs"]),
        (Tool::Cat, &["src/config.rs"]),
    ];
    let mut compared = 0;
    for (tool, argv) in cases {
        if exec::locate(tool.name()).is_none() {
            // en CI de Linux y macOS las herramientas de siempre tienen que estar: si faltan, la
            // prueba no compara nada y un flag roto pasaría sin aviso (rg no viene de fábrica)
            let required = cfg!(unix) && std::env::var_os("CI").is_some() && *tool != Tool::Rg;
            assert!(!required, "{} no está instalado en CI", tool.name());
            eprintln!("{} no está instalado: se salta", tool.name());
            continue;
        }
        let argv = s(argv);
        let parsed = tool.scan(&argv);
        let real = real::run(
            *tool,
            &argv,
            &cwd,
            &limits,
            &Exclusions::defaults(),
            &Intent::default(),
        )
        .unwrap();
        let fallback = match tool.family() {
            super::tool::Family::Search => builtin::search(
                *tool,
                &parsed,
                &cwd,
                &limits,
                &Exclusions::defaults(),
                &Intent::default(),
            ),
            super::tool::Family::Files => {
                builtin::files(*tool, &parsed, &cwd, &limits, &Exclusions::defaults())
            }
            _ => builtin::read(*tool, &parsed, &cwd),
        }
        .unwrap();
        assert_eq!(
            normalized(&real.found),
            normalized(&fallback.found),
            "{} {argv:?}",
            tool.name()
        );
        compared += 1;
    }
    eprintln!("{compared} casos comparados contra la herramienta real");
}

#[test]
fn nothing_in_the_arguments_reaches_a_shell() {
    let dir = temp_dir("inject");
    std::fs::write(dir.join("keep.txt"), "x marks\n").unwrap();
    let attempts: &[&[&str]] = &[
        &["rg", "x; rm keep.txt", "."],
        &["grep", "-r", "$(touch pwned)", "."],
        &["grep", "-r", "x", ".", "|", "touch", "pwned"],
        &["find", ".", "-name", "*`touch pwned`*"],
        &["cat", "keep.txt; touch pwned"],
        &[
            "Select-String",
            "-Pattern",
            "x'; New-Item pwned; '",
            "-Path",
            "keep.txt",
        ],
        &["Get-Content", "keep.txt; New-Item pwned"],
    ];
    for argv in attempts {
        let _ = execute_in(&s(argv), &dir);
        assert!(dir.join("keep.txt").exists(), "{argv:?} borró un archivo");
        assert!(!dir.join("pwned").exists(), "{argv:?} creó un archivo");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_large_output_stays_within_the_budget_in_two_levels() {
    let dir = temp_dir("volume");
    for i in 0..200 {
        let body: String = (0..30)
            .map(|n| format!("fn decode_{i}_{n}(x: u32) -> u32 {{ decode(x) }}\n"))
            .collect();
        std::fs::write(dir.join(format!("f{i:03}.rs")), body).unwrap();
    }
    // sin --words: reordena y frena limpiamente en max_tokens (sin dos etapas)
    let plain = execute_in(&s(&["grep", "-rn", "decode", "."]), &dir).unwrap();
    assert!(
        estimate_tokens(&plain) <= 5000 + 80,
        "{} tokens\n{plain}",
        estimate_tokens(&plain)
    );
    assert!(!plain.starts_with("-- high relevance ("), "{plain}");
    assert!(plain.contains("more matches in"), "{plain}");

    // con --words: dos etapas acotadas al techo de seguridad max_tokens
    let out = execute_in(&s(&["rg", "-n", "decode", "--words", "decode"]), &dir).unwrap();
    assert!(
        estimate_tokens(&out) <= 5000 + 80,
        "{} tokens\n{out}",
        estimate_tokens(&out)
    );
    assert!(out.starts_with("-- high relevance ("), "{out}");
    assert!(out.contains("\n[1] "), "nivel 1 con contenido\n{out}");
    assert!(out.contains("\n-- low relevance:\n"), "etapa baja\n{out}");
    assert!(
        out.contains("more matches in"),
        "línea final con lo que quedó afuera\n{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reading_by_range_and_by_name() {
    let cwd = fixture();
    let out = execute_in(&s(&["cat", "src/layer.rs:3-4"]), &cwd).unwrap();
    assert!(
        out.contains("pub struct Layer {") && out.contains("pub name: String,"),
        "{out}"
    );
    assert!(!out.contains("opacity: f32"), "{out}");
    let out = execute_in(&s(&["cat", "src/layer.rs#set_opacity"]), &cwd).unwrap();
    assert!(
        out.contains("pub fn set_opacity") && out.contains("clamp"),
        "{out}"
    );
    assert!(!out.contains("is_visible"), "{out}");
    let out = execute_in(&s(&["sed", "-n", "3,4p", "src/layer.rs"]), &cwd).unwrap();
    assert!(
        out.contains("pub struct Layer {") && !out.contains("impl Layer"),
        "{out}"
    );
}

#[test]
fn what_is_not_a_read_runs_as_is() {
    let dir = temp_dir("direct");
    std::fs::write(
        dir.join("f.txt"),
        "alpha
beta
",
    )
    .unwrap();
    std::fs::write(dir.join("gone.tmp"), "x").unwrap();
    if exec::locate("sed").is_some() {
        // `-i.bak` con el sufijo pegado: BSD sed (macOS) exige sufijo y GNU lo acepta así
        let out = execute_in(&s(&["sed", "-i.bak", "s/alpha/omega/", "f.txt"]), &dir).unwrap();
        assert!(out.starts_with("-- sed ran as-is:"), "{out}");
        assert!(!out.contains("no results"), "{out}");
        let text = std::fs::read_to_string(dir.join("f.txt")).unwrap();
        assert!(text.starts_with("omega"), "{text}");
    }
    if exec::locate("find").is_some() {
        let out = execute_in(&s(&["find", ".", "-name", "*.tmp", "-delete"]), &dir).unwrap();
        assert!(out.starts_with("-- find ran as-is:"), "{out}");
        assert!(!dir.join("gone.tmp").exists(), "{out}");
    }
    // lo único que no se ejecuta: nunca termina
    let out = execute_in(&s(&["tail", "-f", "f.txt"]), &dir).unwrap();
    assert!(out.contains("tail -f never ends"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Carpeta con `n` archivos que solo tienen el patrón (`decode`) y uno con algo más.
fn omission_dir(name: &str, unrelated: usize, related_body: &str) -> PathBuf {
    let dir = temp_dir(name);
    std::fs::write(
        dir.join("hit.rs"),
        format!("fn decode(x: u32) -> u32 {{\n    {related_body}\n}}\n"),
    )
    .unwrap();
    for i in 0..unrelated {
        std::fs::write(
            dir.join(format!("other{i}.rs")),
            "fn decode(y: u8) -> u8 {\n    y + 1\n}\n",
        )
        .unwrap();
    }
    dir
}

#[test]
fn the_limits_keep_what_the_words_ask_for() {
    let dir = temp_dir("limits");
    for name in ["a.rs", "b.rs", "z_opacity.rs"] {
        std::fs::write(dir.join(name), "fn decode(x: u32) -> u32 {\n    x\n}\n").unwrap();
    }
    let decode = ["decode".to_owned()];
    let mut asked = Intent::new(&decode, &["opacity".to_owned()], &[]);
    // tope de líneas: se lee primero el archivo cuya ruta coincide
    let one_line = Run {
        max_lines: 1,
        ..Run::default()
    };
    let parsed = Tool::Rg.scan(&s(&["decode", "."]));
    let first = |intent: &Intent| {
        let all = Exclusions::defaults();
        let out = builtin::search(Tool::Rg, &parsed, &dir, &one_line, &all, intent).unwrap();
        assert_eq!(out.cut, Some(Cut::Lines(1)));
        normalized(&out.found).join(" ")
    };
    assert!(first(&asked).contains("z_opacity.rs"));
    // sin `--words`, el orden de siempre
    assert!(first(&Intent::default()).contains("a.rs"));

    // tope de archivos: el motor analiza el que promete, aunque sea el último de la salida
    let hits: Vec<Hit> = ["a.rs", "b.rs", "z_opacity.rs"]
        .map(|path| Hit {
            path: path.into(),
            line: 1,
            text: "fn decode(x: u32) -> u32 {".into(),
            context: false,
        })
        .into();
    asked.search.max_files = 1;
    let ranked = rank_lines(&hits, &asked, &dir);
    assert_eq!(ranked.units[0].path, "z_opacity.rs");
    assert!(ranked.units[0].body.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reading_many_files_at_once_keeps_the_order_and_the_limits() {
    let dir = temp_dir("parallel");
    let names: Vec<String> = (0..300).map(|i| format!("f{i:03}.txt")).collect();
    for (i, name) in names.iter().enumerate() {
        // los primeros pesan mucho más: terminan después que los siguientes
        let filler = "nada\n".repeat(if i % 128 < 4 { 40_000 } else { 1 });
        std::fs::write(dir.join(name), format!("{filler}decode {i}\ndecode\n")).unwrap();
    }
    let search = |args: &[&str], limits: Run| {
        let (parsed, all) = (Tool::Rg.scan(&s(args)), Exclusions::defaults());
        builtin::search(Tool::Rg, &parsed, &dir, &limits, &all, &Intent::default()).unwrap()
    };
    let paths = |found: Found| match found {
        Found::Lines(hits) => hits.into_iter().map(|h| h.path).collect::<Vec<_>>(),
        Found::Files(files) => files,
        _ => vec![],
    };
    let twice = |names: &[String]| -> Vec<String> {
        names.iter().flat_map(|n| [n.clone(), n.clone()]).collect()
    };

    let out = search(&["decode", "."], Run::default());
    assert_eq!(out.cut, None);
    assert_eq!(paths(out.found), twice(&names));
    let out = search(&["-l", "decode", "."], Run::default());
    assert_eq!(paths(out.found), names);

    // corta al terminar el archivo que llega al tope, en medio de un lote
    let max_lines = 301;
    let out = search(
        &["decode", "."],
        Run {
            max_lines,
            ..Run::default()
        },
    );
    assert_eq!(out.cut, Some(Cut::Lines(max_lines)));
    assert_eq!(paths(out.found), twice(&names[..151]));

    // sin tiempo no se lee nada y se avisa
    let timeout = std::time::Duration::ZERO;
    let out = search(
        &["decode", "."],
        Run {
            timeout,
            ..Run::default()
        },
    );
    assert_eq!(out.cut, Some(Cut::Time(timeout)));
    assert!(out.found.is_empty());
    // tampoco cuenta como una búsqueda sin resultados
    assert_eq!(super::empty_status(&out), Status::Error);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_with_no_relation_are_omitted_from_two() {
    // 3 sin relación: se omiten y se cuentan
    let dir = omission_dir("omit3", 3, "apply_opacity(x)");
    let out = execute_in(
        &s(&["grep", "-rn", "decode", ".", "--words", "opacity"]),
        &dir,
    )
    .unwrap();
    assert!(out.contains("hit.rs"), "{out}");
    assert!(!out.contains("other0.rs"), "{out}");
    assert!(
        out.contains("-- omitted 3 files with no relation to --words"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    // 1 sin relación: no se omite, va al final
    let dir = omission_dir("omit1", 1, "apply_opacity(x)");
    let out = execute_in(
        &s(&["grep", "-rn", "decode", ".", "--words", "opacity"]),
        &dir,
    )
    .unwrap();
    assert!(!out.contains("-- omitted"), "{out}");
    let (hit, other) = (out.find("hit.rs").unwrap(), out.find("other0.rs").unwrap());
    assert!(hit < other, "{out}");
    let _ = std::fs::remove_dir_all(&dir);

    // un sinónimo cuenta como relación (`delete` ↔ `remove`)
    let dir = omission_dir("omitsyn", 2, "remove_entry(x)");
    let out = execute_in(
        &s(&["grep", "-rn", "decode", ".", "--words", "delete"]),
        &dir,
    )
    .unwrap();
    assert!(out.contains("hit.rs"), "{out}");
    assert!(out.contains("-- omitted 2 files"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);

    // nada tiene relación: no se omite nada y la búsqueda es débil
    let dir = omission_dir("omitall", 3, "x * 2");
    let out = execute_in(
        &s(&["grep", "-rn", "decode", ".", "--words", "opacity"]),
        &dir,
    )
    .unwrap();
    assert!(!out.contains("-- omitted"), "{out}");
    assert!(out.contains("other0.rs") && out.contains("hit.rs"), "{out}");
    assert!(out.contains("TRY:"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `.unicorn/unicorn.toml` del proyecto de prueba.
fn project_config(dir: &Path, text: &str) {
    std::fs::create_dir_all(dir.join(".unicorn")).unwrap();
    std::fs::write(dir.join(".unicorn/unicorn.toml"), text).unwrap();
}

#[test]
fn search_preferences_come_from_the_project_config() {
    // `omit_unrelated_from = 5`: con 3 sin relación no se omite nada
    let dir = omission_dir("omit-pref", 3, "apply_opacity(x)");
    project_config(
        &dir,
        "[search]
omit_unrelated_from = 5
",
    );
    let out = execute_in(
        &s(&["grep", "-rn", "decode", ".", "--words", "opacity"]),
        &dir,
    )
    .unwrap();
    assert!(!out.contains("-- omitted"), "{out}");
    assert!(out.contains("other0.rs"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exclusions_hide_when_exploring_and_show_what_is_named() {
    // sin la palabra «exclude» en la salida: lo excluido no se menciona
    let dir = omission_dir("exclude-pref", 0, "decode(x)");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    for folder in ["dist", "docs/privado"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(dir.join(folder).join("oculto.rs"), "fn decode() {}\n").unwrap();
    }
    std::fs::write(dir.join("docs/guia.rs"), "fn decode() {}\n").unwrap();
    project_config(&dir, "[search]\nexclude = [\"dist/\", \"docs/privado/\"]\n");
    let run = |argv: &[&str], cwd: &Path| execute_in(&s(argv), cwd).unwrap();
    for argv in [
        &["grep", "-rn", "decode", "."][..],
        &["rg", "-n", "decode"][..],
        &["rg", "-c", "decode"][..],
        &["find", ".", "-name", "*.rs"][..],
    ] {
        let out = run(argv, &dir);
        assert!(!out.contains("oculto.rs"), "{argv:?}: {out}");
        assert!(out.contains("hit.rs"), "{argv:?}: {out}");
        assert!(!out.contains("exclu") && !out.contains("hidden"), "{out}");
    }
    // desde una subcarpeta el patrón sigue anclado al proyecto
    let out = run(&["rg", "-n", "decode"], &dir.join("docs"));
    assert!(
        out.contains("guia.rs") && !out.contains("oculto.rs"),
        "{out}"
    );
    // nombrado, se muestra: la carpeta, el glob, el archivo y la definición
    for argv in [
        &["rg", "-n", "decode", "dist"][..],
        &["grep", "-rn", "decode", "dist/"][..],
        &["find", "dist", "-name", "*.rs"][..],
        &["rg", "-n", "decode", "-g", "dist/**"][..],
    ] {
        let out = run(argv, &dir);
        assert!(out.contains("dist/oculto.rs"), "{argv:?}: {out}");
    }
    for target in [
        "dist/oculto.rs",
        "dist/oculto.rs#decode",
        "dist/oculto.rs:1-1",
    ] {
        assert!(run(&["cat", target], &dir).contains("fn decode() {}"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_related_annex_does_not_name_what_is_excluded() {
    let dir = temp_dir("exclude-related");
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("dist/frames.rs"),
        "pub fn decode_frame(x: u8) {}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/main.rs"),
        "fn process_frame(x: u8) {\n    decode_frame(x)\n}\n",
    )
    .unwrap();
    let argv = s(&[
        "rg",
        "-n",
        "process_frame",
        "--words",
        "process frame decode",
    ]);
    project_config(&dir, "[search]\nexclude = []\n");
    let out = execute_in(&argv, &dir).unwrap();
    assert!(out.contains("dist/frames.rs"), "{out}");
    project_config(&dir, "[search]\nexclude = [\"dist/\"]\n");
    let out = execute_in(&argv, &dir).unwrap();
    assert!(!out.contains("dist/frames.rs"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn counts_show_the_total_and_raw_output_stays() {
    let dir = omission_dir("counts", 3, "decode(decode(x))");
    let out = execute_in(&s(&["grep", "-rc", "decode", "."]), &dir).unwrap();
    // `-c` cuenta líneas: hit.rs tiene 2, cada otherN.rs 1
    assert!(out.starts_with("-- 5 matches in 4 files ("), "{out}");
    let out = execute_in(&s(&["find", ".", "-name", "*.rs"]), &dir).unwrap();
    assert!(out.starts_with("-- 4 files ("), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn measuring_counts_what_the_page_showed() {
    let cwd = fixture();
    let rank = s(&["rg", "-n", "-i", "opacity", "--words", "set layer opacity"]);
    let (out, sample) = execute_in_measured(&rank, &cwd).unwrap();
    assert_eq!(
        out,
        execute_in(&rank, &cwd).unwrap(),
        "medir no cambia la salida"
    );
    assert!(sample.files > 0, "{sample:?}");
    assert!(!sample.fingerprint.is_empty(), "{sample:?}");
    assert_eq!(sample.chars_out, out.chars().count());
    assert_eq!(sample.kind, Kind::Search);
    assert!(sample.raw_chars > 0, "{sample:?}");
    // el texto tal cual no anota archivos ni fragmentos, pero su crudo es el archivo entero
    let (_, plain) = execute_in_measured(&s(&["cat", "src/layer.rs"]), &cwd).unwrap();
    assert_eq!((plain.files, plain.parts, plain.kind), (0, 0, Kind::Read));
    let file = std::fs::read_to_string(cwd.join("src/layer.rs")).unwrap();
    assert_eq!(
        plain.raw_chars,
        file.lines().map(|l| l.chars().count() + 1).sum::<usize>()
    );
    // un error no da una salida medible: su crudo es lo entregado
    let (out, missing) = execute_in_measured(&s(&["cat", "no-such.rs"]), &cwd).unwrap();
    assert_eq!(
        (missing.kind, missing.raw_chars),
        (Kind::Other, out.chars().count())
    );
}

/// Las líneas impresas como coincidencia (`N:`) en la etapa alta.
fn high_matches(out: &str) -> usize {
    out.lines()
        .skip(1)
        .take_while(|l| !l.starts_with("--"))
        .filter(|l| {
            l.split_once(':')
                .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
        })
        .count()
}

#[test]
fn a_long_block_shows_the_line_with_the_value() {
    let dir = temp_dir("longblock");
    project_config(&dir, "[output]\nmax_tokens = 1500\n");
    let filler = format!("    // {}\n", "detail ".repeat(14));
    // bloque mayor a max_tokens (1500): fuerza la abreviación conservando la línea con el valor
    let body = format!(
        "fn configure() {{\n{}    let refresh_delay = 731;\n{}}}\n",
        filler.repeat(30),
        filler.repeat(30)
    );
    std::fs::write(dir.join("long.rs"), body).unwrap();
    let out = execute_in(&s(&["cat", "long.rs", "--words", "refresh_delay"]), &dir).unwrap();
    // el bloque no entra entero: la línea con el valor, numerada, y la firma para orientar
    assert!(out.contains("32:    let refresh_delay = 731;"), "{out}");
    assert!(out.contains("1-fn configure() {"), "{out}");
    assert!(out.contains("[1] long.rs:1-63"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_unit_too_long_even_short_shows_its_best_matches() {
    let dir = temp_dir("longunit");
    let noise = format!("// {}", "padding ".repeat(16));
    let mut body = String::from("fn decode(x: u32) -> u32 {\n");
    for n in 0..60 {
        body.push_str(&format!("    decode_step({n}); {noise}\n"));
    }
    body.push_str("    decode_opacity(x)\n}\n");
    std::fs::write(dir.join("big.rs"), body).unwrap();
    let out = execute_in(&s(&["rg", "-n", "decode", "--words", "opacity"]), &dir).unwrap();
    assert!(out.starts_with("-- high relevance ("), "{out}");
    // la mejor coincidencia aparece aunque esté al final, junto a otras que caben
    assert!(out.contains("62:    decode_opacity(x)"), "{out}");
    let shown = high_matches(&out);
    assert!(shown > 1 && shown < 62, "{shown}\n{out}");
    // la cabecera cuenta solo lo impreso; el resto sigue en la etapa baja, sin repetirse
    assert!(
        out.starts_with(&format!("-- high relevance ({shown} of 62 matches")),
        "{out}"
    );
    assert_eq!(out.matches("decode_opacity(x)").count(), 1, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn definition_dir(name: &str, definition: &str) -> PathBuf {
    let dir = temp_dir(name);
    for (file, line) in [
        ("a.rs", "fn read() { use_it(TTL_SECS); } // cache refresh"),
        ("b.rs", definition),
        ("c.rs", "fn other() { use_it(TTL_SECS); }"),
    ] {
        std::fs::write(dir.join(file), format!("{line}\n")).unwrap();
    }
    dir
}

#[test]
fn an_exact_definition_survives_the_omission() {
    let dir = definition_dir("defrescue", "const TTL_SECS: u64 = 120;");
    let rg = |argv: &[&str]| execute_in(&s(argv), &dir).unwrap();
    let out = rg(&["rg", "-n", "TTL_SECS", "--words", "cache refresh"]);
    // la definición vuelve una vez, detrás del mejor; el otro uso sigue omitido
    assert_eq!(
        out.matches("const TTL_SECS: u64 = 120;").count(),
        1,
        "{out}"
    );
    assert!(
        out.find("a.rs").unwrap() < out.find("b.rs").unwrap(),
        "{out}"
    );
    assert!(!out.contains("c.rs"), "{out}");
    assert!(out.contains("-- omitted 1 file with no relation"), "{out}");
    assert!(!out.contains("TRY:"), "{out}");
    // -i: la herramienta igualó sin mayúsculas, la definición también
    let out = rg(&["rg", "-n", "-i", "ttl_secs", "--words", "cache refresh"]);
    assert!(out.contains("const TTL_SECS: u64 = 120;"), "{out}");
    // una regex con alternativas no prueba identidad: se omite como antes
    let out = rg(&["rg", "-n", "TTL_SECS|NOPE", "--words", "cache refresh"]);
    assert!(!out.contains("b.rs"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);

    // un nombre parecido no es la definición
    let dir = definition_dir("defsimilar", "const OLD_TTL_SECS: u64 = 120;");
    let out = execute_in(
        &s(&["rg", "-n", "TTL_SECS", "--words", "cache refresh"]),
        &dir,
    )
    .unwrap();
    assert!(!out.contains("OLD_TTL_SECS"), "{out}");
    assert!(out.contains("-- omitted 2 files"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_single_pattern_follows_the_tool_case_rules() {
    let parse = |tool: Tool, argv: &[&str]| builtin::single_pattern(tool, &tool.scan(&s(argv)));
    assert_eq!(parse(Tool::Rg, &["TTL", "."]), Some(("TTL".into(), false)));
    assert_eq!(parse(Tool::Rg, &["-i", "ttl"]), Some(("ttl".into(), true)));
    assert_eq!(parse(Tool::Rg, &["-S", "ttl"]), Some(("ttl".into(), true)));
    assert_eq!(parse(Tool::Rg, &["-S", "Ttl"]), Some(("Ttl".into(), false)));
    assert_eq!(
        parse(Tool::SelectString, &["-Pattern", "ttl", "-Path", "a.rs"]),
        Some(("ttl".into(), true))
    );
    assert_eq!(
        parse(
            Tool::SelectString,
            &["-Pattern", "ttl", "-Path", "a.rs", "-CaseSensitive"]
        ),
        Some(("ttl".into(), false))
    );
    assert_eq!(parse(Tool::Rg, &["-e", "a", "-e", "b"]), None);
    assert_eq!(parse(Tool::Rg, &["-v", "a"]), None);
    assert_eq!(parse(Tool::Grep, &["-f", "pats.txt", "."]), None);
}

#[test]
fn documents_are_searched_and_read_like_text() {
    use crate::content::office::tests::{docx, para};
    let dir = temp_dir("documents");
    std::fs::write(dir.join("a.rs"), "// factura en código\n").unwrap();
    let body = [
        para("Ttulo1", "Pagos"),
        para("", "La factura vence a 30 días."),
        para("Ttulo1", "Otros"),
        para("", "Nada que ver con lo anterior."),
    ]
    .concat();
    std::fs::write(dir.join("informe.docx"), docx(&body)).unwrap();
    let limits = Run::default();
    let argv = s(&["-n", "factura", "."]);
    // la herramienta real (si está instalada) no lee el docx: el motor interno lo suma
    let found = normalized(
        &real::run(
            Tool::Rg,
            &argv,
            &dir,
            &limits,
            &Exclusions::defaults(),
            &Intent::default(),
        )
        .unwrap()
        .found,
    );
    assert_eq!(found, ["a.rs:1:false", "informe.docx:3:false"]);
    let parsed = Tool::Rg.scan(&argv);
    let fallback = builtin::search(
        Tool::Rg,
        &parsed,
        &dir,
        &limits,
        &Exclusions::defaults(),
        &Intent::default(),
    )
    .unwrap();
    assert_eq!(normalized(&fallback.found), found);

    let out = execute_in(&s(&["cat", "informe.docx"]), &dir).unwrap();
    assert!(out.contains("# Pagos"), "{out}");
    assert!(out.contains("converted from docx, 2 headings"), "{out}");
    let out = execute_in(&s(&["cat", "informe.docx:3-3"]), &dir).unwrap();
    assert!(out.contains("La factura vence"), "{out}");
    let out = execute_in(
        &s(&["cat", "informe.docx", "--words", "factura vence"]),
        &dir,
    )
    .unwrap();
    assert!(out.contains("La factura vence"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn archives_are_listed_searched_and_read_like_folders() {
    use crate::content::archive::tests::{seven_z, tar_gz};
    use crate::content::office::tests::{docx, package, para};
    let dir = temp_dir("archives");
    let manual = docx(&para("", "La factura del manual."));
    let mut zip = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(&mut zip);
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("src/a.rs", opts).unwrap();
        w.write_all(b"fn factura() {}\n").unwrap();
        w.start_file("docs/manual.docx", opts).unwrap();
        w.write_all(&manual).unwrap();
        w.start_file("viejo.zip", opts).unwrap();
        w.write_all(&package(&[("adentro.txt", "factura anidada")]))
            .unwrap();
        w.finish().unwrap();
    }
    std::fs::write(dir.join("backup.zip"), zip.into_inner()).unwrap();
    std::fs::write(
        dir.join("logs.tar.gz"),
        tar_gz(&[("app.log", "error: factura rechazada\n")]),
    )
    .unwrap();
    std::fs::write(dir.join("paquete.7z"), seven_z(&[("x.txt", "uno\ndos\n")])).unwrap();
    std::fs::write(dir.join("b.rs"), "// nada\n").unwrap();
    let before = std::fs::read_dir(&dir).unwrap().count();
    let limits = Run::default();

    // listado: la herramienta real (si está) más las entradas; el respaldo da lo mismo
    let argv = s(&["find", ".", "-name", "*.rs"]);
    let real_out = real::run(
        Tool::Find,
        &argv[1..],
        &dir,
        &limits,
        &Exclusions::defaults(),
        &Intent::default(),
    )
    .unwrap();
    let found = normalized(&real_out.found);
    assert_eq!(found, ["b.rs", "backup.zip/src/a.rs"]);
    let parsed = Tool::Find.scan(&argv[1..]);
    let fallback =
        builtin::files(Tool::Find, &parsed, &dir, &limits, &Exclusions::defaults()).unwrap();
    assert_eq!(normalized(&fallback.found), found);
    let ls = real::run(
        Tool::Ls,
        &s(&["backup.zip"]),
        &dir,
        &limits,
        &Exclusions::defaults(),
        &Intent::default(),
    )
    .unwrap();
    assert_eq!(
        normalized(&ls.found),
        ["backup.zip/docs", "backup.zip/src", "backup.zip/viejo.zip"]
    );

    // búsqueda: entradas de texto, documentos adentro y tar.gz; el zip anidado no se abre
    let argv = s(&["-n", "factura", "."]);
    let found = normalized(
        &real::run(
            Tool::Rg,
            &argv,
            &dir,
            &limits,
            &Exclusions::defaults(),
            &Intent::default(),
        )
        .unwrap()
        .found,
    );
    assert_eq!(
        found,
        [
            "backup.zip/docs/manual.docx:1:false",
            "backup.zip/src/a.rs:1:false",
            "logs.tar.gz/app.log:1:false"
        ]
    );
    let out = execute_in(&s(&["rg", "-n", "rechazada", "logs.tar.gz"]), &dir).unwrap();
    assert!(out.contains("logs.tar.gz/app.log:1"), "{out}");

    // lectura de una entrada, con rango y en un 7z
    let out = execute_in(&s(&["cat", "backup.zip/src/a.rs:1-1"]), &dir).unwrap();
    assert!(out.contains("fn factura"), "{out}");
    let out = execute_in(&s(&["cat", "paquete.7z/x.txt"]), &dir).unwrap();
    assert!(out.contains("dos"), "{out}");
    let out = execute_in(
        &s(&["head", "-n", "1", "backup.zip/docs/manual.docx"]),
        &dir,
    )
    .unwrap();
    assert!(out.contains("La factura del manual"), "{out}");
    // el ranking (`--words`) y la definición (`#nombre`) recorren la ruta virtual
    let out = execute_in(
        &s(&["cat", "backup.zip/src/a.rs", "--words", "factura"]),
        &dir,
    )
    .unwrap();
    assert!(out.contains("fn factura() {}"), "{out}");
    let out = execute_in(&s(&["cat", "backup.zip/src/a.rs#factura"]), &dir).unwrap();
    assert!(out.contains("fn factura() {}"), "{out}");

    // las formas de mirar de unzip y tar responden igual, sin extraer
    let out = execute_in(&s(&["unzip", "-l", "backup.zip"]), &dir).unwrap();
    assert!(out.contains("backup.zip/src/a.rs"), "{out}");
    let out = execute_in(&s(&["tar", "-xzOf", "logs.tar.gz", "app.log"]), &dir).unwrap();
    assert!(out.contains("factura rechazada"), "{out}");

    // nada se extrajo a disco
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), before);
    let _ = std::fs::remove_dir_all(&dir);
}
