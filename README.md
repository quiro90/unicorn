# Unicorn

English | [Español](README.ES.md)

🦄 **Less tokens. More context. A little magic.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) is a **search, context, and memory engine for AI agents**. It gives the agent what matters from **your code**, **the web** and **what was already discussed**, so it spends fewer tokens and fewer turns finding it.

- **The usual tools, ranked:** the agent uses `rg`, `find` or `cat` with the same flags. Unicorn runs the real tool and puts the most relevant results first, with the code and definitions that help explain them.
- **Documents and archives:** it reads Word, Excel, PowerPoint and LibreOffice files as Markdown, and `.zip`, `.7z` and `.tar.gz` as folders, with nothing extracted.
- **Web:** it searches with its own engine and returns only the passages that answer, in their original wording. It can add the answer of a smart API if you set up your key.
- **File memory:** it learns which files change or are used together and suggests which ones to check.
- **Session memory (optional):** it turns the conversations with your agents into notes. With `unicorn recall "topic"`, the agent recovers decisions, proposals and open items.

> **Experimental (v0.5.18).** The integration may behave differently depending on the client and its version. Verified on Windows. CI builds and tests on Linux and macOS, but it has not been tried on everyday machines.

A real example, shortened:

```
$ unicorn rg robots crates/unicorn-core/src/sources --words "robots txt cache hours"
-- high relevance (13 of 47 matches in 7 files):
[1] crates/unicorn-core/src/sources/net.rs:35-38 ROBOTS
35:/// Fuente de las entradas de `robots.txt` en la caché.
36:const ROBOTS: &str = "robots.txt";
37-const ROBOTS_TTL: Duration = Duration::from_secs(24 * 3600);
38-const ROBOTS_MAX_BYTES: usize = 512 * 1024;
[2] crates/unicorn-core/src/sources/net.rs:516-533 SourceClient::robots
…
```

## Install

