//! `map`: árbol compacto del proyecto (directorios, conteos, lenguajes).
use std::collections::BTreeMap;

use anyhow::Result;
use serde::Serialize;

use crate::model::Query;
use crate::walk::walk;

/// Máximo de archivos sueltos de la raíz que se listan.
pub const MAX_ROOT_FILES: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct LangCount {
    pub lang: String,
    pub files: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirEntry {
    pub name: String,
    /// Archivos recursivos (incluye los de directorios más profundos que `depth`).
    pub files: usize,
    /// Lenguaje dominante (por extensión).
    pub lang: String,
    pub dirs: Vec<DirEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MapResponse {
    pub schema_version: u32,
    pub root: String,
    pub files: usize,
    pub langs: Vec<LangCount>,
    pub dirs: Vec<DirEntry>,
    pub root_files: Vec<String>,
    pub root_files_more: usize,
}

/// Lenguaje a partir de la extensión (tabla pequeña; otras → la extensión).
pub fn lang_of(file_name: &str) -> String {
    let ext = match file_name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() && !e.is_empty() => e.to_lowercase(),
        _ => return "other".into(),
    };
    match ext.as_str() {
        "rs" => "rust",
        "md" => "md",
        "ts" | "tsx" => "ts",
        "js" => "js",
        "py" => "python",
        "dart" => "dart",
        "go" => "go",
        "toml" => "toml",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        other => return other.to_string(),
    }
    .into()
}

#[derive(Default)]
struct Node {
    files: usize,
    langs: BTreeMap<String, usize>,
    children: BTreeMap<String, Node>,
}

fn ranked(langs: &BTreeMap<String, usize>) -> Vec<(String, usize)> {
    let mut v: Vec<_> = langs.iter().map(|(k, c)| (k.clone(), *c)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

fn convert(name: &str, n: &Node, level: usize, depth: usize) -> DirEntry {
    let lang = ranked(&n.langs)
        .first()
        .map(|l| l.0.clone())
        .unwrap_or_default();
    let dirs = if level < depth {
        n.children
            .iter()
            .map(|(k, c)| convert(k, c, level + 1, depth))
            .collect()
    } else {
        vec![]
    };
    DirEntry {
        name: name.to_string(),
        files: n.files,
        lang,
        dirs,
    }
}

pub fn build_map(q: &Query, depth: usize) -> Result<MapResponse> {
    let files = walk(q)?;
    let mut root = Node::default();
    let mut root_files = Vec::new();
    for f in &files {
        let lang = lang_of(f.rel.rsplit('/').next().unwrap_or(&f.rel));
        let parts: Vec<&str> = f.rel.split('/').collect();
        let mut node = &mut root;
        node.files += 1;
        *node.langs.entry(lang.clone()).or_default() += 1;
        for dir in &parts[..parts.len() - 1] {
            node = node.children.entry((*dir).to_string()).or_default();
            node.files += 1;
            *node.langs.entry(lang.clone()).or_default() += 1;
        }
        if parts.len() == 1 {
            root_files.push(f.rel.clone());
        }
    }
    root_files.sort();
    let more = root_files.len().saturating_sub(MAX_ROOT_FILES);
    root_files.truncate(MAX_ROOT_FILES);
    let root_label = q
        .paths
        .first()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ".".into());
    Ok(MapResponse {
        schema_version: 1,
        root: root_label.replace('\\', "/"),
        files: root.files,
        langs: ranked(&root.langs)
            .into_iter()
            .map(|(lang, files)| LangCount { lang, files })
            .collect(),
        dirs: root
            .children
            .iter()
            .map(|(k, c)| convert(k, c, 1, depth))
            .collect(),
        root_files,
        root_files_more: more,
    })
}

pub fn render_map_compact(m: &MapResponse) -> String {
    fn dir(out: &mut String, d: &DirEntry, indent: usize) {
        out.push_str(&format!(
            "{}{}/ {} {}\n",
            "  ".repeat(indent),
            d.name,
            d.files,
            d.lang
        ));
        for c in &d.dirs {
            dir(out, c, indent + 1);
        }
    }
    let langs: Vec<String> = m
        .langs
        .iter()
        .map(|l| format!("{} {}", l.lang, l.files))
        .collect();
    let mut out = format!(
        "ROOT: {}  FILES: {}  LANGS: {}\n",
        m.root,
        m.files,
        langs.join(", ")
    );
    for d in &m.dirs {
        dir(&mut out, d, 0);
    }
    for f in &m.root_files {
        out.push_str(f);
        out.push('\n');
    }
    if m.root_files_more > 0 {
        out.push_str(&format!("+{} more\n", m.root_files_more));
    }
    out
}

pub fn render_map_json(m: &MapResponse) -> String {
    serde_json::to_string_pretty(m).unwrap_or_default()
}
