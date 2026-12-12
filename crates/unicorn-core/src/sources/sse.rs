//! Respuestas de chat en streaming (SSE): líneas `data: {json}` con `choices[0].delta.content`.
use serde_json::Value;

/// Lo que trajo el streaming.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Streamed {
    pub text: String,
    /// El servidor dijo que terminó (`[DONE]` o `finish_reason`): si no, está cortada.
    pub finished: bool,
}

/// Junta los pedazos de `body`. Un error a mitad de camino deja la respuesta sin terminar.
pub(crate) fn read_chat(body: &str) -> Streamed {
    let mut out = Streamed::default();
    for line in body.lines() {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if data == "[DONE]" {
            out.finished = true;
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if !v["error"].is_null() {
            out.finished = false;
            break;
        }
        let choice = &v["choices"][0];
        if let Some(piece) = choice["delta"]["content"].as_str() {
            out.text.push_str(piece);
        }
        out.finished |= choice["finish_reason"].is_string();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(content: &str) -> String {
        format!("data: {{\"choices\":[{{\"delta\":{{\"content\":\"{content}\"}}}}]}}\n\n")
    }

    #[test]
    fn it_joins_the_pieces_and_tells_a_cut_answer_apart() {
        let cut = format!(": comentario\n\n{}{}", chunk("ho"), chunk("la"));
        assert_eq!(
            read_chat(&cut),
            Streamed {
                text: "hola".into(),
                finished: false
            }
        );
        assert!(read_chat(&format!("{cut}data: [DONE]\n")).finished);
        let reason = "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n";
        assert!(read_chat(&format!("{cut}{reason}")).finished);
        let failed = "data: {\"error\":{\"message\":\"x\"},\"choices\":[{\"finish_reason\":\"error\"}]}\ndata: [DONE]\n";
        assert!(!read_chat(&format!("{cut}{failed}")).finished);
    }
}
