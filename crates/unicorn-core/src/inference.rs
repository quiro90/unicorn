//! Inferencia local para los modelos Qwen3 distribuidos en GGUF.
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail, ensure};
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::token::LlamaToken;

const DIMENSION: usize = 512;
const CONTEXT_LIMIT: u32 = 2048;
/// Secuencias que caben a la vez en un lote (cada una con su `seq_id`).
const MAX_SEQUENCES: usize = 16;
/// Tokens máximos de un fragmento al vectorizarlo o puntuarlo.
const DOCUMENT_TOKENS: usize = 64;
/// Tokens máximos de un par consulta-documento del reranker (prompt incluido).
const RERANK_PAIR_TOKENS: usize = 384;
/// Tokens máximos por lote: acota cuánto puede pasarse del tope de tiempo.
const GROUP_TOKENS: usize = 512;
const QUERY_INSTRUCTION: &str =
    "Given a code search query, retrieve relevant code and documentation that answer the query.";

// llama.cpp admite una sola inicialización aunque se carguen ambos modelos.
static BACKEND: LazyLock<llama_cpp_2::Result<LlamaBackend>> = LazyLock::new(|| {
    let mut backend = LlamaBackend::init()?;
    backend.void_logs();
    Ok(backend)
});

fn backend() -> Result<&'static LlamaBackend> {
    BACKEND
        .as_ref()
        .map_err(|err| anyhow!("no se pudo iniciar el motor GGUF: {err}"))
}

enum ModelKind {
    Embedding,
    Reranker(RerankPrompt),
}

struct RerankPrompt {
    prefix: Vec<LlamaToken>,
    separator: String,
    suffix: Vec<LlamaToken>,
    yes: usize,
    no: usize,
}

impl RerankPrompt {
    fn from_model(model: &LlamaModel) -> Result<Self> {
        let template = model
            .meta_val_str("tokenizer.chat_template.rerank")
            .context("el GGUF no contiene el prompt de Qwen3 Reranker")?;
        let (prefix, remaining) = template
            .split_once("{query}")
            .context("el prompt del reranker no contiene el campo query")?;
        let (separator, suffix) = remaining
            .split_once("{document}")
            .context("el prompt del reranker no contiene el campo document")?;
        let vocab = model.vocab();
        let answer_token = |text: &[u8]| {
            let tokens = vocab.tokenize(text, false, false);
            let [LlamaToken(id)] = tokens.as_slice() else {
                bail!("el vocabulario del reranker debe usar un token por respuesta");
            };
            Ok(usize::try_from(*id)?)
        };
        Ok(Self {
            prefix: vocab.tokenize(prefix.as_bytes(), false, true),
            separator: separator.to_owned(),
            suffix: vocab.tokenize(suffix.as_bytes(), false, true),
            yes: answer_token(b"yes")?,
            no: answer_token(b"no")?,
        })
    }
}

pub(crate) struct Engine {
    // El binding puede mutar el modelo al crear contextos. Las inferencias
    // que usan el mismo modelo comparten el cerrojo durante toda la evaluación.
    model: Mutex<LlamaModel>,
    kind: ModelKind,
    context_limit: usize,
}

impl Engine {
    pub(crate) fn load(path: &Path) -> Result<Self> {
        ensure!(
            path.is_file(),
            "no se encontró el modelo {}",
            path.display()
        );
        let params = LlamaModelParams::default()
            .with_n_gpu_layers(0)
            .with_use_mmap(true);
        let model = LlamaModel::load_from_file(backend()?, path, &params)
            .with_context(|| format!("no se pudo cargar el modelo {}", path.display()))?;
        ensure!(
            model.meta_val_str("general.architecture")? == "qwen3",
            "se esperaba un modelo Qwen3 en {}",
            path.display()
        );
        let kind = match model.meta_val_str("qwen3.pooling_type")?.as_str() {
            "3" if model.n_embd_out() >= DIMENSION as i32 => ModelKind::Embedding,
            "4" if model.n_cls_out() == 2 => ModelKind::Reranker(RerankPrompt::from_model(&model)?),
            _ => bail!(
                "modelo Qwen3 de inferencia incompatible: {}",
                path.display()
            ),
        };
        let context_limit = model.n_ctx_train().min(CONTEXT_LIMIT) as usize;
        ensure!(context_limit > 0, "el modelo declara un contexto vacío");
        Ok(Self {
            model: Mutex::new(model),
            kind,
            context_limit,
        })
    }

    /// Un vector por texto, en lote y con un solo contexto reutilizado. Si se
    /// vence `deadline` devuelve solo los primeros (se comprueba entre lotes).
    pub(crate) fn embed_documents<S: AsRef<str>>(
        &self,
        texts: &[S],
        deadline: Instant,
    ) -> Result<Vec<Vec<f32>>> {
        self.embed_batch(texts.iter().map(|t| t.as_ref().to_owned()), deadline)
    }

