//! Memoria de sesiones: conocimiento destilado de las conversaciones (decisiones, pendientes,
//! descubrimientos), no resúmenes. Opcional: la activa y la calibra el Manager.
//!
//! Spec: `.litespec/archived/2612060229-unicorn-memoria-sesiones/`. La corrida (`run`, lanzada por
//! una tarea programada) lee los historiales, los parte en bloques, le pide a un modelo local
//! (`llama-server`) una memoria breve en Markdown y la guarda por tema en `sessions.db`. El LLM
//! corre solo ahí, en segundo plano; en caliente, `recall` lee la base sin LLM.
mod agents;
mod block;
pub mod calibrate;
pub mod edit;
pub mod eval;
pub mod extract;
pub mod llm;
mod model;
pub(crate) mod opencode;
pub mod pace;
mod pipeline;
mod plan;
mod ready;
pub mod recall;
mod redact;
mod relevance;
mod round;
pub mod run;
pub mod server;
pub mod store;
pub mod topics;
mod transcript;

pub(crate) use transcript::last_user_text;