1. Download the package for your system from [GitHub Releases](https://github.com/quiro90/unicorn/releases) and check it against `SHA256SUMS.txt`. `darwin` is macOS, `amd64` is x64 and `arm64` includes Apple Silicon.
2. Close the agents you want to configure, then open `unicorn-manager`. The wizard asks for language, agents, optional web services and shortcuts.
3. Open a new terminal and check the install with `unicorn admin status`.

Everything is installed for your user only, in `~/.unicorn`, without admin rights. The Manager downloads two embedding models (~318 MB), adds `unicorn` to the PATH, and sets up the skill and the hook of each agent you choose. It is also where you change settings, view statistics, manage the memories, update and uninstall. [Manager guide (Spanish)](.litespec/docs/instalador.md)

### Agents

| Integration | Agents |
|---|---|
| **Skill and hook:** Unicorn adapts searches and reads by itself | Claude Code, Codex, Gemini CLI, Qwen Code, Qoder CLI, Antigravity, MiniMax Code, Devin Local, Pi, Hermes Agent, OpenClaw |
| **Skill and partial hook:** it only ranks the output of commands that already ran | GitHub Copilot CLI |
| **Skill only:** if the agent does not use Unicorn on its own, ask it to read the skill at the start | Cursor, OpenCode, Cline, DAEX, Zed |

Some ask you to approve the hook or restart; the Manager tells you when it finishes. [What the hook does and how to install it by hand (Spanish)](.litespec/docs/hook.md)

## Usage

The agent normally runs the commands. You can use them too:

```
unicorn <the usual command> ... [--words "..."] [--weight "..."]
```

| To | Commands |
|---|---|
| Search | `rg`, `grep`, `git grep`, `Select-String`, `findstr` |
| List files | `find`, `fd`, `ls`, `tree`, `Get-ChildItem` |
| Read | `cat`, `head`, `tail`, `sed`, `Get-Content`; `FILE:A-B` (a range) and `FILE#name` (a definition) |
| Web | `web "question"`, `web URL "question"`, `curl`, `wget`, `Invoke-WebRequest` |
| Resume a topic | `recall "topic"`, with `--since 3d`, `--until` and `--project PATH` |
| View usage | `stats` |

```
unicorn rg decode src/ --words "video frame decoder"    # the pattern finds; the words rank
unicorn rg --words "page bytes default"                 # words alone: Unicorn builds the search
unicorn cat src/layer.rs#set_opacity                    # one definition by name
unicorn cat report.docx --words "2026 budget"           # the parts of the document that answer
unicorn web "serde rename field on derive"              # the best pages, summarized
unicorn recall "search ranking"                         # what was already decided on the topic
```

- **`--words`** says what you are looking for. It adds synonyms and ranks by relevance; unrelated files may be left out, with a note of how many.
- **`--weight`** gives more weight to a folder or a word, without excluding anything.
- **The size adapts:** output grows with the original, up to a ceiling of 5,000 tokens. Small searches are only reordered.
- **What is not a read** (`sed -i`, `find -delete`, `curl -d`) runs in the real tool, unchanged.

Full details, in Spanish: [commands and output](.litespec/docs/cli.md) · [web](.litespec/docs/fuentes.md) · [memories](.litespec/docs/memoria.md)

## AI models

| Feature | What it uses | Where it runs | On install |
|---|---|---|---|
| Search, reading and file memory | Lexical ranking and Blink embeddings, no LLM | Your machine | On |
| Session memory | Gemma 4 with `llama-server` (~5.1 or ~6.5 GB, depending on the model) | Your machine, in the background | Off |
| Cloud Sessions | Free APIs from Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter and NVIDIA | Each provider | Off |
| Web answers | Brave Answers, Gemini, Perplexity, OpenAI or Grok, with your key | Each provider | Off |

`recall` searches notes that are already saved: it does not run any LLM.

## Privacy and security

- **Your code and your memories stay on your machine.** The exception is Cloud Sessions: if you turn it on, it sends fragments of your conversations to the providers you choose. Use accounts without billing, since a paid one could be charged.
- **Unicorn does not hide sensitive files.** If the agent searches or reads a `.env`, a key or a certificate, it sees it as it is. To keep them out while exploring, add them to `[search] exclude`; if the agent asks for them by name, they are still shown. To prevent that, use the agent's permissions.
- **Session memory masks the secrets it recognizes** (passwords, keys, cards) before passing the text to a model, local or in the cloud. It may not catch all of them.
- **When it goes online:** in the web commands, with the APIs you turn on, and when the Manager checks for new versions or downloads models and programs.
- **Web commands** send only the query, block internal addresses and respect `robots.txt` when reading pages.
- **API keys** are kept in the system secure store, never in a file.
- **Permissions are your agent's:** Unicorn does not add its own. In Codex, the hook approves the simple reads it adapts, because Codex requires it in order to change them.
- **Statistics are local** and hold only numbers. `UNICORN_STATS=0` turns them off.

## Configuration

Almost everything can be changed in **Advanced**, in the Manager. You can also edit `~/.unicorn/unicorn.toml`, or `.unicorn/unicorn.toml` for a single project. Everything is optional:

```toml
[output]
max_tokens = 5000        # safety ceiling of any output
[search]
exclude = ["*.min.js", ".git/", ".unicorn/", "dist/"]   # hidden while exploring
[recall]
points = 16              # main points
extracts = 8             # secondary topics
[semantic]
idle_minutes = 2         # how long the models stay in memory (user file only)
```

Your own `exclude` list replaces the default one. [All the settings (Spanish)](.litespec/docs/cli.md#unicorntoml-config-tipos-en-modrs-capas-en-layerrs-rangos-y-catálogo-en-catalogrs)

## Build from source

You need Rust 1.85+, Go 1.26+ and Node.js 24+. On Linux, also `libgtk-4-dev` and `libwebkitgtk-6.0-dev`.

```
./unicorn_build.ps1          # Windows: unicorn and the Manager, into out/
./unicorn_build.sh           # Linux and macOS
./unicorn_build.sh --test    # checks before building
./unicorn_build.sh --help    # every option
```

If Windows does not let you run scripts: `powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1`.

| Path | Contents |
|---|---|
| `crates/unicorn-core` | Engine: search, web and memories |
| `crates/unicorn-cli` | The `unicorn` command and the hook |
| `installer/backend/` | Unicorn Manager (Go and Wails 3) |
| `installer/frontend/` | Unicorn Manager UI (Svelte and TypeScript) |
| `skills/unicorn/SKILL.md` | The guide agents read |
| `.litespec/` | [Documentation](.litespec/docs/index.md) and specs (Spanish) |

[Changelog](CHANGELOG.md) · [How to publish a release (Spanish)](.litespec/docs/instalador.md#publicar-una-versión)

## License

[MIT](LICENSE).

## Support the project

Consider donating if you find it useful:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