    #[cfg(test)]
    fn embed_document(&self, document: &str) -> Result<Vec<f32>> {
        let mut out = self.embed_documents(&[document], far_deadline())?;
        out.pop().context("sin embedding")
    }

    pub(crate) fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        let text = format!("Instruct: {QUERY_INSTRUCTION}\nQuery: {query}");
        let mut out = self.embed_batch([text], far_deadline())?;
        out.pop().context("sin embedding")
    }

    fn embed_batch(
        &self,
        texts: impl IntoIterator<Item = String>,
        deadline: Instant,
    ) -> Result<Vec<Vec<f32>>> {
        ensure!(
            matches!(self.kind, ModelKind::Embedding),
            "se esperaba un modelo Qwen3 Embedding"
        );
        let model = self.model.lock().map_err(|err| anyhow!("{err}"))?;
        let vocab = model.vocab();
        let limit = self.context_limit.min(DOCUMENT_TOKENS);
        let sequences: Vec<Vec<LlamaToken>> = texts
            .into_iter()
            .map(|text| {
                let mut tokens = vocab.tokenize(text.as_bytes(), false, false);
                tokens.truncate(limit - 1);
                // Qwen3 Embedding agrega EOS, que también debe quedar tras un recorte.
                tokens.push(vocab.eos());
                tokens
            })
            .collect();
        self.run(
            &model,
            &sequences,
            LlamaPoolingType::Last,
            deadline,
            |ctx, seq, _| {
                let embedding = ctx.embeddings_seq_ith(seq)?;
                let values = &embedding[..DIMENSION];
                let norm = values.iter().map(|value| value * value).sum::<f32>().sqrt();
                ensure!(
                    norm.is_finite() && norm > 0.0,
                    "embedding con norma inválida"
                );
                Ok(values.iter().map(|value| value / norm).collect())
            },
        )
    }

    #[cfg(test)]
    fn rerank(&self, query: &str, doc: &str) -> Result<f32> {
        let mut out = self.rerank_batch(query, &[doc], far_deadline())?;
        out.pop().context("sin puntuación")
    }

    /// Una puntuación por documento, en lote; si se vence `deadline`, solo las primeras.
    pub(crate) fn rerank_batch<S: AsRef<str>>(
        &self,
        query: &str,
        docs: &[S],
        deadline: Instant,
    ) -> Result<Vec<f32>> {
        let ModelKind::Reranker(prompt) = &self.kind else {
            bail!("se esperaba un modelo Qwen3 Reranker");
        };
        let model = self.model.lock().map_err(|err| anyhow!("{err}"))?;
        let budget = self
            .context_limit
            .min(RERANK_PAIR_TOKENS)
            .checked_sub(prompt.prefix.len() + prompt.suffix.len())
            .filter(|budget| *budget > 0)
            .context("el contexto del reranker es menor que su prompt")?;
        let vocab = model.vocab();
        let sequences: Vec<Vec<LlamaToken>> = docs
            .iter()
            .map(|doc| {
                let body = format!("{query}{}{}", prompt.separator, doc.as_ref());
                let mut body = vocab.tokenize(body.as_bytes(), false, false);
                body.truncate(budget);
                let mut tokens =
                    Vec::with_capacity(prompt.prefix.len() + body.len() + prompt.suffix.len());
                tokens.extend_from_slice(&prompt.prefix);
                tokens.extend(body);
                tokens.extend_from_slice(&prompt.suffix);
                tokens
            })
            .collect();
        self.run(
            &model,
            &sequences,
            LlamaPoolingType::None,
            deadline,
            |ctx, _, last| {
                let logits = ctx.get_logits_ith(last);
                let yes = logits[prompt.yes];
                let no = logits[prompt.no];
                ensure!(
                    yes.is_finite() && no.is_finite(),
                    "logits inválidos del reranker"
                );
                Ok(1.0 / (1.0 + (no - yes).exp()))
            },
        )
    }

    /// Decodifica las secuencias en lotes multi-secuencia sobre un único
    /// contexto y lee el resultado de cada una con `read(contexto, seq_id,
    /// índice del último token en el lote)`.
    fn run<T>(
        &self,
        model: &LlamaModel,
        sequences: &[Vec<LlamaToken>],
        pooling: LlamaPoolingType,
        deadline: Instant,
        read: impl Fn(&LlamaContext<'_>, i32, i32) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut out = Vec::with_capacity(sequences.len());
        if sequences.is_empty() {
            return Ok(out);
        }
        let n_ctx = u32::try_from(self.context_limit)?;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8) as i32);
        let embeddings = pooling == LlamaPoolingType::Last;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n_ctx))
            .with_n_batch(n_ctx)
            .with_n_ubatch(n_ctx.min(RERANK_PAIR_TOKENS as u32))
            .with_n_seq_max(MAX_SEQUENCES as u32)
            .with_kv_unified(true)
            .with_n_threads(threads)
            .with_n_threads_batch(threads)
            .with_embeddings(embeddings)
            .with_pooling_type(pooling)
            .with_offload_kqv(false)
            .with_op_offload(false);
        let mut context = model.new_context(backend()?, params)?;
        let mut batch = LlamaBatch::new(self.context_limit, 1);
        let mut next = 0;
        let mut processed = 0usize;
        let mut spent = std::time::Duration::ZERO;
        while next < sequences.len() {
            if Instant::now() >= deadline {
                break;
            }
            let mut end = next;
            let mut used = 0;
            while end < sequences.len()
                && end - next < MAX_SEQUENCES
                && (end == next || used + sequences[end].len() <= GROUP_TOKENS)
            {
                ensure!(
                    !sequences[end].is_empty() && sequences[end].len() <= self.context_limit,
                    "secuencia fuera del contexto del modelo"
                );
                used += sequences[end].len();
                end += 1;
            }
            // Con la velocidad medida, no se empieza un lote que ya no terminaría a tiempo.
            if processed > 0
                && let Some(seconds) = spent.checked_div(processed as u32)
                && Instant::now() + seconds * used as u32 > deadline
            {
                break;
            }
            batch.clear();
            let mut lasts = Vec::new();
            for (seq, tokens) in sequences[next..end].iter().enumerate() {
                for (position, &token) in tokens.iter().enumerate() {
                    let last = position + 1 == tokens.len();
                    // El pooling requiere marcar todo el lote. Al puntuar solo
                    // pedimos los logits del último token de cada prompt.
                    batch.add(token, position as i32, &[seq as i32], embeddings || last)?;
                }
                lasts.push(batch.n_tokens() - 1);
            }
            context.clear_kv_cache();
            let started = Instant::now();
            context.decode(&mut batch)?;
            spent += started.elapsed();
            processed += used;
            if std::env::var_os("UNICORN_SEMANTIC_DEBUG").is_some() {
                eprintln!(
                    "semantic: lote de {} secuencias, {} tokens, {:.2} s",
                    end - next,
                    used,
                    started.elapsed().as_secs_f64()
                );
            }
            for (seq, last) in lasts.into_iter().enumerate() {
                out.push(read(&context, seq as i32, last)?);
            }
            next = end;
        }
        Ok(out)
    }
}

