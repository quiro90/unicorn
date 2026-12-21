use super::layer::nearest_project_file;
use super::*;
use crate::index::DIR_NAME;

#[test]
fn defaults_without_files() {
    let cfg = Config::parse(None, None, Some("es-AR".into())).unwrap();
    assert_eq!(cfg.output.min_tokens, 600);
    assert_eq!(cfg.output.max_tokens, 5000);
    assert_eq!(cfg.output.search_high_percent, 40);
    assert_eq!(cfg.output.search_rest_percent, 20);
    assert_eq!(cfg.output.list_percent, 40);
    assert_eq!(cfg.output.max_candidates, 10);
    assert_eq!(cfg.run.max_lines, 15_000);
    assert_eq!(cfg.memory.recent_secs, 120);
    let short = Config::parse(
        Some(
            "[memory]
recent_secs = 60",
        ),
        None,
        None,
    )
    .unwrap();
    assert_eq!(short.memory.recent_secs, 60);
    assert_eq!(cfg.run.timeout, Duration::from_secs(20));
    assert_eq!(cfg.strikes, Strikes { empty: 2, weak: 3 });
}

#[test]
fn ui_language_is_es_or_en_and_follows_the_system_without_the_key() {
    let parse = |user: &str| Config::parse(Some(user), None, Some("es-AR".into()));
    assert_eq!(parse("[ui]\nlanguage = \"es\"").unwrap().ui.language, "es");
    assert_eq!(parse("[ui]\nlanguage = \"en\"").unwrap().ui.language, "en");
    assert!(parse("[ui]\nlanguage = \"es-AR\"").is_err());
    // sin la clave, el idioma del sistema; la clave gana sobre él
    let ui = |locale: Option<&str>| {
        Config::parse(None, None, locale.map(str::to_owned))
            .unwrap()
            .ui
            .language
    };
    assert_eq!(ui(Some("es-AR")), "es");
    assert_eq!(ui(Some("es_ES.UTF-8")), "es");
    assert_eq!(ui(Some("ES")), "es");
    assert_eq!(ui(Some("en-US")), "en");
    assert_eq!(ui(Some("pt-BR")), "en");
    assert_eq!(ui(Some("e")), "en");
    assert_eq!(ui(None), "en");
    let en = Config::parse(Some("[ui]\nlanguage = \"en\""), None, Some("es-AR".into()));
    assert_eq!(en.unwrap().ui.language, "en");
}

#[test]
fn project_wins_field_by_field() {
    let user = "[output]\nmin_tokens = 500\nmax_tokens = 4000\n[run]\ntimeout_secs = 10";
    let project = "[output]\nmax_tokens = 6000\n[strikes]\nweak = 4\n[run]\nmax_lines = 700";
    let cfg = Config::parse(Some(user), Some(project), Some("en".into())).unwrap();
    assert_eq!(cfg.output.min_tokens, 500);
    assert_eq!(cfg.output.max_tokens, 6000);
    assert_eq!(cfg.strikes.weak, 4);
    assert_eq!(cfg.strikes.empty, 2);
    assert_eq!(cfg.run.timeout, Duration::from_secs(10));
    assert_eq!(cfg.run.max_lines, 700);
}

#[test]
fn a_project_list_replaces_the_user_one_and_errors_name_their_file() {
    let user = "[search]\nexclude = [\"a/\", \"b/\"]\nmax_files = 200";
    let cfg = Config::parse(Some(user), Some("[search]\nexclude = [\"c/\"]"), None).unwrap();
    assert_eq!(cfg.search.exclude, ["c/"]);
    assert_eq!(cfg.search.max_files, 200);
    let err = Config::parse(Some(user), Some("[search]\ntypo = 1"), None).unwrap_err();
    assert!(
        format!("{err:#}").starts_with("invalid project unicorn.toml"),
        "{err:#}"
    );
    let err = Config::parse(Some("[strikes]\nweak = \"x\""), None, None).unwrap_err();
    assert!(
        format!("{err:#}").starts_with("invalid user unicorn.toml"),
        "{err:#}"
    );
}

#[test]
fn rejects_unknown_fields_and_bad_values() {
    for bad in [
        "typo = 1",
        "[output]\nmax_candidates = 0",
        // claves del formato anterior: sin retrocompatibilidad
        "[output]\ncontent_tokens = 700",
        "[output]\ntotal_tokens = 1000",
        "[output]\nmassive_trigger = 9",
        "[output]\nmassive_factor = 2.5",
        "[output]\nafter_trigger = 1.2",
        // reglas cruzadas del nuevo formato
        "[output]\nmin_tokens = 2000\nmax_tokens = 1500",
        "[output]\nsearch_high_percent = 60\nsearch_rest_percent = 50",
        "[run]\ntimeout_secs = 0",
        "[run]\nmax_lines = 0",
        "[strikes]\nempty = 0",
        // secciones de funciones que Unicorn ya no tiene
        "[web]\ncandidates = 10",
        "[recall]\npoints = 16",
        "[sessions]\nenabled = false",
        "[sessions_cloud]\nenabled = false",
        "[memory]\nrelations_mb = 299",
        "[memory]\nrelations_mb = 1025",
    ] {
        assert!(Config::parse(None, Some(bad), None).is_err(), "{bad}");
    }
}

