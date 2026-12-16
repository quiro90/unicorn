use serde_json::json;
use unicorn_core::run::Shell;

use super::agent::{Agent, shell_run};
use super::*;

/// Como [`respond_to`], con el JSON del agente como texto y la respuesta como texto.
fn respond(args: &[String], input: &str, unicorn: &str) -> Option<String> {
    respond_to(args, serde_json::from_str(input).ok().as_ref(), unicorn)
        .ok()
        .map(|(_, out)| out.to_string())
}

fn run(event: &str, agent: &str, input: Value) -> Option<Value> {
    let args = [event.to_owned(), "--agent".into(), agent.into()];
    respond(&args, &input.to_string(), "unicorn").map(|s| serde_json::from_str(&s).unwrap())
}

#[test]
fn without_unicorn_on_the_path_the_rewrite_quotes_the_binary_for_its_shell() {
    let exe = "C:/Users/Ana B/.unicorn/bin/unicorn.exe";
    let args = ["pre-tool".to_owned(), "--agent".into(), "claude".into()];
    let command = |tool: &str| {
        let event = json!({"tool_name": tool, "tool_input": {"command": "rg -n foo src"}});
        let out: Value =
            serde_json::from_str(&respond(&args, &event.to_string(), exe).unwrap()).unwrap();
        out["hookSpecificOutput"]["updatedInput"]["command"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(command("Bash"), format!("\"{exe}\" rg -n foo src"));
    assert_eq!(command("PowerShell"), format!("& \"{exe}\" rg -n foo src"));
}

#[test]
fn reading_a_document_or_archive_goes_to_unicorn() {
    let read = |path: &str| {
        let event = json!({"tool_name": "Read", "tool_input": {"file_path": path}});
        run("pre-tool", "claude", event)
    };
    let reason = |out: Option<Value>| {
        let out = out.expect("se niega");
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        out["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(reason(read("docs/informe.docx")).contains("unicorn cat docs/informe.docx --words"));
    assert!(reason(read("datos.XLSX")).contains("unicorn cat datos.XLSX"));
    assert!(reason(read("backup.tar.gz")).ends_with("unicorn ls backup.tar.gz"));
    for path in ["src/a.rs", "manual.pdf", "foto.png"] {
        assert!(read(path).is_none(), "{path}");
    }
    // Gemini y Qwen no registran su lectura: nada cambia
    let gemini = json!({"tool_name": "read_file", "tool_input": {"file_path": "x.docx"}});
    assert!(run("pre-tool", "gemini", gemini).is_none());
}

fn bash(command: &str) -> Value {
    json!({"hook_event_name": "PreToolUse", "tool_name": "Bash",
           "tool_input": {"command": command, "description": "busca"}})
}

#[test]
fn minimax_and_antigravity_rewrite_only_terminal_reads() {
    let mini = |cmd: &str| {
        run(
            "pre-tool",
            "minimax",
            json!({
                "tool_name":"bash","tool_input":{"command":cmd,"timeout":5000}
            }),
        )
    };
    let anti = |cmd: &str| {
        run(
            "pre-tool",
            "antigravity",
            json!({
                "toolCall":{"name":"run_command","args":{"CommandLine":cmd,"WaitMsBeforeAsync":200}}
            }),
        )
    };
    assert_eq!(
        mini("rg hello").unwrap(),
        json!({"hookSpecificOutput":{
            "hookEventName":"PreToolUse","updatedInput":{"command":"unicorn rg hello","timeout":5000}
        }})
    );
    assert_eq!(
        anti("rg hello").unwrap(),
        json!({"decision":"allow","overwrite":{"CommandLine":"unicorn rg hello"}})
    );
    // sin cambios, MiniMax no recibe nada y Antigravity una decisión neutra: la exige
    let allow = Some(json!({"decision": "allow"}));
    let broken = [
        "pre-tool".to_owned(),
        "--agent".into(),
        "antigravity".into(),
    ];
    let out = respond(&broken, "no es json", "unicorn").map(|s| serde_json::from_str(&s).unwrap());
    assert_eq!(out, allow, "un evento ilegible tampoco debe bloquear");
    for cmd in [
        "unicorn rg hello",
        "echo hello > file",
        "rg hello && cargo build",
    ] {
        assert!(mini(cmd).is_none());
        assert_eq!(anti(cmd), allow);
    }
    for (agent, expected) in [("minimax", None), ("antigravity", allow.clone())] {
        assert_eq!(run("pre-tool", agent, bash("rg hello")), expected);
        assert_eq!(
            run(
                "pre-tool",
                agent,
                json!({"toolCall":{"name":"read_file","args":{"CommandLine":"rg hello"}}})
            ),
            expected
        );
        let start = run("session-start", agent, json!({})).unwrap();
        let path = if agent == "minimax" {
            "/hookSpecificOutput/additionalContext"
        } else {
            "/injectSteps/0/systemMessage/systemMessage"
        };
        assert!(
            start
                .pointer(path)
                .unwrap()
                .as_str()
                .unwrap()
                .starts_with(guide())
        );
    }
}

#[test]
fn a_read_gets_unicorn_in_front_and_keeps_the_rest_of_the_input() {
    let out = run("pre-tool", "claude", bash("rg -n decode src/")).unwrap();
    let specific = &out["hookSpecificOutput"];
    assert_eq!(
        specific["updatedInput"]["command"],
        "unicorn rg -n decode src/"
    );
    assert_eq!(specific["updatedInput"]["description"], "busca");
    // sin decisión: los permisos del agente siguen valiendo
    assert!(specific.get("permissionDecision").is_none(), "{out}");
}

#[test]
fn compound_reads_keep_cd_and_drop_the_limit() {
    let out = run(
        "pre-tool",
        "claude",
        bash("cd src && rg -n decode 2>/dev/null | head -20"),
    )
    .unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        "cd src && unicorn rg -n decode"
    );
    let codex = run("pre-tool", "codex", bash("rg x | head -5")).unwrap();
    assert_eq!(
        codex["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn rg x"
    );
    let input = json!({"tool_name": "run_shell_command",
                       "tool_input": {"command": "grep -rn a . | head"}});
    let gemini = run("pre-tool", "gemini", input).unwrap();
    assert_eq!(
        gemini["hookSpecificOutput"]["tool_input"]["command"],
        "unicorn grep -rn a ."
    );
}

#[test]
fn chains_of_reads_get_unicorn_in_each_part() {
    let out = run(
        "pre-tool",
        "claude",
        bash(r#"cd "/c/my dir" && ls a/ b/; grep -n "^##\|^|" f.md | head -50"#),
    )
    .unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        r#"cd "/c/my dir" && unicorn ls a/ b/; unicorn grep -n "^##\|^|" f.md"#
    );
    assert!(run("pre-tool", "claude", bash("cargo build && rg x")).is_none());
}

#[test]
fn each_agent_gets_its_format() {
    let codex = run("pre-tool", "codex", bash("rg x")).unwrap();
    assert_eq!(codex["hookSpecificOutput"]["permissionDecision"], "allow");
    assert_eq!(
        codex["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn rg x"
    );
    for agent in ["qwen", "qoder", "devin"] {
        let input = json!({"tool_name": "run_shell_command", "tool_input": {"command": "rg x"}});
        let out = run("pre-tool", agent, input).unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["updatedInput"]["command"],
            "unicorn rg x"
        );
    }
    let input =
        json!({"tool_name": "run_shell_command", "tool_input": {"command": "grep -rn a ."}});
    let gemini = run("pre-tool", "gemini", input).unwrap();
    assert_eq!(gemini["hookSpecificOutput"]["hookEventName"], "BeforeTool");
    assert_eq!(
        gemini["hookSpecificOutput"]["tool_input"]["command"],
        "unicorn grep -rn a ."
    );
    let input = json!({"tool_name": "terminal", "tool_input": {"command": "rg x"}});
    let hermes = run("pre-tool", "hermes", input).unwrap();
    assert_eq!(hermes["tool_input"]["command"], "unicorn rg x");
    let input = json!({"tool_name": "exec", "tool_input": {"command": "rg x"}});
    let openclaw = run("pre-tool", "openclaw", input).unwrap();
    assert_eq!(
        openclaw["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn rg x"
    );
}

#[test]
fn what_is_not_a_simple_read_is_left_alone() {
    for command in [
        "rg a | sort",
        "cargo test",
        "unicorn rg a",
        "sed -i 's/a/b/' x",
    ] {
        assert!(
            run("pre-tool", "claude", bash(command)).is_none(),
            "{command}"
        );
    }
    let edit = json!({"tool_name": "Edit", "tool_input": {"file_path": "a.rs"}});
    assert!(run("pre-tool", "claude", edit).is_none());
    let with_cwd = json!({"tool_name": "Edit", "cwd": "/p", "tool_input": {"file_path": "a.rs"}});
    assert_eq!(
        file_tool(&with_cwd),
        Some((PathBuf::from("/p"), PathBuf::from("a.rs"), true))
    );
    assert!(file_tool(&bash("cat a.rs")).is_none());
    let read = json!({"tool_name": "Read", "tool_input": {"file_path": "a.rs"}});
    assert!(run("pre-tool", "claude", read).is_none());
    let read = json!({"tool_name": "Read", "cwd": "/p", "tool_input": {"file_path": "a.rs"}});
    assert!(
        file_tool(&read).is_none(),
        "Read no se anota: el hook cuesta demasiado"
    );
}

#[test]
fn powershell_uses_its_own_names() {
    let ps = |command: &str| json!({"tool_name": "PowerShell", "tool_input": {"command": command}});
    let out = run("pre-tool", "claude", ps("Get-Content src/a.rs")).unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn Get-Content src/a.rs"
    );
    // `ls` de PowerShell es Get-ChildItem: se escribe el cmdlet
    let out = run("pre-tool", "claude", ps("ls src")).unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn Get-ChildItem src"
    );
    assert!(run("pre-tool", "claude", ps("curl https://x.dev")).is_none());
}

#[test]
fn claude_grep_and_glob_are_denied_with_the_unicorn_command() {
    let grep = json!({"tool_name": "Grep",
                      "tool_input": {"pattern": "fn decode", "path": "src", "glob": "*.rs"}});
    let out = run("pre-tool", "claude", grep).unwrap();
    assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
    let reason = out["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(
        reason.contains("unicorn rg -n 'fn decode' -g '*.rs' src (add --words"),
        "{reason}"
    );
    assert!(!reason.contains("\"...\""), "{reason}");
    let glob = json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*.rs"}});
    let reason =
        run("pre-tool", "claude", glob).unwrap()["hookSpecificOutput"]["permissionDecisionReason"]
            .clone();
    assert!(
        reason
            .as_str()
            .unwrap()
            .ends_with("unicorn rg --files -g '**/*.rs'"),
        "{reason}"
    );
    // `Grep` es de Claude Code: en Qoder y Devin los campos no están confirmados
    let grep = json!({"tool_name": "Grep", "tool_input": {"pattern": "x"}});
    assert!(run("pre-tool", "qwen", grep.clone()).is_none());
    assert!(run("pre-tool", "qoder", grep).is_none());
}

#[test]
fn gemini_and_qwen_search_tools_are_denied_with_the_unicorn_command() {
    let gemini = |input: Value| {
        run("pre-tool", "gemini", input).unwrap()["reason"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let qwen = |input: Value| {
        let out = run("pre-tool", "qwen", input).unwrap();
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        out["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let glob = json!({"tool_name": "glob", "tool_input": {"pattern": "**/*.rs"}});
    assert!(gemini(glob.clone()).ends_with("unicorn rg --files -g '**/*.rs'"));
    assert!(qwen(glob).ends_with("unicorn rg --files -g '**/*.rs'"));
    for name in ["grep_search", "search_file_content"] {
        let grep = json!({"tool_name": name, "tool_input":
            {"pattern": "decode", "dir_path": "src", "include_pattern": "*.rs"}});
        assert!(gemini(grep).contains("unicorn rg -n decode -g '*.rs' src (add --words"));
    }
    let grep = json!({"tool_name": "grep_search",
                      "tool_input": {"pattern": "decode", "path": "src"}});
    assert!(qwen(grep).contains("unicorn rg -n decode src (add --words"));
    let list = json!({"tool_name": "list_directory", "tool_input": {"dir_path": "src"}});
    assert!(gemini(list).ends_with("unicorn ls src"));
    let list = json!({"tool_name": "list_directory", "tool_input": {"path": "src"}});
    assert!(qwen(list).ends_with("unicorn ls src"));
    // la lectura nativa no se niega: los agentes la exigen antes de editar
    for agent in ["gemini", "qwen"] {
        let read = json!({"tool_name": "read_file", "tool_input": {"file_path": "a.rs"}});
        assert!(run("pre-tool", agent, read).is_none());
    }
    // sin patrón, nada
    let empty = json!({"tool_name": "grep_search", "tool_input": {"path": "src"}});
    assert!(run("pre-tool", "qwen", empty).is_none());
}

#[test]
fn native_web_tools_are_denied_with_unicorn_web() {
    let reason = |agent: &str, input: Value, field: &str| -> String {
        let out = run("pre-tool", agent, input).unwrap();
        let at = if agent == "gemini" {
            &out[field]
        } else {
            &out["hookSpecificOutput"][field]
        };
        at.as_str().unwrap().to_owned()
    };
    let search = json!({"tool_name": "WebSearch", "tool_input": {"query": "rust 1.90 release"}});
    assert!(
        reason("claude", search.clone(), "permissionDecisionReason")
            .ends_with("unicorn web 'rust 1.90 release'")
    );
    let out = run("pre-tool", "claude", search).unwrap();
    assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
    let fetch = json!({"tool_name": "WebFetch",
        "tool_input": {"url": "https://tokio.rs/blog", "prompt": "latest version"}});
    assert!(
        reason("claude", fetch, "permissionDecisionReason")
            .ends_with("unicorn web https://tokio.rs/blog 'latest version'")
    );
    // Gemini: su formato y la URL sacada del pedido
    let search = json!({"tool_name": "google_web_search", "tool_input": {"query": "who won"}});
    let out = run("pre-tool", "gemini", search).unwrap();
    assert_eq!(out["decision"], "deny");
    let fetch = json!({"tool_name": "web_fetch",
        "tool_input": {"prompt": "Summarize https://a.dev/x, focus on limits"}});
    assert!(
        reason("gemini", fetch, "reason")
            .ends_with("unicorn web https://a.dev/x 'Summarize focus on limits'")
    );
    // Qwen: sus nombres, los campos de Claude
    let search = json!({"tool_name": "web_search", "tool_input": {"query": "rust async"}});
    assert!(
        reason("qwen", search, "permissionDecisionReason").ends_with("unicorn web 'rust async'")
    );
    let fetch = json!({"tool_name": "web_fetch",
        "tool_input": {"url": "https://a.dev", "prompt": "limits"}});
    assert!(
        reason("qwen", fetch, "permissionDecisionReason")
            .ends_with("unicorn web https://a.dev limits")
    );
    // los agentes sin formato confirmado no se tocan
    let search = json!({"tool_name": "WebSearch", "tool_input": {"query": "x"}});
    assert!(run("pre-tool", "qoder", search.clone()).is_none());
    assert!(run("pre-tool", "codex", search).is_none());
    // sin consulta o sin URL, nada
    let empty = json!({"tool_name": "WebSearch", "tool_input": {}});
    assert!(run("pre-tool", "claude", empty).is_none());
    let no_url = json!({"tool_name": "web_fetch", "tool_input": {"prompt": "no link"}});
    assert!(run("pre-tool", "gemini", no_url).is_none());
}

#[test]
fn post_tool_reads_the_full_output_the_agent_saved() {
    let dir = std::env::temp_dir().join(format!("unicorn-hook-full-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("b1.txt");
    std::fs::write(&saved, "all\nof\nit\n").unwrap();
    let event = |path: &Path| {
        json!({"tool_name": "Bash", "cwd": "/p", "tool_input": {"command": "ls -R"},
               "tool_response": {"stdout": "all\n", "stderr": "", "interrupted": false,
                                 "isImage": false, "persistedOutputPath": path,
                                 "persistedOutputSize": 11}})
    };
    let ran = shell_run(Agent::Claude, &event(&saved)).unwrap();
    assert_eq!(ran.output, "all\nof\nit\n");
    assert_eq!(ran.full.as_deref(), Some(saved.as_path()));
    // la respuesta achicada entra entera: sin los campos de salida guardada
    let answer = Agent::Claude.render(ran.replaced_by("short")).unwrap();
    let out = &answer["hookSpecificOutput"]["updatedToolOutput"];
    assert_eq!(out["stdout"], "short");
    assert!(out.get("persistedOutputPath").is_none() && out.get("isImage").is_some());
    // si el archivo no está, la vista previa como antes
    let ran = shell_run(Agent::Claude, &event(&dir.join("gone.txt"))).unwrap();
    assert_eq!((ran.output.as_str(), ran.full), ("all\n", None));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn post_tool_reads_only_finished_shell_runs() {
    let claude = |response: Value| {
        json!({"tool_name": "Bash", "cwd": "/p", "transcript_path": "/t.jsonl",
               "tool_input": {"command": "ls -R"}, "tool_response": response})
    };
    let ran = shell_run(
        Agent::Claude,
        &claude(json!({"stdout": "a\n", "stderr": ""})),
    )
    .unwrap();
    assert_eq!(
        (ran.command.as_str(), ran.output.as_str()),
        ("ls -R", "a\n")
    );
    assert_eq!(ran.transcript, Some(PathBuf::from("/t.jsonl")));
    // interrumpido o fallido (la respuesta es el texto del error): no se toca
    assert!(
        shell_run(
            Agent::Claude,
            &claude(json!({"stdout": "a", "interrupted": true}))
        )
        .is_none()
    );
    assert!(shell_run(Agent::Claude, &claude(json!("Exit code 1"))).is_none());
    let copilot = |kind: &str| {
        json!({"cwd": "/p", "toolName": "powershell", "toolArgs": {"command": "dir"},
               "toolResult": {"resultType": kind, "textResultForLlm": "x"}})
    };
    assert_eq!(
        shell_run(Agent::Copilot, &copilot("success"))
            .unwrap()
            .command,
        "dir"
    );
    assert!(shell_run(Agent::Copilot, &copilot("failure")).is_none());
    // los agentes que no reemplazan la salida no se leen
    for agent in [Agent::Codex, Agent::Qwen, Agent::Gemini, Agent::ClaudeLike] {
        assert!(shell_run(agent, &claude(json!({"stdout": "a"}))).is_none());
    }
    // Copilot solo tiene `post-tool`
    assert!(run("pre-tool", "copilot", bash("rg x")).is_none());
}

/// Pi: la extensión manda la forma de Claude Code con los nombres de herramienta de Pi.
#[test]
fn pi_uses_its_own_tool_names() {
    let shell = |tool: &str, command: &str| json!({"tool_name": tool, "cwd": "/p", "tool_input": {"command": command, "timeout": 30}});
    let out = run("pre-tool", "pi", shell("bash", "rg -n x | head -5")).unwrap();
    let updated = &out["hookSpecificOutput"]["updatedInput"];
    assert_eq!(updated["command"], "unicorn rg -n x");
    assert_eq!(updated["timeout"], 30);
    // su `bash` es bash también en Windows: `ls` y `cat` se envuelven
    let out = run("pre-tool", "pi", shell("bash", "cat a.rs")).unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn cat a.rs"
    );
    assert!(run("pre-tool", "pi", shell("powershell", "Get-Content a.rs")).is_some());
    let grep = json!({"tool_name": "grep", "tool_input": {"pattern": "decode", "glob": "*.rs"}});
    let out = run("pre-tool", "pi", grep).unwrap();
    assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
    let reason = out["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(
        reason.contains("unicorn rg -n decode -g '*.rs'"),
        "{reason}"
    );
    let find = json!({"tool_name": "find", "tool_input": {"pattern": "**/*.md", "path": "docs"}});
    assert!(
        run("pre-tool", "pi", find).unwrap()["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .ends_with("unicorn rg --files -g '**/*.md' docs")
    );
    let ls = json!({"tool_name": "ls", "tool_input": {"path": "src"}});
    assert!(
        run("pre-tool", "pi", ls).unwrap()["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .ends_with("unicorn ls src")
    );
    // la lectura nativa no se toca
    let read = json!({"tool_name": "read", "tool_input": {"path": "a.docx"}});
    assert!(run("pre-tool", "pi", read).is_none());

    // post-tool: la salida que Pi cortó se lee completa de su archivo
    let dir = std::env::temp_dir().join(format!("unicorn-hook-pi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("pi-bash.log");
    std::fs::write(&saved, "all\nof\nit\n").unwrap();
    let event = json!({"tool_name": "bash", "cwd": "/p", "tool_input": {"command": "ls -R"},
                       "tool_response": {"stdout": "it\n", "persistedOutputPath": saved}});
    let ran = shell_run(Agent::Pi, &event).unwrap();
    assert_eq!(ran.output, "all\nof\nit\n");
    let answer = Agent::Pi.render(ran.replaced_by("short")).unwrap();
    assert_eq!(
        answer["hookSpecificOutput"]["updatedToolOutput"]["stdout"],
        "short"
    );
    let claude_name = json!({"tool_name": "Bash", "cwd": "/p", "tool_input": {"command": "ls"},
                             "tool_response": {"stdout": "a\n"}});
    assert!(shell_run(Agent::Pi, &claude_name).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// El evento de un hook de shell de Hermes (`agent/shell_hooks.py`).
fn hermes(tool: &str, input: Value) -> Value {
    json!({"hook_event_name": "pre_tool_call", "tool_name": tool, "tool_input": input,
           "session_id": "s1", "cwd": "/p", "profile": "default", "extra": {}})
}

#[test]
fn hermes_rewrites_terminal_with_modify() {
    let out = run(
        "pre-tool",
        "hermes",
        hermes("terminal", json!({"command": "rg -n x src", "timeout": 60})),
    )
    .unwrap();
    assert_eq!(out["decision"], "modify");
    assert_eq!(out["tool_input"]["command"], "unicorn rg -n x src");
    assert_eq!(out["tool_input"]["timeout"], 60);
    // su terminal es bash también en Windows (Git Bash)
    assert_eq!(Agent::Hermes.shell("terminal"), Some(Shell::Posix));
}

#[test]
fn hermes_blocks_native_search_with_unicorn_command() {
    let reason = |tool: &str, input: Value| {
        let out = run("pre-tool", "hermes", hermes(tool, input)).expect("se niega");
        assert_eq!(out["decision"], "block");
        out["reason"].as_str().unwrap().to_owned()
    };
    assert!(
        reason(
            "search_files",
            json!({"pattern": "fn x", "path": "src", "file_glob": "*.rs"})
        )
        .contains("unicorn rg -n 'fn x' -g '*.rs' src")
    );
    assert!(
        reason(
            "search_files",
            json!({"pattern": "*.md", "target": "name", "path": "docs"})
        )
        .ends_with("unicorn rg --files -g '*.md' docs")
    );
    assert!(
        reason("web_search", json!({"query": "rust 2026"})).ends_with("unicorn web 'rust 2026'")
    );
    assert!(
        reason(
            "web_extract",
            json!({"urls": ["https://a.dev", "https://b.dev/x"]})
        )
        .ends_with("unicorn web https://a.dev ; unicorn web https://b.dev/x")
    );
    // la lectura nativa no se toca
    assert!(
        run(
            "pre-tool",
            "hermes",
            hermes("read_file", json!({"path": "a.rs"}))
        )
        .is_none()
    );
}

#[test]
fn hermes_session_context_only_on_first_turn() {
    let turn = |first: bool| {
        json!({"hook_event_name": "pre_llm_call", "session_id": "s1", "cwd": "/p",
               "extra": {"is_first_turn": first}})
    };
    let out = run("session-start", "hermes", turn(true)).unwrap();
    assert!(out["context"].as_str().unwrap().starts_with("Tools: "));
    let args = [
        "session-start".to_owned(),
        "--agent".into(),
        "hermes".into(),
    ];
    assert_eq!(
        respond_to(&args, Some(&turn(false)), "unicorn").unwrap_err(),
        Pass::NotFirstTurn
    );
    assert_eq!(
        respond_to(&args, Some(&json!({})), "unicorn").unwrap_err(),
        Pass::NotFirstTurn
    );
    // Hermes no deja reemplazar la salida desde un hook de shell
    let replace = Answer::Replace {
        response: json!({}),
        text: "x".into(),
    };
    assert!(Agent::Hermes.render(replace).is_none());
}

#[test]
fn openclaw_uses_its_own_tool_names() {
    let exec = |input: Value| json!({"tool_name": "exec", "cwd": "/p", "tool_input": input});
    let out = run(
        "pre-tool",
        "openclaw",
        exec(json!({"command": "rg x", "workdir": "/p"})),
    )
    .unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["updatedInput"]["command"],
        "unicorn rg x"
    );
    assert_eq!(out["hookSpecificOutput"]["updatedInput"]["workdir"], "/p");
    let deny = |tool: &str, input: Value| {
        let out = run(
            "pre-tool",
            "openclaw",
            json!({"tool_name": tool, "tool_input": input}),
        )
        .expect("se niega");
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        out["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(deny("grep", json!({"pattern": "x", "path": "src"})).contains("unicorn rg -n x src"));
    assert!(deny("find", json!({"pattern": "*.rs"})).ends_with("unicorn rg --files -g '*.rs'"));
    assert!(deny("ls", json!({"path": "src"})).ends_with("unicorn ls src"));
    assert!(deny("web_search", json!({"query": "x y"})).ends_with("unicorn web 'x y'"));
    assert!(
        deny("web_fetch", json!({"url": "https://a.dev"})).ends_with("unicorn web https://a.dev")
    );
    let read = json!({"tool_name": "read", "tool_input": {"path": "a.rs"}});
    assert!(run("pre-tool", "openclaw", read).is_none());
}

#[test]
fn remote_exec_is_not_rewritten() {
    let args = ["pre-tool".to_owned(), "--agent".into(), "openclaw".into()];
    let reason = |input: Value| {
        let event = json!({"tool_name": "exec", "tool_input": input});
        respond_to(&args, Some(&event), "unicorn").unwrap_err()
    };
    for input in [
        json!({"command": "rg x", "host": "sandbox"}),
        json!({"command": "rg x", "host": "node"}),
        json!({"command": "rg x", "node": "mac-mini"}),
    ] {
        assert_eq!(reason(input.clone()), Pass::RunsElsewhere, "{input}");
    }
    for host in ["auto", "gateway"] {
        let event = json!({"tool_name": "exec", "tool_input": {"command": "rg x", "host": host}});
        assert!(respond_to(&args, Some(&event), "unicorn").is_ok(), "{host}");
    }
}

#[test]
fn session_start_brings_the_guide() {
    let out = run("session-start", "codex", json!({"source": "startup"})).unwrap();
    let context = out["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(context.starts_with("Tools: "));
    assert_eq!(out["hookSpecificOutput"]["hookEventName"], "SessionStart");
}

#[test]
fn each_silence_has_its_reason() {
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let claude = args(&["pre-tool", "--agent", "claude"]);
    let reason = |args: &[String], event: Option<Value>| {
        respond_to(args, event.as_ref(), "unicorn").unwrap_err()
    };
    assert_eq!(reason(&args(&[]), None), Pass::UnknownHook);
    assert_eq!(
        reason(&args(&["pre-tool", "--agent", "cursor"]), None),
        Pass::UnknownAgent
    );
    assert_eq!(
        reason(&args(&["other", "--agent", "claude"]), None),
        Pass::UnknownHook
    );
    assert_eq!(reason(&claude, None), Pass::NoEvent);
    assert_eq!(reason(&claude, Some(json!({}))), Pass::NoToolName);
    assert_eq!(
        reason(&claude, Some(json!({"tool_name": "Bash"}))),
        Pass::NoToolInput
    );
    let tool = |name: &str, input: Value| Some(json!({"tool_name": name, "tool_input": input}));
    assert_eq!(reason(&claude, tool("Edit", json!({}))), Pass::NotShell);
    assert_eq!(reason(&claude, tool("Bash", json!({}))), Pass::NoCommand);
    assert_eq!(
        reason(&claude, tool("Bash", json!({"command": "cargo test"}))),
        Pass::NotRewritten
    );
    assert_eq!(
        reason(
            &args(&["pre-tool", "--agent", "copilot"]),
            tool("bash", json!({"command": "rg x"}))
        ),
        Pass::Unsupported
    );
}

#[test]
fn answers_are_named_by_kind() {
    let kind = |hook: &str, agent: &str, event: Value| {
        let args = [hook.to_owned(), "--agent".into(), agent.into()];
        respond_to(&args, Some(&event), "unicorn").unwrap().0
    };
    let grep = json!({"tool_name": "Grep", "tool_input": {"pattern": "x"}});
    assert_eq!(kind("pre-tool", "claude", grep), "deny");
    assert_eq!(
        kind(
            "pre-tool",
            "gemini",
            json!({"tool_name": "glob",
        "tool_input": {"pattern": "*.rs"}})
        ),
        "deny"
    );
    assert_eq!(kind("pre-tool", "claude", bash("rg x")), "rewrite");
    assert_eq!(kind("session-start", "claude", json!({})), "context");
    let replace = Answer::Replace {
        response: json!({}),
        text: "x".into(),
    };
    assert_eq!(replace.kind(), "replace");
    // la misma respuesta, sin formato para quien no la admite
    assert!(Agent::Codex.render(replace).is_none());
}

#[test]
fn anything_unexpected_says_nothing() {
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let input = bash("rg x").to_string();
    assert!(respond(&args(&["pre-tool", "--agent", "cursor"]), &input, "unicorn").is_none());
    assert!(respond(&args(&["pre-tool"]), &input, "unicorn").is_none());
    assert!(respond(&args(&["other", "--agent", "claude"]), &input, "unicorn").is_none());
    assert!(respond(&args(&[]), &input, "unicorn").is_none());
    assert!(
        respond(
            &args(&["pre-tool", "--agent", "claude"]),
            "{no json",
            "unicorn"
        )
        .is_none()
    );
    let no_command = json!({"tool_name": "Bash", "tool_input": {}}).to_string();
    assert!(
        respond(
            &args(&["pre-tool", "--agent", "claude"]),
            &no_command,
            "unicorn"
        )
        .is_none()
    );
}

/// Lo que el Manager escribe en cada cliente (`unicorn hook <evento> --agent <nombre>`) lo tiene
/// que entender este binario: un nombre o un evento desconocido deja el hook mudo, sin error
/// visible. Los eventos son los que atienden `main` (`post-tool`) y `respond_to`.
#[test]
fn the_manager_writes_only_known_agents_and_events() {
    const CLIENTS: &str = include_str!("../../../../installer/backend/clients.go");
    const HOOKS: &str = include_str!("../../../../installer/backend/hooks.go");
    const PI: &str = include_str!("../../../../installer/backend/pi_extension.ts");
    const OPENCLAW: &str = include_str!("../../../../installer/backend/openclaw_plugin.ts");
    const EVENTS: [&str; 3] = ["pre-tool", "post-tool", "session-start"];
    let found = |source: &str, pattern: &str| -> Vec<String> {
        let re = regex::Regex::new(pattern).unwrap();
        let names: Vec<String> = re.captures_iter(source).map(|c| c[1].to_owned()).collect();
        // un cambio de formato en el Manager no puede dejar pasar el test sin comprobar nada
        assert!(!names.is_empty(), "{pattern} no encuentra nada");
        names
    };
    for agent in found(CLIENTS, r#"agent:\s*"([^"]+)""#) {
        assert!(Agent::parse(&agent).is_some(), "--agent {agent}");
    }
    let events = found(HOOKS, r#"arg:\s*"([^"]+)""#)
        .into_iter()
        .chain(found(PI, r#"ask\(\s*"([^"]+)""#))
        .chain(found(OPENCLAW, r#"ask\(\s*"([^"]+)""#));
    for event in events {
        assert!(EVENTS.contains(&event.as_str()), "evento {event}");
    }
    for script in [PI, OPENCLAW] {
        for agent in found(script, r#""--agent",\s*"([^"]+)""#) {
            assert!(Agent::parse(&agent).is_some(), "--agent {agent}");
        }
    }
}