fn far_deadline() -> Instant {
    Instant::now() + std::time::Duration::from_secs(24 * 3600)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model_path(name: &str) -> Option<std::path::PathBuf> {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
        let path = Path::new(&home)
            .join(".unicorn/models")
            .join(name)
            .join("model.gguf");
        path.is_file().then_some(path)
    }

    fn cosine(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| x * y).sum()
    }

    #[test]
    #[ignore = "requiere ~/.unicorn/models/qwen3-embedding-0.6b-q8_0/model.gguf"]
    fn batch_embeddings_match_individual() {
        let path = model_path("qwen3-embedding-0.6b-q8_0").expect("falta el modelo");
        let engine = Engine::load(&path).unwrap();
        let texts = [
            "fn parse_config(path: &Path) -> Config { read the toml file }".to_owned(),
            "class OrderService { void submitOrder(Order o) }".to_owned(),
            "Documentación del módulo de autenticación y sesiones".to_owned(),
            "x ".repeat(3000),
        ];
        let batch = engine.embed_documents(&texts, far_deadline()).unwrap();
        assert_eq!(batch.len(), texts.len());
        for (text, vector) in texts.iter().zip(&batch) {
            let single = engine.embed_document(text).unwrap();
            assert!(
                cosine(&single, vector) > 0.999,
                "lote distinto del individual"
            );
        }
    }

    #[test]
    #[ignore = "requiere ~/.unicorn/models/qwen3-reranker-0.6b-q8_0/model.gguf"]
    fn batch_rerank_matches_individual() {
        let path = model_path("qwen3-reranker-0.6b-q8_0").expect("falta el modelo");
        let engine = Engine::load(&path).unwrap();
        let docs = [
            "fn load_config() reads config.toml",
            "fn paint_button() draws ui",
        ];
        let batch = engine
            .rerank_batch("load configuration", &docs, far_deadline())
            .unwrap();
        for (doc, score) in docs.iter().zip(&batch) {
            let single = engine.rerank("load configuration", doc).unwrap();
            assert!(
                (single - score).abs() < 0.01,
                "lote distinto del individual"
            );
        }
    }
}