#[test]
fn every_number_has_a_bound_and_the_defaults_fit() {
    let numbers = Config::default().numbers();
    let keys: Vec<&str> = numbers.iter().map(|(k, _)| *k).collect();
    let bounds: Vec<&str> = BOUNDS.iter().map(|b| b.key).collect();
    assert_eq!(keys, bounds);
    for (key, value) in &numbers {
        let b = bound(key).unwrap();
        assert!((b.min..=b.max).contains(value), "{key} = {value}");
        assert!(b.fits_step(*value), "{key} = {value}");
    }
    // un peso `f32` sale como se escribió
    assert!(numbers.contains(&("search.test_weight", 0.6)));
}

#[test]
fn every_bound_accepts_its_edges_and_rejects_outside() {
    // min_tokens <= max_tokens y search_high_percent + search_rest_percent <= 100
    let pair = |key: &str| match key {
        "output.min_tokens" => "\nmax_tokens = 16000",
        "output.max_tokens" => "\nmin_tokens = 200",
        "output.search_high_percent" => "\nsearch_rest_percent = 0",
        "output.search_rest_percent" => "\nsearch_high_percent = 10",
        _ => "",
    };
    let parse = |key: &str, value: f64, float: bool| {
        let (section, name) = key.split_once('.').unwrap();
        let value = if float {
            format!("{value:?}")
        } else {
            format!("{value:.0}")
        };
        let text = format!("[{section}]\n{name} = {value}{}", pair(key));
        Config::parse(Some(&text), None, None)
    };
    for b in BOUNDS {
        let step = if b.float { 0.05 } else { 1.0 };
        assert!(
            parse(b.key, b.min, b.float).is_ok(),
            "{} = {}",
            b.key,
            b.min
        );
        assert!(
            parse(b.key, b.max, b.float).is_ok(),
            "{} = {}",
            b.key,
            b.max
        );
        assert!(
            parse(b.key, b.max + step, b.float).is_err(),
            "{} > max",
            b.key
        );
        if b.min > 0.0 {
            assert!(
                parse(b.key, b.min - step, b.float).is_err(),
                "{} < min",
                b.key
            );
        }
    }
}

#[test]
fn search_and_semantic_reach_the_config() {
    let user = "[output]\nrelated_max = 0\noften_used_max = 5\n\
                    [search]\ntest_weight = 1\nexclude = [\"dist/\", \"*.min.js\"]\n\
                    [semantic]\nidle_minutes = 0\ntimeout_secs = 4";
    let cfg = Config::parse(Some(user), None, None).unwrap();
    assert_eq!((cfg.output.related_max, cfg.output.often_used_max), (0, 5));
    assert_eq!(cfg.search.test_weight, 1.0);
    assert_eq!(cfg.search.noise_weight, 0.5);
    assert_eq!(cfg.search.exclude, ["dist/", "*.min.js"]);
    assert_eq!(cfg.semantic.engine_idle(), None);
    assert_eq!(cfg.semantic.timeout, Duration::from_secs(4));
    // el proyecto puede ajustar la búsqueda, no el daemon
    let project = Config::parse(Some(user), Some("[search]\nomit_unrelated_from = 5"), None);
    assert_eq!(project.unwrap().search.omit_unrelated_from, 5);
    assert!(Config::parse(None, Some("[semantic]\ncandidates = 20"), None).is_err());
}

#[test]
fn the_catalog_lists_every_setting_with_default_and_value() {
    let cfg = Config::parse(
        Some("[output]\nmax_candidates = 5\n[search]\ndocs_weight = 0.4\nexclude = [\"dist/\"]"),
        None,
        None,
    )
    .unwrap();
    let items = catalog(&cfg);
    assert_eq!(items.len(), BOUNDS.len() + 1);
    let get = |key: &str| items.iter().find(|s| s.key == key).unwrap();
    let top = get("output.max_candidates");
    assert_eq!((top.kind, top.min, top.max), ("int", 1.0, 30.0));
    assert_eq!(
        (top.default.clone(), top.value.clone()),
        (serde_json::json!(10), serde_json::json!(5))
    );
    assert_eq!(get("search.docs_weight").value, serde_json::json!(0.4));
    assert_eq!(get("search.docs_weight").default, serde_json::json!(0.75));
    let exclude = get("search.exclude");
    assert_eq!(exclude.value, serde_json::json!(["dist/"]));
    assert_eq!(
        exclude.default,
        serde_json::json!(["*.min.js", ".git/", ".unicorn/"])
    );
    assert!(items.iter().all(|s| matches!(s.tab, "output" | "files")));
    let relations = get("memory.relations_mb");
    assert_eq!((relations.min, relations.max), (300.0, 1024.0));
    // cada clave dice su paso: el Manager no lo adivina
    let steps = |key: &str| get(key).step;
    assert_eq!(
        (
            steps("output.max_candidates"),
            steps("output.min_tokens"),
            steps("output.max_tokens"),
            steps("output.search_high_percent"),
            steps("search.docs_weight"),
        ),
        (1.0, 100.0, 500.0, 5.0, 0.05)
    );
}

