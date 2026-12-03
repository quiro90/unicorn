//! Núcleo de Unicorn: tipos de frontera, constructor de contexto y render.
pub mod chunk;
pub mod config;
pub mod container;
pub mod context;
pub mod corpus;
pub mod definition;
pub mod eval;
pub mod expand;
pub mod files;
pub mod fuse;
pub mod index;
#[cfg(feature = "embeddings")]
mod inference;
pub mod mmr;
pub mod model;
pub mod neural;
pub mod prefilter;
pub mod query;
pub mod render;
pub mod retrieve;
pub mod run;
pub mod score;
pub mod semantic;
pub mod sources;
pub mod stats;
pub mod suggest;
pub mod symbol;
mod synonyms;
pub mod syntax;
#[cfg(test)]
mod test_util;
pub mod tokenize;
pub mod tokens;
pub mod walk;

pub use context::build_context;
pub use model::*;
pub use render::{render_compact, render_json};
pub use retrieve::retrieve;
pub use tokens::{chars_for, estimate_tokens, tokens_for};
