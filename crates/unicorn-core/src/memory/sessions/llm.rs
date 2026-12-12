//! Cliente de chat compatible con OpenAI (`/v1/chat/completions`) para `llama-server`. La
//! respuesta es Markdown libre: sin esquema ni gramática, porque con un modelo chico las reglas
//! estrictas costaban calidad y tiempo (paso 00).
use std::io::Read;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// Tope del cuerpo de una respuesta.
const MAX_BODY: u64 = 4 << 20;

/// Cómo hablar con el modelo.
pub struct Chat {
    /// `http://127.0.0.1:8080`, sin `/v1`.
    base: String,
    model: String,
    /// Tokens de salida como máximo.
    max_tokens: usize,
    agent: ureq::Agent,
}

/// Una respuesta, con lo que costó.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub content: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    /// Tokens por segundo leyendo la entrada y escribiendo, si el servidor los informa
    /// (`timings` de `llama-server`).
    pub prompt_per_second: Option<f64>,
    pub predicted_per_second: Option<f64>,
    pub elapsed: Duration,
}

impl Chat {
    pub fn new(base: &str, model: &str, max_tokens: usize, timeout: Duration) -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .timeout_global(Some(timeout))
            .build()
            .into();
        Self {
            base: base.trim_end_matches('/').to_owned(),
            model: model.to_owned(),
            max_tokens,
            agent,
        }
    }

    /// Un pedido con instrucciones y mensaje.
    pub fn ask(&self, system: &str, user: &str) -> Result<Reply> {
        let mut body = chat_body(&self.model, system, user, self.max_tokens);
        body["chat_template_kwargs"] = json!({"enable_thinking": false});
        let url = format!("{}/v1/chat/completions", self.base);
        let started = Instant::now();
        let response = self
            .agent
            .post(&url)
            .header("content-type", "application/json")
            .send(body.to_string())
            .with_context(|| format!("POST {url}"))?;
        let status = response.status().as_u16();
        let mut text = String::new();
        response
            .into_body()
            .into_reader()
            .take(MAX_BODY)
            .read_to_string(&mut text)?;
        if status != 200 {
            bail!(
                "HTTP {status}: {}",
                text.chars().take(300).collect::<String>()
            );
        }
        let mut reply = parse_reply(&text)?;
        reply.elapsed = started.elapsed();
        Ok(reply)
    }
}

/// Lo común de un pedido de extracción, local o cloud; cada uno le agrega lo suyo.
pub(super) fn chat_body(model: &str, system: &str, user: &str, max_tokens: usize) -> Value {
    json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        // extraer no es crear: poca temperatura, como recomiendan los modelos chicos
        "temperature": 0.1,
        "max_tokens": max_tokens,
    })
}

fn parse_reply(text: &str) -> Result<Reply> {
    let v: Value = serde_json::from_str(text).context("reply is not JSON")?;
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .context("reply has no text")?
        .to_owned();
    let num = |p: &str| v.pointer(p).and_then(Value::as_u64).unwrap_or(0);
    let rate = |p: &str| v.pointer(p).and_then(Value::as_f64);
    Ok(Reply {
        content,
        prompt_tokens: num("/usage/prompt_tokens"),
        completion_tokens: num("/usage/completion_tokens"),
        prompt_per_second: rate("/timings/prompt_per_second"),
        predicted_per_second: rate("/timings/predicted_per_second"),
        elapsed: Duration::ZERO,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// Servidor en 127.0.0.1 que responde `replies` en orden (con 200), una por conexión;
    /// devuelve la URL base y los cuerpos recibidos.
    pub(crate) fn fake_server(replies: Vec<String>) -> (String, Arc<Mutex<Vec<String>>>) {
        fake_server_status(replies.into_iter().map(|r| (200, r)).collect())
    }

    /// Como [`fake_server`], con el estado HTTP de cada respuesta.
    pub(crate) fn fake_server_status(
        replies: Vec<(u16, String)>,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for (status, reply) in replies {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                log.lock().unwrap().push(String::from_utf8(body).unwrap());
                let response = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                    reply.len()
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        (base, seen)
    }

    /// Cuerpo de respuesta de chat con `content`.
    pub(crate) fn completion(content: &str) -> String {
        json!({
            "choices": [{"message": {"content": content}}],
            "usage": {"prompt_tokens": 120, "completion_tokens": 30},
            "timings": {"prompt_per_second": 400.0, "predicted_per_second": 25.0}
        })
        .to_string()
    }

    #[test]
    fn the_reply_and_its_costs_are_read_without_a_schema() {
        let (base, seen) = fake_server(vec![completion("# Tema\n- Se decidió X.")]);
        let chat = Chat::new(&base, "local", 512, Duration::from_secs(10));
        let reply = chat.ask("sys", "user").unwrap();
        assert_eq!(reply.content, "# Tema\n- Se decidió X.");
        assert_eq!(reply.prompt_tokens, 120);
        assert_eq!(reply.predicted_per_second, Some(25.0));
        let sent: Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        assert!(sent.get("response_format").is_none());
        assert_eq!(sent["chat_template_kwargs"]["enable_thinking"], false);
    }
}
