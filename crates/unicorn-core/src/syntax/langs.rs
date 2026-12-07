//! Tabla de lenguajes: la única fuente de qué es un archivo (lenguaje, si es código o
//! configuración) y de con qué se analiza su estructura.
//!
//! Agregar un lenguaje es agregar una fila: extensiones, gramática (si hay una que cargue en
//! el runtime de `tree-sitter`) y su consulta en `queries/<id>.scm`. Sin gramática, el código
//! se analiza con la heurística universal (`heuristic.rs`).
use tree_sitter::Language;

/// Qué tipo de archivo es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Código: tiene definiciones (por gramática o por heurística).
    Code,
    /// Configuración y datos: cuenta como código para el modelo semántico, sin esquema.
    Config,
}

pub struct LangDef {
    pub id: &'static str,
    /// Extensiones en minúsculas, sin punto.
    pub exts: &'static [&'static str],
    /// Nombres de archivo exactos, en minúsculas.
    pub names: &'static [&'static str],
    /// Intérpretes del shebang (`#!/usr/bin/env python3` → `python`).
    pub shebang: &'static [&'static str],
    pub class: Class,
    pub grammar: Option<fn() -> Language>,
    pub query: Option<&'static str>,
    /// Separador del símbolo cualificado (`Tipo::fn`, `Clase.metodo`).
    pub sep: &'static str,
}

impl std::fmt::Debug for LangDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

/// Lenguaje de un archivo por nombre, extensión o shebang. `text` solo se mira para
/// las extensiones ambiguas y los archivos sin extensión.
pub fn lang_for(path: &str, text: &str) -> Option<&'static LangDef> {
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_lowercase();
    if let Some(l) = LANGS.iter().find(|l| l.names.contains(&name.as_str())) {
        return Some(l);
    }
    match name.rsplit_once('.') {
        Some((_, ext)) => by_ext(ext, text),
        None => by_shebang(text),
    }
}

/// El archivo es código o configuración (lo demás es texto). Solo por la ruta.
pub fn is_code(path: &str) -> bool {
    lang_for(path, "").is_some()
}

/// Fila de un lenguaje por id.
pub fn by_id(id: &str) -> Option<&'static LangDef> {
    LANGS.iter().find(|l| l.id == id)
}

fn by_ext(ext: &str, text: &str) -> Option<&'static LangDef> {
    // `.m` es Objective-C o MATLAB: se decide por el contenido
    if ext == "m" {
        let objc = ["@interface", "@implementation", "#import", "@protocol"]
            .iter()
            .any(|m| text.contains(m));
        return by_id(if objc || text.is_empty() {
            "objc"
        } else {
            "matlab"
        });
    }
    LANGS.iter().find(|l| l.exts.contains(&ext))
}

fn by_shebang(text: &str) -> Option<&'static LangDef> {
    let first = text.lines().next()?.strip_prefix("#!")?;
    let mut words = first.split_whitespace();
    let mut prog = words.next()?.rsplit('/').next()?;
    if prog == "env" {
        prog = words.find(|w| !w.starts_with('-'))?;
    }
    // `python3.12`, `pwsh-preview`: solo la parte alfabética
    let prog = prog
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '-')
        .to_lowercase();
    LANGS.iter().find(|l| l.shebang.contains(&prog.as_str()))
}

/// Fila de código con gramática y consulta.
macro_rules! code {
    ($id:literal, $grammar:expr, [$($ext:literal),*], [$($name:literal),*], [$($sb:literal),*], $sep:literal) => {
        LangDef {
            id: $id,
            exts: &[$($ext),*],
            names: &[$($name),*],
            shebang: &[$($sb),*],
            class: Class::Code,
            grammar: Some(|| $grammar.into()),
            query: Some(include_str!(concat!("queries/", $id, ".scm"))),
            sep: $sep,
        }
    };
}

/// Fila de código sin gramática usable: va a la heurística universal.
macro_rules! bare {
    ($id:literal, [$($ext:literal),*], [$($name:literal),*], [$($sb:literal),*]) => {
        LangDef {
            id: $id,
            exts: &[$($ext),*],
            names: &[$($name),*],
            shebang: &[$($sb),*],
            class: Class::Code,
            grammar: None,
            query: None,
            sep: ".",
        }
    };
}

/// Fila de configuración o datos.
macro_rules! config {
    ($id:literal, [$($ext:literal),*], [$($name:literal),*]) => {
        LangDef {
            id: $id,
            exts: &[$($ext),*],
            names: &[$($name),*],
            shebang: &[],
            class: Class::Config,
            grammar: None,
            query: None,
            sep: ".",
        }
    };
}

