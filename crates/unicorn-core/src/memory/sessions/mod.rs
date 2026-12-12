//! Memoria de sesiones: conocimiento destilado de las conversaciones (decisiones, pendientes,
//! descubrimientos), no resúmenes. Opcional: la activa y la calibra el Manager.
//!
//! Spec: `.litespec/archived/2612060229-unicorn-memoria-sesiones/`. La corrida (`run`, lanzada por
//! una tarea programada) lee los historiales, los parte en bloques, le pide a un modelo una memoria
//! breve en Markdown y la guarda por tema en `sessions.db`. El modelo es el local (`llama-server`) o,
//! si la persona lo activó, un proveedor gratuito de `cloud`, con el local de última opción. El LLM
//! corre solo ahí, en segundo plano; en caliente, `recall` lee la base sin LLM.
mod block;
pub mod calibrate;
pub mod cloud;
pub mod duplicates;
pub mod edit;
mod engine;
pub mod eval;
pub mod extract;
pub mod identity;
mod lines;
pub mod llm;
mod model;
pub mod pace;
mod pipeline;
mod plan;
mod readers;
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

pub(crate) use readers::claude::last_user_text;
