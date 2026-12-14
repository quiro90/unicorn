# Unicorn

English | [Español](README.ES.md)

🦄 **Less tokens. More context. A little magic.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) is a **search, context, and memory engine for AI agents**. It gives the agent what matters from three places, **your code**, **the web** and **what was already discussed**, within a token budget, so it spends fewer tokens and fewer turns finding it.

Agents explore a project with familiar tools such as `rg`, `find`, and `cat`. Unicorn ranks the results and returns the code and definitions that help explain them, within a token budget. On the web, it finds sources and selects the passages that answer the question.

Unicorn keeps two local memories for each project. **File memory** learns which files change together or are used together and suggests other files to check. Optional **session memory** turns conversations from your coding agents (Claude Code, Codex, Gemini CLI, Qwen Code, Qoder, GitHub Copilot CLI, Cursor, Antigravity, OpenCode, MiniMax Code, Pi, Cline, Hermes Agent, OpenClaw, VS Code Copilot Chat, DAEX and Zed) into notes by topic. With `unicorn recall "topic"`, an agent can pick up decisions, proposals, and open items when it resumes work.

- **The usual tools, ranked:** Unicorn runs the real tool with your arguments (no shell), then ranks its output with BM25F, symbols (tree-sitter for 68 languages, from C, Python and TypeScript to Pascal, F#, Visual Basic and Fortran, plus a universal heuristic for any other code), a definition bonus and term proximity. If the tool is not installed, a built-in engine answers the same way.
- **Stages within a budget:** `-- high relevance` with the best hits and their code, `-- low relevance` with the rest in the tool's own format, sized to the original output, `-- omitted N files` for what shares nothing with `--words`, and in code, `-- related:` with the definitions the shown code calls. When file memory finds a relevant relationship, `-- often used with:` suggests other files to check.
- **`--words` and `--weight`:** the only additions. They say what you are looking for, so Unicorn can rank; with `--words` alone Unicorn builds the search itself.
- **Documents and archives:** `.docx`, `.xlsx` and `.pptx` (and LibreOffice's `.odt`, `.ods`, `.odp`) are read and searched as Markdown; `.zip`, `.7z` and `.tar.gz` work like folders (`unicorn cat backup.zip/src/a.rs`), read in memory with nothing extracted.
- **Web:** `unicorn web "question"` runs its own search engine (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News, plus Brave Search, Tavily, Exa or Perplexity Search with a key) and, if you set one up, asks a smart API (Brave Answers, Gemini, Perplexity, OpenAI or Grok) at the same time: you get a short answer with sources and the best pages. `unicorn web URL`, `unicorn curl` and `Invoke-WebRequest` return only the parts of a page that answer; downloads and sends run the real tool as-is.
- **Agent integration:** the Manager installs a short skill in each selected client. In clients without a hook, you can ask the agent to read the skill at the start of the session so it can invoke commands such as `unicorn rg` itself. Each connector uses the events its client provides. In Claude Code, for example, `SessionStart` adds the guide to the initial context and `PreToolUse` can adapt terminal and web searches before they run. With session memory enabled, the guide can also include open topics from the project.
- **Safe by default:** arguments never reach a shell, what is not a read (`find -delete`, `sed -i`, `rg --pre`…) runs the real tool as-is so the agent's own permission prompts apply, API keys only live in the system secure store, `.env*` files, keys and certificates never appear in results, and session memory masks secrets (API keys, tokens, `Bearer …`, passwords, private keys) before the local model reads a conversation. Unicorn only goes online when the agent runs `unicorn web`, `curl`, `wget` or `Invoke-WebRequest`; local search and both memories never leave your machine.

> **Experimental (v0.5.17).** The integration may behave differently than expected depending on the client and its version. Verified on Windows. CI builds Linux and macOS, but they are not tested on real machines.

## How Unicorn uses models

- **No LLM:** search, ranking, page reduction and file memory use lexical ranking (BM25F, tree-sitter, TextRank) and two static embedding models.
- **Local LLM:** only session memory, in the background and opt-in.
- **Third-party LLMs:** only the optional smart web APIs and Cloud Sessions, both off by default and with your keys.

Local search works offline. Lexical ranking selects candidates and two Blink embedding models refine their order by meaning. `blink-code-16M` handles code and `blink-multilingual-64M` handles text in over 100 languages. Unicorn caches the vectors. By default, the semantic step has a 15-second limit and `unicorn engine` keeps the models in memory for 2 minutes after the last query. The `[semantic] idle_minutes` setting in `~/.unicorn/unicorn.toml` controls that interval (0–10, 0 disables the daemon); it can be changed from the Manager's Advanced section.

File memory uses Git and usage records to relate paths. When conversations are ready to process, session memory runs **Gemma 4** locally with **`llama-server`**: E4B by default (~5.1 GB) or the heavier 12B (~6.5 GB). The Manager recommends one for your hardware, then downloads and calibrates it when you turn session memory on. Gemma writes the notes in the background. Unicorn groups them using Blink and tags. `recall` searches the saved notes without running the LLM.

**Cloud Sessions** (optional, off by default) processes session memory with free provider APIs first (Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter, NVIDIA), in the order you choose, and uses the local model only when none is available. Conversation fragments leave your machine and are subject to each provider's terms. Unicorn hides the secrets it recognizes, but it may not catch everything. Use accounts without billing: a paid one could be charged.

The web reader selects passages from each source and preserves their wording and order. If you configure an answer API, `unicorn web` also sends it the web query and displays its answer with sources.

## Install

1. Download the package for your system from [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<version>-<os>-<arch>.zip` (Windows) or `.tar.gz` (Linux, macOS). `darwin` is macOS, `amd64` is x64 and `arm64` is ARM64, including Apple Silicon. Check the download against `SHA256SUMS.txt`.
2. Close the agents you want to configure, then open `unicorn-manager`. Everything is installed for your user only, without admin rights. The wizard (mouse or keyboard: Enter next, Alt+←/→ change step, Space toggles, Esc closes dialogs) asks for:
   1. language;
   2. agents, and which Claude Code, Codex, MiniMax Code, Hermes Agent and OpenClaw profiles if you have more than one (`~/.claude*`, `~/.codex*`, `~/.minimax-*`, `~/.hermes/profiles/*`, `~/.openclaw-*`);
   3. web services (optional): smart APIs (Brave Answers, Google Gemini, Perplexity, OpenAI, Grok, tried one at a time in that order) and search engines with a key (Brave Search, Tavily, Exa, Perplexity Search; Tavily and Exa have a free monthly quota). Each shows where to get the key; for the same account, an empty key reuses the other one;
   4. a summary to confirm, where you choose the Manager shortcuts (desktop and system menu, both on by default). The user PATH is always added.
3. Open a new terminal and check the install with `unicorn admin status`.

The Manager writes:

- `~/.unicorn/bin/unicorn`, added to the user PATH, and a copy of the Manager next to it (`unicorn-manager`);
- `~/.unicorn/unicorn.toml` with the language;
- the two Blink models (~318 MB) in `~/.unicorn/models/`, downloaded from a pinned Hugging Face revision and verified with sha256;
- with session memory on, `llama-server` in `~/.unicorn/llama/` (or one you already have), the Gemma model you chose in `~/.unicorn/models/`, `[sessions]` in `unicorn.toml` and a scheduled task (Task Scheduler, systemd user timer or LaunchAgent) that processes conversations every 15 minutes by default, while you are logged in and without opening the Manager (it skips on low battery or little free RAM). If the PC is idle and plugged in, the run keeps going with the model loaded instead of waiting for the next one; when you are back, it finishes the current block and stops;
- each API key in the system secure store (Credential Manager, Keychain, Secret Service), never in a file;
- for each client, the skill and, if it supports one, the hook. In each client's settings file it writes only the `unicorn hook` entries; removing them deletes a file left with nothing else. Codex asks once to approve the hook with `/hooks`;
- the chosen shortcuts, on the desktop and in the system menu: Start menu (Windows), `~/.local/share/applications` (Linux) or `~/Applications` (macOS).

Only the Manager in `~/.unicorn/bin` is used. Opening a newer `unicorn-manager` (a new release) while Unicorn is installed only offers **Update**: it replaces the installed `unicorn` and Manager, applies your choices again and opens the installed Manager.

When it opens, the installed Manager checks the public GitHub releases (metadata only, without credentials, configuration, projects or the installed version). If a higher version has a package for your system, an arrow appears next to **Local only**: the first click downloads it to your Downloads folder and verifies its size and SHA-256, the second opens it so you can press **Update**. Without a connection, the arrow does not appear and everything else keeps working.

Use the Manager to configure agents, API services, and settings, view statistics, run diagnostics, or uninstall Unicorn (before you confirm, it shows what will be removed and lets you keep memory, configuration, models, metrics, API Services keys and Cloud Sessions keys for a later install; everything is kept unless you uncheck it). **Installed** shows the models and programs on disk (the Blink models, Gemma and each `llama-server`), which one session memory uses, and lets you download or delete what Unicorn installed. Under **Memories → File relations**, you can explore relationships or exclude projects. Under **Memories → Sessions**, you can enable session memory, calibrate the local model, schedule processing, and browse notes by project and topic. **Memories → Cloud Sessions** adds, tests and orders the free providers. [Manager guide (Spanish)](.litespec/docs/instalador.md)

## Usage

```
unicorn <command the agent already knows> ... [--words "..."] [--weight "..."]
```

| Group | Commands |
|---|---|
| Search | `unicorn rg ...` · `unicorn grep ...` · `unicorn git grep ...` · PowerShell `unicorn Select-String ...` · `unicorn findstr ...` |
| Files | `unicorn find ...` · `unicorn fd ...` · `unicorn ls ...` · `unicorn tree ...` · PowerShell `unicorn Get-ChildItem ...` |
| Read | `unicorn cat ...` · `head` · `tail` · `sed ...` · PowerShell `unicorn Get-Content ...`; also `FILE:A-B` (a range) and `FILE#name` (a whole definition by name) |
| Web | `unicorn web "question"` · `unicorn web URL ["question"]` · `unicorn curl ...` · `unicorn wget ...` · `unicorn Invoke-WebRequest ...` (`iwr`) |
| Session memory | `unicorn recall "topic"` (this project first, then the others marked `project:`) · `--project PATH` (the one that goes first) · `--since 3d` / `--until 2026-12-01` (whole UTC days; without a topic, what was worked on). [CLI reference (Spanish)](.litespec/docs/cli.md) |

```
unicorn rg -n -i "k1|bm25" crates/ --words "bm25 k1 b parameters"   # the tool finds the lines, the words rank them
unicorn rg --words "page bytes default"                            # words alone: Unicorn builds -i -e page -e bytes …
unicorn grep -rn decode src/ --weight "src/llama decode"           # more weight to a folder and a word, nothing excluded
unicorn find . -name "*.rs" --words "config loader"                # files ranked by the words
unicorn cat src/layer.rs --words "opacity"                         # only the parts of the file that answer
unicorn cat src/layer.rs#set_opacity                               # one definition by name
unicorn web "serde rename field on derive"                         # an answer with sources (if an API is set up) and the best pages
unicorn web https://docs.rs/serde "derive rename field"            # only the parts of the page that answer
unicorn recall "search ranking"                                    # project decisions and open items on this topic
unicorn admin index                                                # optional index (admin status, admin eval)
unicorn stats                                                      # local usage stats, all projects (or one: unicorn stats PATH)
```

Sample output:

```
-- high relevance (7 of 7 matches in 2 files):
[1] src/layer.rs:13-16 Layer::set_opacity
13-    /// Cambia la opacidad de la capa (0.0 a 1.0).
14:    pub fn set_opacity(&mut self, opacity: f32) {
15:        self.opacity = opacity.clamp(0.0, 1.0);
16-    }
[2] README.md:15-17 Demo > Capas
15-## Capas
16-
17:Cada layer tiene una opacity entre 0.0 y 1.0. Use `set_opacity` para cambiarla.
```

- **Same syntax, same flags.** Unicorn adds the flags it needs to read the output (`-n`, file names) and nothing else. A flag the built-in engine does not know is ignored with a `NOTE`, never an error.
- **`--words "..."`:** the key words of what you look for, all with the same weight; Unicorn adds synonyms and ranks with them. Not case sensitive, accents do not matter, and `pageBytes`/`page_bytes` count as `page bytes`. With a pattern, the pattern finds the lines and the words order them; alone, Unicorn builds the pattern from the words and their synonyms.
- **`--weight "..."`:** more weight without excluding anything. A term with `/` or a glob (`src/`, `*.rs`) is a zone; anything else is a word. If unsure, leave it out.
- **Code before docs:** when the pattern is a regex or an identifier, code files go first. With plain words nothing changes.
- **Stages:** a short message opens each one. `-- high relevance (K of N matches in F files):` with `[n] path:a-b symbol` and its lines (`N:` match, `N-` context); `-- low relevance:` with `path:line:text`; then `-- omitted N files with no relation to --words` (from 2; a single unrelated file goes last instead) and `-- N more matches in F files (narrow with -g, a path or --words)`. Counts (`-c`) open with the summed total. No pipes or redirections: the headers already give the totals.
- **Relation and omission:** a file relates if it shares a `--words` word, a synonym or its root (`decoding` = `decode`), a `--weight` zone or word, or a high semantic similarity. Files that relate go first; with 2 or more that do not, those are omitted and counted. If nothing relates, nothing is omitted.
- **Strikes:** after 2 empty or 3 weak results in a row, the output ends with `STOP: no useful results in N searches; answer with what you have or change the approach`; a weak search also gets `TRY:` with real names from the results. The count lives in a temporary file and resets after a good result or 10 minutes without calls.
- **Nothing is blocked:** Unicorn does not handle permissions; the agent's own permission rules apply. What is not a read (`sed -i`, `find -delete/-exec`, `rg --pre`, `curl -d/--json`) runs the real tool as-is and comes back unranked under `-- <tool> ran as-is:`. Only `tail -f` is refused, because it never ends.
- **Linux, macOS and Windows:** Unicorn only adds flags that GNU and BSD tools share (`grep --null`, not `-Z`).

### Web

- `unicorn web "question"` runs, in parallel, Unicorn's own search engine and, if you added a key, the chain of smart APIs (Brave Answers → Gemini → Perplexity → OpenAI → Grok, one at a time: if one fails or comes back empty, the next).
  - **With an answer:** `-- answer (provider):` with up to ~1,500 tokens and numbered sources, then `-- more from the web` with the best page summarized and 4 more links.
  - **Without an API:** `-- high relevance` with the 3 best pages summarized and `-- low relevance` with 5 more links.
- **Own search engine:** DuckDuckGo, Wikipedia, Stack Overflow and Hacker News always, plus Brave Search, Tavily, Exa or Perplexity Search if you have their key (one at a time, in that order: when one runs out of credit or fails, the next one answers). Results are merged, ranked by the question with the multilingual model, and the unrelated ones are dropped. No extra service to install.
- **Faithful summaries without an LLM:** menus, cookie banners, reference sections and link lists are removed; the blocks that answer are picked by words, meaning and how central they are, kept in their original order and wording, and come with the context they need (the sentence before "This…", the definition of an acronym, the sentence that introduces a code block). Each section shows its path and anchor (`## Variants › Eager execution (#Eager_execution)`): `unicorn web URL#anchor` reads just that section. Without a question you get an outline of the page's sections.
- `unicorn web URL "question"`, `unicorn curl URL` and `unicorn Invoke-WebRequest URL` return only the parts of the page that answer (up to 5,000 tokens), plus a footer: `-- omitted: N images, tables, code blocks` and `-- related:` up to 3 links of the same site. JSON returns one field per line, only the ones named in the question.
- **Downloads:** if the URL or the flags ask to save a file (`-o`, `-O`, `-OutFile`, an extension such as `.zip`, or a binary `Content-Type`), Unicorn runs the real tool, checks the file and answers `downloaded: path (size, type)`. Office and LibreOffice documents are read like a page instead.
- **Safety:** only `http(s)`; internal addresses (localhost, private networks, cloud metadata) are blocked, also after redirects; `robots.txt` is respected. Only the query is sent, with a generic `unicorn/<version>` User-Agent. External content is data, never instructions.

### Configuration

`~/.unicorn/unicorn.toml` holds the user settings. `.unicorn/unicorn.toml` provides per-project overrides. `[sessions]` belongs exclusively in the user file. All fields are optional.

```toml
[output]
min_tokens = 600         # up to this size nothing is cut by percentage
max_tokens = 5000        # safety ceiling of any output
search_high_percent = 40 # % of the original for the best hits
search_rest_percent = 20 # % of the original for the rest
list_percent = 40        # % of the original for filtered listings
max_candidates = 10
related_tokens = 120     # code: `-- related:` definitions the shown code calls, and callers (0 = off)
[run]
max_lines = 15000        # lines of tool output analyzed before ranking
timeout_secs = 20
[strikes]
empty = 2
weak = 3
[web]
language = "es"          # default: the OS language
candidates = 10          # per search engine
timeout_secs = 5
footer_tokens = 50       # what was omitted and related links
top = 3                  # search without API: pages summarized
suggestions = 5          # search without API: one-line links
answer_tokens = 1500     # ceiling of the answer of a smart API
answer_top = 1           # with an answer: pages summarized
answer_suggestions = 4
answer_content_tokens = 300
[memory]
relations_mb = 300       # file memory cap (300–1024)
[sessions]               # session memory, user file only (written by the Manager)
enabled = true
server = "/path/to/llama-server"
model = "/path/to/gemma-4-E4B-it-Q5_K_M.gguf"
args = "-ngl 99 -ub 256 -fa off"   # flags chosen by calibration
budget_mb = 500          # sessions.db cap (300–3072)
max_blocks = 20          # per round
max_minutes = 30         # the base round
while_away = true        # PC idle and plugged in: keep going with more rounds, model loaded
[ui]
language = "en"          # language of `unicorn stats` (written by the Manager; default: the OS language); the AI always reads English
```

**Local stats:** `unicorn stats` shows all projects (with a path, just that one): queries, searches and tries per search, average and p95 time, files and snippets per query, tokens delivered, tokens saved (what each tool would have printed on its own minus what Unicorn delivered, roughly, by kind: search, list, read, document, web and the AI's own commands), cache and indexing. `unicorn admin stats --reset` clears them (with `--all`, every project). Only numbers are kept, in `~/.unicorn/stats.json`: never queries or code, and nothing leaves your machine. `UNICORN_STATS=0` turns them off.

Keys live in the system secure store (Credential Manager, Keychain, Secret Service) under each provider's id (`UNICORN_KEY_GEMINI`, `UNICORN_KEY_BRAVE`…); an environment variable with the same name takes priority.

Each smart API uses its lightest recent model by default (OpenAI `gpt-6-luna`, Gemini `gemini-3.5-flash-lite`, Perplexity effort `fast`, Grok `grok-4.7`). In the Manager, the window of each provider lets you pick the recommended one, an alternative, or a custom model and base URL (only the URL for the search engines). The choice goes to `~/.unicorn/apis.toml`, which you can also edit by hand; an entry Unicorn does not recognize turns off only that API, and the Manager offers **Reset**.

**Hook by hand** (without the Manager), Claude Code in `~/.claude/settings.json`:

```json
{"hooks": {
  "PreToolUse": [{"matcher": "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit", "hooks": [{"type": "command", "command": "unicorn hook pre-tool --agent claude"}]}],
  "PostToolUse": [{"matcher": "Bash|PowerShell", "hooks": [{"type": "command", "command": "unicorn hook post-tool --agent claude"}]}],
  "SessionStart": [{"hooks": [{"type": "command", "command": "unicorn hook session-start --agent claude"}]}]
}}
```

`--agent` is `claude`, `codex`, `qwen`, `qoder`, `devin`, `gemini`, `minimax`, `antigravity`, `copilot` (only for `post-tool`), `pi`, `hermes` or `openclaw`. Pi and OpenClaw load a script the Manager writes (an extension, a plugin) instead of a hook entry; Hermes reads its hooks from each profile's `config.yaml` and asks you to approve them the first time. `post-tool` runs after a terminal command that the agent ran on its own (a script, a loop, a pipe): if the output is large and is made of paths or `file:line:text` lines, Unicorn hides dependency folders, ranks or groups the rest, and keeps the full output for `unicorn cat`; otherwise the agent gets the original output. Only Claude Code and Copilot CLI let a hook replace a command's output. Only a simple read is rewritten (no writes; besides `cd DIR &&`, a trailing `2>/dev/null` and one `| head`, no pipes, `&&` or redirections); the hook never blocks a command, and in Claude Code your permission rules still apply. In Claude Code, `Grep` and `Glob` are refused with the `unicorn rg` command that replaces them, and `WebSearch`/`WebFetch` with the matching `unicorn web` command (in Gemini CLI, `google_web_search` and `web_fetch`). `Read` of a document or an archive, which it cannot open, is refused with `unicorn cat FILE` or `unicorn ls FILE`; any other `Read` does not even launch the hook. `Edit`, `Write`, `MultiEdit` and `NotebookEdit` pass unchanged: the hook only notes the edited files for file memory.

**Skill by hand:** copy `skills/unicorn/SKILL.md` to `.claude/skills/unicorn/`, or to your client's skills folder.

## Build from source

| Tool | Version | Needed for |
|---|---|---|
| Rust (stable, edition 2024) | 1.85+ | `unicorn` |
| Go | 1.26+ | `unicorn-manager` |
| Node.js | 24+ | Manager frontend (Svelte) |
| PowerShell | 5.1+ (the one Windows ships) | `unicorn_build.ps1` (Windows; Linux and macOS use `unicorn_build.sh`) |

```
./unicorn_build.ps1                 # Windows: unicorn + Unicorn Manager into out/
./unicorn_build.sh                  # Linux and macOS: the same
./unicorn_build.ps1 --test          # checks first (Rust, frontend, Go); builds only if they pass
./unicorn_build.ps1 --core --test   # Rust checks and the unicorn binary only
./unicorn_build.ps1 --core --debug  # test build with the diagnostic log (~/.unicorn/logs/dev.jsonl)
./unicorn_build.ps1 --help          # every option: --core --test --clean --purge --bench --package --version
                                    #   diagnostics: --debug (= --dev-log) --dev-log --dev-pace
```

Everything lands in `out/` (not versioned): `unicorn[.exe]` and `unicorn-manager[.exe]`, which embeds unicorn and the skill (Wails 3; on Linux it needs `libgtk-4-dev` and `libwebkitgtk-6.0-dev`). Rust is pure: no C/C++ compiler or CMake. If Windows says running scripts is disabled: `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned` once, or `powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1`. With `--package` it also creates `unicorn-<version>-<os>-<arch>.zip|tar.gz` and its `.sha256`.

## Versions and releases

- **Versioning:** semver tags `vX.Y.Z`, with an optional pre-release suffix such as `-rc.1`. The tag must match `version` in `Cargo.toml` (`[workspace.package]`); the build scripts refuse a mismatch.
- **Releasing:** bump the version in `Cargo.toml`, commit, then create and push the tag. For a manual release, the tag must include the workflow with `workflow_dispatch`, which must also be available on the default branch.

  ```
  git tag vX.Y.Z
  git push origin vX.Y.Z
  gh workflow run release.yml --ref vX.Y.Z
  ```
- **Release workflow** (`.github/workflows/release.yml`): a manual run on a `v*` tag runs the Rust and Go checks on Windows, Linux, and macOS. It then builds native packages for Windows, Linux, and macOS on both amd64 and arm64, and publishes them with `SHA256SUMS.txt` in a GitHub Release. Tags that contain `-` are published as pre-releases.

## Layout

| Path | Contents |
|---|---|
| `crates/unicorn-core` | Library: running the tools (`run/`), ranking, index, Blink and its daemon, page reduction (`distill/`), web search and smart APIs, file memory and session memory |
| `crates/unicorn-cli` | `unicorn` binary (CLI, `recall`, `stats`, `admin` and `hook`) |
| `installer/` | Unicorn Manager: Go + Wails 3, Svelte frontend in `installer/frontend/` |
| `skills/unicorn/SKILL.md` | Agent skill; the same text is the guide the hook gives at session start |
| `bench/` | General-purpose agent suite and historical benchmarks ([README](bench/README.md)) |
| `.litespec/` | Specs and living docs ([index](.litespec/docs/index.md)) |

## License

[MIT](LICENSE).

## Support the project

Consider donating if you find it useful:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