/// En orden: ante una extensión repetida gana la primera fila.
pub static LANGS: &[LangDef] = &[
    // --- lenguajes principales ---
    code!("rust", tree_sitter_rust::LANGUAGE, ["rs"], [], [], "::"),
    code!(
        "c_sharp",
        tree_sitter_c_sharp::LANGUAGE,
        ["cs", "csx"],
        [],
        [],
        "."
    ),
    code!("dart", tree_sitter_dart::LANGUAGE, ["dart"], [], [], "."),
    code!("c", tree_sitter_c::LANGUAGE, ["c"], [], [], "::"),
    // `.h` va con C++: su gramática acepta C
    code!(
        "cpp",
        tree_sitter_cpp::LANGUAGE,
        [
            "cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h", "inl", "ipp", "tpp", "ino", "metal"
        ],
        [],
        [],
        "::"
    ),
    code!("objc", tree_sitter_objc::LANGUAGE, ["m", "mm"], [], [], "."),
    code!(
        "cuda",
        tree_sitter_cuda::LANGUAGE,
        ["cu", "cuh"],
        [],
        [],
        "::"
    ),
    code!("java", tree_sitter_java::LANGUAGE, ["java"], [], [], "."),
    code!(
        "kotlin",
        tree_sitter_kotlin_ng::LANGUAGE,
        ["kt", "kts"],
        [],
        [],
        "."
    ),
    code!(
        "scala",
        tree_sitter_scala::LANGUAGE,
        ["scala", "sc", "sbt"],
        [],
        [],
        "."
    ),
    code!(
        "javascript",
        tree_sitter_javascript::LANGUAGE,
        ["js", "jsx", "mjs", "cjs"],
        [],
        ["node", "deno", "bun"],
        "."
    ),
    code!(
        "typescript",
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        ["ts", "mts", "cts"],
        [],
        ["ts-node", "tsx"],
        "."
    ),
    code!(
        "tsx",
        tree_sitter_typescript::LANGUAGE_TSX,
        ["tsx"],
        [],
        [],
        "."
    ),
    code!(
        "python",
        tree_sitter_python::LANGUAGE,
        ["py", "pyi", "pyw"],
        ["sconstruct", "sconscript"],
        ["python", "pypy"],
        "."
    ),
    code!("go", tree_sitter_go::LANGUAGE, ["go"], [], [], "."),
    code!(
        "php",
        tree_sitter_php::LANGUAGE_PHP,
        ["php", "phtml", "php3", "php4", "php5", "phps"],
        [],
        ["php"],
        "."
    ),
    code!(
        "ruby",
        tree_sitter_ruby::LANGUAGE,
        ["rb", "rake", "gemspec", "ru"],
        [
            "rakefile",
            "gemfile",
            "guardfile",
            "podfile",
            "vagrantfile",
            "fastfile"
        ],
        ["ruby"],
        "::"
    ),
    code!("swift", tree_sitter_swift::LANGUAGE, ["swift"], [], [], "."),
    code!(
        "lua",
        tree_sitter_lua::LANGUAGE,
        ["lua"],
        [],
        ["lua", "luajit"],
        "."
    ),
    code!(
        "bash",
        tree_sitter_bash::LANGUAGE,
        ["sh", "bash", "zsh", "ksh"],
        [".bashrc", ".zshrc", ".profile", ".bash_profile"],
        ["sh", "bash", "zsh", "ksh", "dash"],
        "."
    ),
    code!(
        "powershell",
        tree_sitter_powershell::LANGUAGE,
        ["ps1", "psm1", "psd1"],
        [],
        ["pwsh", "powershell"],
        "."
    ),
    // --- pedidos explícitamente: Pascal, F#, Visual Basic, Fortran ---
    code!(
        "pascal",
        tree_sitter_pascal::LANGUAGE,
        ["pas", "dpr", "lpr", "dpk", "lpk"],
        [],
        [],
        "."
    ),
    code!(
        "fsharp",
        tree_sitter_fsharp::LANGUAGE_FSHARP,
        ["fs", "fsx", "fsscript"],
        [],
        [],
        "."
    ),
    code!(
        "fsharp_signature",
        tree_sitter_fsharp::LANGUAGE_SIGNATURE,
        ["fsi"],
        [],
        [],
        "."
    ),
    code!("vbnet", tree_sitter_vbnet::LANGUAGE, ["vb"], [], [], "."),
    code!(
        "vb6",
        wicked_estate_tree_sitter_vb6::LANGUAGE,
        ["bas", "frm", "ctl", "dsr"],
        [],
        [],
        "."
    ),
    code!(
        "vba",
        wicked_estate_tree_sitter_vba::LANGUAGE,
        ["cls", "vba"],
        [],
        [],
        "."
    ),
    code!(
        "fortran",
        tree_sitter_fortran::LANGUAGE,
        ["f90", "f95", "f03", "f08", "f", "for", "f77", "fpp", "ftn"],
        [],
        [],
        "."
    ),
    // --- JVM, funcionales y Lisp ---
    code!(
        "groovy",
        tree_sitter_groovy::LANGUAGE,
        ["groovy", "gradle", "gvy"],
        ["jenkinsfile"],
        ["groovy"],
        "."
    ),
    code!(
        "clojure",
        tree_sitter_clojure_orchard::LANGUAGE,
        ["clj", "cljs", "cljc", "edn", "bb"],
        [],
        ["bb"],
        "."
    ),
    code!(
        "haskell",
        tree_sitter_haskell::LANGUAGE,
        ["hs", "lhs"],
        [],
        ["runhaskell"],
        "."
    ),
    code!(
        "ocaml",
        tree_sitter_ocaml::LANGUAGE_OCAML,
        ["ml"],
        [],
        ["ocaml"],
        "."
    ),
    code!(
        "ocaml_interface",
        tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE,
        ["mli"],
        [],
        [],
        "."
    ),
    code!(
        "elixir",
        tree_sitter_elixir::LANGUAGE,
        ["ex", "exs"],
        [],
        ["elixir"],
        "."
    ),
    code!(
        "erlang",
        tree_sitter_erlang::LANGUAGE,
        ["erl", "hrl"],
        ["rebar.config"],
        ["escript"],
        "."
    ),
    code!("elm", tree_sitter_elm::LANGUAGE, ["elm"], [], [], "."),
    code!("gleam", tree_sitter_gleam::LANGUAGE, ["gleam"], [], [], "."),
    code!(
        "commonlisp",
        tree_sitter_commonlisp::LANGUAGE_COMMONLISP,
        ["lisp", "lsp", "cl", "asd"],
        [],
        ["sbcl"],
        "."
    ),
    code!(
        "scheme",
        tree_sitter_scheme::LANGUAGE,
        ["scm", "ss", "sld", "sls"],
        [],
        ["guile", "chicken"],
        "."
    ),
    code!(
        "racket",
        tree_sitter_racket::LANGUAGE,
        ["rkt", "rktl"],
        [],
        ["racket"],
        "."
    ),
    code!("elisp", tree_sitter_elisp::LANGUAGE, ["el"], [], [], "."),
    // --- sistemas ---
    code!(
        "zig",
        tree_sitter_zig::LANGUAGE,
        ["zig", "zon"],
        [],
        [],
        "."
    ),
    code!("d", tree_sitter_d::LANGUAGE, ["d", "di"], [], [], "."),
    code!(
        "ada",
        tree_sitter_ada::LANGUAGE,
        ["adb", "ads", "ada"],
        [],
        [],
        "."
    ),
    code!("odin", tree_sitter_odin::LANGUAGE, ["odin"], [], [], "."),
    // --- científicos y scripting ---
    code!(
        "julia",
        tree_sitter_julia::LANGUAGE,
        ["jl"],
        [],
        ["julia"],
        "."
    ),
    code!(
        "r",
        tree_sitter_r::LANGUAGE,
        ["r", "rprofile"],
        [".rprofile"],
        ["rscript"],
        "."
    ),
    code!(
        "matlab",
        tree_sitter_matlab::LANGUAGE,
        [],
        [],
        ["octave"],
        "."
    ),
    code!(
        "perl",
        ts_parser_perl::LANGUAGE,
        ["pl", "pm", "t", "psgi"],
        [],
        ["perl"],
        "::"
    ),
    code!(
        "tcl",
        tree_sitter_tcl::LANGUAGE,
        ["tcl", "tk", "itcl"],
        [],
        ["tclsh", "wish"],
        "::"
    ),
    code!(
        "awk",
        konomanoasa_tree_sitter_awk::LANGUAGE,
        ["awk", "gawk"],
        [],
        ["awk", "gawk", "mawk"],
        "."
    ),
    // --- shaders y hardware ---
    code!(
        "glsl",
        tree_sitter_glsl::LANGUAGE_GLSL,
        ["glsl", "vert", "frag", "comp", "geom", "tesc", "tese"],
        [],
        [],
        "."
    ),
    code!(
        "hlsl",
        tree_sitter_hlsl::LANGUAGE_HLSL,
        ["hlsl", "hlsli", "fx", "fxh", "cginc", "compute", "shader"],
        [],
        [],
        "::"
    ),
    code!(
        "verilog",
        tree_sitter_verilog::LANGUAGE,
        ["v", "vh"],
        [],
        [],
        "."
    ),
    code!(
        "systemverilog",
        tree_sitter_systemverilog::LANGUAGE,
        ["sv", "svh"],
        [],
        [],
        "."
    ),
    code!(
        "vhdl",
        tree_sitter_vhdl::LANGUAGE,
        ["vhd", "vhdl"],
        [],
        [],
        "."
    ),
    // --- UI y componentes ---
    code!("qml", tree_sitter_qmljs::LANGUAGE, ["qml"], [], [], "."),
    code!("vue", tree_sitter_vue_next::LANGUAGE, ["vue"], [], [], "."),
    code!(
        "svelte",
        tree_sitter_svelte_ng::LANGUAGE,
        ["svelte"],
        [],
        [],
        "."
    ),
    // --- datos, interfaces y construcción ---
    code!(
        "sql",
        tree_sitter_sequel::LANGUAGE,
        ["sql", "ddl", "psql", "pgsql", "mysql"],
        [],
        [],
        "."
    ),
    code!("proto", tree_sitter_proto::LANGUAGE, ["proto"], [], [], "."),
    code!(
        "graphql",
        tree_sitter_graphql::LANGUAGE,
        ["graphql", "gql", "graphqls"],
        [],
        [],
        "."
    ),
    code!(
        "solidity",
        tree_sitter_solidity::LANGUAGE,
        ["sol"],
        [],
        [],
        "."
    ),
    code!("nix", tree_sitter_nix::LANGUAGE, ["nix"], [], [], "."),
    code!(
        "hcl",
        tree_sitter_hcl::LANGUAGE,
        ["tf", "tfvars", "hcl", "nomad"],
        [],
        [],
        "."
    ),
    code!(
        "cmake",
        tree_sitter_cmake::LANGUAGE,
        ["cmake"],
        ["cmakelists.txt"],
        [],
        "."
    ),
    code!(
        "make",
        tree_sitter_make::LANGUAGE,
        ["mk", "mak", "make"],
        ["makefile", "gnumakefile", "bsdmakefile"],
        ["make"],
        "."
    ),
    code!(
        "dockerfile",
        tree_sitter_containerfile::LANGUAGE,
        ["dockerfile", "containerfile"],
        ["dockerfile", "containerfile"],
        [],
        "."
    ),
    // --- código sin gramática compatible: heurística universal ---
    // Nim: la gramática de crates.io solo reconoce `proc` y `func` (falla con `type` y `method`)
    bare!("nim", ["nim", "nims", "nimble"], [], []),
    bare!("wgsl", ["wgsl", "wesl"], [], []),
    bare!("thrift", ["thrift"], [], []),
    bare!("vala", ["vala", "vapi"], [], []),
    bare!("vbscript", ["vbs", "wsf"], [], ["cscript"]),
    bare!("asm", ["asm", "s", "nasm"], [], []),
    bare!("cobol", ["cob", "cbl", "cpy"], [], []),
    bare!("batch", ["bat", "cmd"], [], []),
    bare!("crystal", ["cr"], [], ["crystal"]),
    bare!("haxe", ["hx"], [], []),
    bare!("coffeescript", ["coffee"], [], ["coffee"]),
    bare!("purescript", ["purs"], [], []),
    bare!("reason", ["re", "rei"], [], []),
    bare!(
        "raku",
        ["raku", "rakumod", "p6", "pm6"],
        [],
        ["raku", "perl6"]
    ),
    bare!("hack", ["hack", "hhi"], [], []),
    bare!("fish", ["fish"], [], ["fish"]),
    bare!("autohotkey", ["ahk"], [], []),
    bare!("abap", ["abap"], [], []),
    bare!("plsql", ["pks", "pkb", "pls", "plb"], [], []),
    bare!("smalltalk", ["st"], [], []),
    bare!("prolog", ["prolog"], [], ["swipl"]),
    bare!("apex", ["apex", "trigger"], [], []),
    bare!("just", ["just"], ["justfile", ".justfile"], []),
    bare!("delphi_form", ["dfm", "lfm", "fmx"], [], []),
    // --- configuración y datos ---
    config!("json", ["json", "jsonc", "json5", "geojson"], []),
    config!("yaml", ["yaml", "yml"], []),
    config!("toml", ["toml"], ["cargo.lock"]),
    config!(
        "ini",
        ["ini", "cfg", "conf", "properties", "editorconfig"],
        []
    ),
    config!(
        "xml",
        [
            "xml", "csproj", "vbproj", "fsproj", "props", "targets", "xaml", "ui", "plist"
        ],
        []
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn id(path: &str, text: &str) -> Option<&'static str> {
        lang_for(path, text).map(|l| l.id)
    }

    #[test]
    fn detects_by_name_extension_and_shebang() {
        assert_eq!(id("src/Main.PAS", ""), Some("pascal"));
        assert_eq!(id("a/CMakeLists.txt", ""), Some("cmake"));
        assert_eq!(id("Makefile", ""), Some("make"));
        assert_eq!(id("x/types.d.ts", ""), Some("typescript"));
        assert_eq!(id("App.tsx", ""), Some("tsx"));
        assert_eq!(id("a.h", ""), Some("cpp"));
        assert_eq!(id("Form1.vb", ""), Some("vbnet"));
        assert_eq!(id("lib.fs", ""), Some("fsharp"));
        assert_eq!(id("x.R", ""), Some("r"));
        assert_eq!(
            id("run", "#!/usr/bin/env python3.12\nprint(1)\n"),
            Some("python")
        );
        assert_eq!(id("deploy", "#!/bin/bash -e\n"), Some("bash"));
        assert_eq!(id("notes.txt", ""), None);
        assert_eq!(id("README", "hola"), None);
    }

    #[test]
    fn ambiguous_m_by_content() {
        assert_eq!(
            id("a.m", "#import <Foundation/Foundation.h>\n"),
            Some("objc")
        );
        assert_eq!(
            id("a.m", "function y = f(x)\n  y = x;\nend\n"),
            Some("matlab")
        );
    }

    #[test]
    fn extensions_are_unique_and_lowercase() {
        let (mut exts, mut names) = (
            std::collections::HashMap::new(),
            std::collections::HashMap::new(),
        );
        for l in LANGS {
            for (list, seen) in [(l.exts, &mut exts), (l.names, &mut names)] {
                for e in list {
                    assert_eq!(*e, e.to_lowercase(), "{}: {e}", l.id);
                    if let Some(prev) = seen.insert(*e, l.id) {
                        panic!("`{e}` en {prev} y {}", l.id);
                    }
                }
            }
        }
    }

    /// La lista de lenguajes de `.litespec/docs/busqueda.md` es la de esta tabla.
    #[test]
    fn the_docs_list_every_language_by_level() {
        let doc = include_str!("../../../../.litespec/docs/busqueda.md");
        let listed = |label: &str| -> Vec<&str> {
            let line = doc
                .lines()
                .find(|l| l.starts_with(label))
                .unwrap_or_else(|| panic!("falta `{label}` en busqueda.md"));
            let ids = line.split_once(":**").map_or("", |(_, rest)| rest);
            let ids = ids.split(". ").next().unwrap_or(ids);
            ids.split('`').skip(1).step_by(2).collect()
        };
        let with_grammar: Vec<&str> = LANGS
            .iter()
            .filter(|l| l.grammar.is_some())
            .map(|l| l.id)
            .collect();
        let heuristic: Vec<&str> = LANGS
            .iter()
            .filter(|l| l.class == Class::Code && l.grammar.is_none())
            .map(|l| l.id)
            .collect();
        assert_eq!(listed("- **Con gramática"), with_grammar);
        assert_eq!(listed("- **Con heurística"), heuristic);
    }

    #[test]
    fn every_grammar_loads_and_every_query_compiles() {
        for l in LANGS {
            let Some(g) = l.grammar else { continue };
            let lang = g();
            let mut p = tree_sitter::Parser::new();
            p.set_language(&lang)
                .unwrap_or_else(|e| panic!("{}: {e}", l.id));
            assert!(p.parse("", None).is_some(), "{}", l.id);
            let q = l.query.unwrap_or_else(|| panic!("{}: sin consulta", l.id));
            tree_sitter::Query::new(&lang, q).unwrap_or_else(|e| panic!("{}: {e}", l.id));
        }
    }
}
