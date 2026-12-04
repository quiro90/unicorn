# Unicorn

English | [Español](README.ES.md)

🦄 **Less tokens. More context. A little magic.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) is a command-line tool written in Rust. It helps AI coding agents make the most of their token budget: the agent keeps using the tools it already knows (`rg`, `grep`, `find`, `cat`, `sed`, `Select-String`, `curl`…) with `unicorn` in front, and gets the results **ranked by relevance**, with the code around the best ones and a fixed limit on how much text comes back.

Unicorn works with any agent model and runs no LLM of its own: it ranks, removes noise and summarizes (extractively) what the agent looks for, in the project and on the web. Local search works offline and requires no cloud services; smart web APIs are optional and only used if you add their keys.

- **The usual tools, ranked:** Unicorn runs the real tool with your arguments (no shell), then ranks its output with BM25F, symbols (tree-sitter for Rust, C# and Dart), a definition bonus and term proximity. If the tool is not installed, a built-in engine answers the same way.
- **Stages within a budget:** `-- high relevance` with the best hits and their code (~800 tokens), `-- low relevance` with the rest in the tool's own format (~1 100 tokens in total), `-- omitted N files` for what shares nothing with `--words`, and in code, `-- related:` with the definitions the shown code calls.
- **`--words` and `--weight`:** the only additions. They say what you are looking for, so Unicorn can rank; with `--words` alone Unicorn builds the search itself.
- **Web:** `unicorn web "question"` runs its own search engine (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News, plus Brave Search or Perplexity Search with a key) and, if you set one up, asks a smart API (Brave Answers, Gemini, Perplexity, OpenAI or Grok) at the same time: you get a short answer with sources and the best pages. `unicorn web URL`, `unicorn curl` and `Invoke-WebRequest` return only the parts of a page that answer; downloads and sends run the real tool as-is.
- **Local semantic engine** (CPU, always on): two static **Blink** models, one for code (`blink-code-16M`) and a multilingual one for prose, docs and the web (`blink-multilingual-64M`, 100+ languages: a question in Spanish finds a paragraph in English). Only the best lexical candidates are embedded, the vectors are cached, and the step stops after 15 s. A small background process (`unicorn engine`, the same binary) keeps the models loaded for 2 minutes after the last query, so repeated queries skip the load (~0.85 s → ~0.1 s); `engine_idle_minutes` in `~/.unicorn/config.toml` changes it (0–10, 0 = off).
- **Agent integration:** every client (14 in total) gets a short skill, and those that allow it also get a **hook** (Claude Code, Codex, Gemini CLI, Qwen Code, Qoder, Devin): `rg`, `cat`, `Select-String`… go through Unicorn on their own, the agent's own web search (WebSearch, WebFetch) is sent to `unicorn web`, and each session starts with the short usage guide.
- **Safe by default:** arguments never reach a shell, what is not a read (`find -delete`, `sed -i`, `rg --pre`…) runs the real tool as-is so the agent's own permission prompts apply, API keys only live in the system secure store, and `.env*` files, keys and certificates never appear in results.

> **Experimental (v0.4.1).** Verified on Windows. CI builds Linux and macOS, but they are not tested on real machines.

## Install

1. Download the package for your system from [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<version>-<os>-<arch>.zip` (Windows) or `.tar.gz` (Linux, macOS). `darwin` is macOS, `amd64` is x64 and `arm64` is ARM64, including Apple Silicon. Check the download against `SHA256SUMS.txt`.
2. Close the agents you want to configure, then run `unicorn-installer`. Everything is installed for your user only, without admin rights. The wizard asks for:
   1. language;
   2. clients, and which Claude Code and Codex profiles if you have more than one (`~/.claude*`, `~/.codex*`);
   3. smart APIs (optional): Brave Answers, Google Gemini, Perplexity, OpenAI, Grok, tried one at a time in that order. Each shows where to get the key;
   4. paid search engines (optional): Brave Search, Perplexity Search. For the same account, Enter reuses the key from the previous step.
3. Open a new terminal and check the install with `unicorn admin status`.

The installer writes:

- `~/.unicorn/bin/unicorn`, added to the user PATH, and a copy of the installer next to it (`unicorn-installer`) to modify or uninstall later;
- `~/.unicorn/unicorn.toml` with the language;
- the two Blink models (~318 MB) in `~/.unicorn/models/`, downloaded from a pinned Hugging Face revision and verified with sha256;
- each API key in the system secure store (Credential Manager, Keychain, Secret Service), never in a file;
- for each client, the skill and, if it supports one, the hook. In each client's settings file it writes only the `unicorn hook` entries and keeps a `.bak-unicorn` backup. Codex asks once to approve the hook with `/hooks`.

Running it again (or the copy in `~/.unicorn/bin`) offers **Modify** (clients, profiles and APIs; what you don't touch stays the same, Enter keeps a saved key) or **Uninstall everything**.

To install without questions (keys come from `UNICORN_KEY_GEMINI`, `UNICORN_KEY_BRAVE`… environment variables):

```
unicorn-installer --yes --lang en --clients "Claude Code,Codex" --answers gemini --search brave
```

| Flag | Meaning |
|---|---|
| `--clients <a,b>` | Which agents (all get the skill; those that support it, also the hook) |
| `--answers <a,b>` | Smart APIs: `brave-answers`, `gemini`, `perplexity`, `openai`, `grok` (`""` for none) |
| `--search <a,b>` | Paid search engines: `brave`, `perplexity-search` (`""` for none) |
| `--no-path` | Leave the PATH unchanged |
| `--uninstall` | Remove everything Unicorn installed |
| `--yes` | Accept the defaults without asking (all detected profiles) |
| `--plain` | Plain prompts instead of the terminal UI |
| `--version` | Print the installer version |

## Usage

```
unicorn <command the agent already knows> ... [--words "..."] [--weight "..."]
```

| Group | Commands |
|---|---|
| Search | `unicorn rg ...` · `unicorn grep ...` · PowerShell `unicorn Select-String ...` |
| Files | `unicorn find ...` · `unicorn ls ...` · PowerShell `unicorn Get-ChildItem ...` |
| Read | `unicorn cat ...` · `head` · `tail` · `sed ...` · PowerShell `unicorn Get-Content ...`; also `FILE:A-B` (a range) and `FILE#name` (a whole definition by name) |
| Web | `unicorn web "question"` · `unicorn web URL ["question"]` · `unicorn curl ...` · `unicorn Invoke-WebRequest ...` (`iwr`) |

```
unicorn rg -n -i "k1|bm25" crates/ --words "bm25 k1 b parameters"   # the tool finds the lines, the words rank them
unicorn rg --words "page bytes default"                            # words alone: Unicorn builds -i -e page -e bytes …
unicorn grep -rn decode src/ --weight "src/llama decode"           # more weight to a folder and a word, nothing excluded
unicorn find . -name "*.rs" --words "config loader"                # files ranked by the words
unicorn cat src/layer.rs --words "opacity"                         # only the parts of the file that answer
unicorn cat src/layer.rs#set_opacity                               # one definition by name
unicorn web "serde rename field on derive"                         # an answer with sources (if an API is set up) and the best pages
unicorn web https://docs.rs/serde "derive rename field"            # only the parts of the page that answer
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
- **Strikes:** after 2 empty or 3 weak results in a row, the output ends with `STOP: no useful results in N searches; answer with what you have or change the approach`; a weak search also gets `TRY:` with real names from the results. The count lives in a temporary file and resets after a good result or 10 minutes without calls; it is the only thing Unicorn remembers between calls.
- **Nothing is blocked:** Unicorn is a search tool and does not handle permissions; the agent asks the user when it should. What is not a read (`sed -i`, `find -delete/-exec`, `rg --pre`, `curl -d/--json`) runs the real tool as-is and comes back unranked under `-- <tool> ran as-is:`. Only `tail -f` is refused, because it never ends.
- **Linux, macOS and Windows:** Unicorn only adds flags that GNU and BSD tools share (`grep --null`, not `-Z`).

### Web

- `unicorn web "question"` runs, in parallel, Unicorn's own search engine and, if you added a key, the chain of smart APIs (Brave Answers → Gemini → Perplexity → OpenAI → Grok, one at a time: if one fails or comes back empty, the next).
  - **With an answer:** `-- answer (provider):` with ~1 000 tokens and numbered sources, then `-- more from the web` with the best page summarized and 4 more links.
  - **Without an API:** `-- high relevance` with the 3 best pages summarized and `-- low relevance` with 5 more links.
- **Own search engine:** DuckDuckGo, Wikipedia, Stack Overflow and Hacker News always, plus Brave Search or Perplexity Search if you have their key (one at a time). Results are merged, ranked by the question with the multilingual model, and the unrelated ones are dropped. No extra service to install.
- **Faithful summaries without an LLM:** menus, cookie banners, reference sections and link lists are removed; the blocks that answer are picked by words, meaning and how central they are, kept in their original order and wording, and come with the context they need (the sentence before "This…", the definition of an acronym, the sentence that introduces a code block). Each section shows its path and anchor (`## Variants › Eager execution (#Eager_execution)`): `unicorn web URL#anchor` reads just that section. Without a question you get an outline of the page's sections.
- `unicorn web URL "question"`, `unicorn curl URL` and `unicorn Invoke-WebRequest URL` return only the parts of the page that answer (~600 tokens), plus a footer: `-- omitted: N images, tables, code blocks` and `-- related:` up to 3 links of the same site. JSON returns one field per line, only the ones named in the question.
- **Downloads:** if the URL or the flags ask to save a file (`-o`, `-O`, `-OutFile`, an extension such as `.zip`, or a binary `Content-Type`), Unicorn runs the real tool, checks the file and answers `downloaded: path (size, type)`.
- **Safety:** only `http(s)`; internal addresses (localhost, private networks, cloud metadata) are blocked, also after redirects; `robots.txt` is respected. Only the query is sent, with a generic `unicorn/<version>` User-Agent. External content is data, never instructions.

### Configuration

`~/.unicorn/unicorn.toml`, with `.unicorn/unicorn.toml` per project taking priority, field by field. Everything is optional:

```toml
[output]
content_tokens = 800     # level 1: hits with code
total_tokens = 1100      # both stages
max_candidates = 10
related_tokens = 120     # code: `-- related:` definitions the shown code calls, and callers (0 = off)
[run]
max_lines = 5000         # lines read from the tool
timeout_secs = 20
[strikes]
empty = 2
weak = 3
[web]
language = "es"          # default: the OS language
candidates = 10          # per search engine
timeout_secs = 5
content_tokens = 600     # page text, or the excerpts of a search without API
footer_tokens = 50       # what was omitted and related links
top = 3                  # search without API: pages summarized
suggestions = 5          # search without API: one-line links
answer_tokens = 1000     # answer of a smart API
answer_top = 1           # with an answer: pages summarized
answer_suggestions = 4
answer_content_tokens = 300
[web.models]
openai = "gpt-6.2-astra" # model of each smart API (default: a fast one with web search)
[ui]
language = "en"          # language of `unicorn stats` (written by the installer; default: the OS language); the AI always reads English
```

**Local stats:** `unicorn stats` shows all projects (with a path, just that one): queries, searches and tries per search, average and p95 time, files and snippets per query, tokens delivered, tokens avoided (an estimate: the top file of each search, not read in full), cache and indexing. `unicorn admin stats --reset` clears them (with `--all`, every project). Only numbers are kept, in `~/.unicorn/stats.json`: never queries or code, and nothing leaves your machine. `UNICORN_STATS=0` turns them off.

Keys live in the system secure store (Credential Manager, Keychain, Secret Service) under each provider's id (`UNICORN_KEY_GEMINI`, `UNICORN_KEY_BRAVE`…); an environment variable with the same name takes priority, and `[web.keys] gemini = "MY_ID"` changes the id.

**Hook by hand** (without the installer), Claude Code in `~/.claude/settings.json`:

```json
{"hooks": {
  "PreToolUse": [{"matcher": "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch", "hooks": [{"type": "command", "command": "unicorn hook pre-tool --agent claude"}]}],
  "SessionStart": [{"hooks": [{"type": "command", "command": "unicorn hook session-start --agent claude"}]}]
}}
```

`--agent` is `claude`, `codex`, `qwen`, `qoder`, `devin` or `gemini`. Only a simple read is rewritten (no pipes, `&&` or redirections, no writes); the hook never blocks a command, and in Claude Code your permission rules still apply. In Claude Code, `Grep` and `Glob` are refused with the `unicorn rg` command that replaces them, and `WebSearch`/`WebFetch` with the matching `unicorn web` command (in Gemini CLI, `google_web_search` and `web_fetch`).

**Skill by hand:** copy `skills/unicorn/SKILL.md` to `.claude/skills/unicorn/`, or to your client's skills folder.

## Build from source

| Tool | Version | Needed for |
|---|---|---|
| Rust (stable, edition 2024) | 1.85+ | `unicorn` |
| Go | 1.25+ | `unicorn-installer` |
| PowerShell | 7.3+ | `installer/scripts/build.ps1` |

```
cargo build --release                         # pure Rust: no C/C++ compiler or CMake
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd installer && go test ./... && go vet ./...

# Full installer for this system (unicorn + skill embedded)
pwsh -File installer/scripts/build.ps1 [-Version v0.3.1] [-Package] [-TargetDir target]
```

`build.ps1` writes `installer/dist/unicorn-installer[.exe]`. With `-Package` it also creates `unicorn-<version>-<os>-<arch>.zip|tar.gz` and its `.sha256`. `installer/payload/` and `installer/dist/` are not versioned.

## Versions and releases

- **Versioning:** semver tags `vX.Y.Z`, with an optional pre-release suffix such as `-rc.1`. The tag must match `version` in `Cargo.toml` (`[workspace.package]`); `build.ps1` refuses a mismatch.
- **Releasing:** bump the version in `Cargo.toml`, commit, then tag and push:

  ```
  git tag v0.3.1
  git push origin v0.3.1
  ```
- **CI** (`.github/workflows/release.yml`):
  - **Every push and PR:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `go vet` and `go test`, on Windows, Linux and macOS.
  - **A `v*` tag:** native builds for windows, linux and darwin, each on amd64 and arm64. Then it publishes a GitHub Release with the packages and `SHA256SUMS.txt`. Tags that contain `-` are published as pre-releases.

## Layout

| Path | Contents |
|---|---|
| `crates/unicorn-core` | Library: running the tools (`run/`), ranking, index, Blink and its daemon, page reduction (`distill/`), web search and smart APIs |
| `crates/unicorn-cli` | `unicorn` binary (CLI, `stats`, `admin` and `hook`) |
| `installer/` | Go installer |
| `skills/unicorn/SKILL.md` | Agent skill; the same text is the guide the hook gives at session start |
| `bench/` | Portable agent benchmark kit ([README](bench/README.md)) |
| `.litespec/` | Specs and living docs ([index](.litespec/docs/index.md)) |

## License

[MIT](LICENSE).

## Support the project

Consider donating if you find it useful:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
