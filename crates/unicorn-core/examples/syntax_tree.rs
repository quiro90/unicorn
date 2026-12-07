//! Herramienta para escribir la consulta de un lenguaje (`src/syntax/queries/<id>.scm`):
//! muestra el árbol de tree-sitter del archivo y el esquema que sale hoy.
//!
//! `cargo run -p unicorn-core --example syntax_tree -- ARCHIVO [--tree]`
use unicorn_core::syntax::{debug_tree, lang_for, outline};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("uso: syntax_tree ARCHIVO [--tree]");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(path).expect("no se pudo leer el archivo");
    // `x.rs.fixture` se analiza como `x.rs`
    let name = path.strip_suffix(".fixture").unwrap_or(path);
    println!("lenguaje: {:?}", lang_for(name, &text));
    if args.iter().any(|a| a == "--tree") {
        println!("{}", debug_tree(name, &text).unwrap_or_default());
    }
    match outline(name, &text) {
        None => println!("(sin esquema)"),
        Some(o) => {
            for d in &o.defs {
                println!(
                    "{}-{} @{} {} {} | {}{}",
                    d.start + 1,
                    d.end + 1,
                    d.decl + 1,
                    d.kind,
                    d.symbol,
                    d.signature,
                    if d.is_test { " | test" } else { "" }
                );
            }
            for (a, b) in &o.headers {
                println!("header {}-{}", a + 1, b + 1);
            }
        }
    }
}