#[test]
fn every_value_goes_in_its_step() {
    for b in BOUNDS {
        assert!(b.fits_step(b.min) && b.fits_step(b.max), "{}", b.key);
    }
    let parse = |text: &str| Config::parse(Some(text), None, None);
    assert!(parse("[output]\nsearch_high_percent = 45").is_ok());
    let err = parse("[output]\nsearch_high_percent = 42").unwrap_err();
    assert!(err.to_string().contains("steps of 5"), "{err}");
    assert!(parse("[search]\ntest_weight = 0.33").is_err());
    assert!(parse("[output]\nmin_tokens = 650").is_err());
}

#[test]
fn each_group_of_the_catalog_is_one_block() {
    // el Manager junta solo las claves seguidas: un grupo partido se vería dos veces
    let items = catalog(&Config::default());
    let mut seen: Vec<(&str, &str)> = vec![];
    for s in &items {
        let group = (s.tab, s.group);
        if seen.last() != Some(&group) {
            assert!(
                !seen.contains(&group),
                "{}/{} aparece partido",
                s.tab,
                s.group
            );
            seen.push(group);
        }
    }
    let index = |key: &str| items.iter().position(|s| s.key == key).unwrap();
    assert_eq!(
        index("search.exclude"),
        index("search.omit_unrelated_from") + 1
    );
}

#[test]
fn exclusions_must_be_valid_and_few() {
    let parse =
        |globs: &str| Config::parse(Some(&format!("[search]\nexclude = {globs}")), None, None);
    assert!(parse("[\"target/\", \"**/*.snap\"]").is_ok());
    assert!(parse("[\"\"]").is_err());
    assert!(parse("[\"[z-a]\"]").is_err());
    let many = format!("[{}]", vec!["\"x\""; MAX_EXCLUDE + 1].join(","));
    assert!(parse(&many).is_err());
}

#[test]
fn memory_budget_defaults_to_300_and_accepts_the_range() {
    assert_eq!(Config::default().memory.relations_mb, 300);
    let cfg = Config::parse(None, Some("[memory]\nrelations_mb = 1024"), None).unwrap();
    assert_eq!(cfg.memory.relations_mb, 1024);
}

#[test]
fn load_finds_project_file_upwards_and_ignores_user_dir() {
    let root = std::env::temp_dir().join(format!("unicorn-cfg-{}", std::process::id()));
    let user = root.join("home");
    let project = root.join("proj");
    let deep = project.join("src/a");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::create_dir_all(project.join(DIR_NAME)).unwrap();
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(user.join(FILE), "[strikes]\nweak = 5").unwrap();
    std::fs::write(project.join(DIR_NAME).join(FILE), "[strikes]\nweak = 6").unwrap();

    let cfg = Config::load_from(Some(&user), &deep).unwrap();
    assert_eq!(cfg.strikes.weak, 6);

    let without_project = Config::load_from(Some(&user), &root).unwrap();
    assert_eq!(without_project.strikes.weak, 5);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn the_os_user_folder_is_skipped_even_written_with_another_name() {
    // ~/.unicorn con [semantic] y un proyecto adentro de ~; la carpeta a saltear llega
    // escrita distinto (con `..`), como pasa con los nombres cortos de Windows
    let root = std::env::temp_dir().join(format!("unicorn-oshome-{}", std::process::id()));
    let real = root.join(DIR_NAME);
    let project = root.join("proj");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    let file = real.join(FILE);
    std::fs::write(&file, "[semantic]\nidle_minutes = 0\n").unwrap();
    assert_eq!(nearest_project_file(&project, &[]), Some(file.clone()));

    let aliased = project.join("..").join(DIR_NAME);
    assert_ne!(nearest_project_file(&project, &[&aliased]), Some(file));
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(feature = "dev-log")]
#[test]
fn with_dev_log_an_unreadable_config_is_logged() {
    let user = crate::test_util::TempPath::new("config-dev-log");
    std::fs::create_dir_all(&*user).unwrap();
    std::fs::write(
        user.join(FILE),
        "[strikes
weak =",
    )
    .unwrap();
    let (failed, lines) =
        crate::devlog::capture::events(|| Config::load_from(Some(&user), &user).is_err());
    assert!(failed);
    assert_eq!(
        (&lines[0]["area"], &lines[0]["event"]),
        (&"config".into(), &"invalid".into())
    );
    assert!(lines[0]["user"].as_str().unwrap().ends_with(FILE));
    assert!(lines[0]["error"].as_str().unwrap().contains("invalid"));
}
