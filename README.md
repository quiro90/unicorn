# Unicorn

English | [Español](README.ES.md)

🦄 **Less tokens. More context. A little magic.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) is a command-line tool written in Rust and a local MCP server. It helps AI coding agents make the most of their token budget: the agent keeps using the tools it already knows (`rg`, `grep`, `find`, `cat`, `sed`, `Select-String`, `curl`…) with `unicorn` in front, and gets the results **ranked by relevance**, with the code around the best ones and a fixed limit on how much text comes back.

Unicorn works with any agent model and runs without a generative LLM. Local search works offline and requires no cloud services.

- **The usual tools, ranked:** Unicorn runs the real tool with your arguments (no shell), then ranks its output with BM25F, symbols (tree-sitter for Rust, C# and Dart), a definition bonus and term proximity. If the tool is not installed, a built-in engine answers the same way.
- **Stages within a budget:** `-- high relevance` with the best hits and their code (~800 tokens), `-- low relevance` with the rest in the tool's own format (~1 100 tokens in total), and `-- omitted N files` for what shares nothing with `--words`.
- **`--words` and `--weight`:** the only additions. They say what you are looking for, so Unicorn can rank; with `--words` alone Unicorn builds the search itself.
- **Web:** `unicorn web` searches and summarizes pages; `unicorn curl`/`Invoke-WebRequest` return only the parts of a page that answer; downloads and sends run the real tool as-is.
- **Optional local semantic engine** (CPU): **potion** is fast and small (~32 MB); **Qwen3-Embedding 0.6B** gives better results but needs a stronger PC (639 MB). Only the best lexical candidates are embedded, the vectors are cached, and the step stops after 15 s.
- **Agent integration:** MCP (`unicorn mcp`, a single `unicorn` tool) and/or a skill for 14 clients, including Claude Code, Codex, GitHub Copilot, Cursor, OpenCode, Gemini CLI, Qwen Code and Antigravity.
- **Safe by default:** commands that write or execute (`find -delete`, `sed -i`, `rg --pre`…) are refused, arguments never reach a shell, and `.env*` files, keys and certificates never appear in results.

> **Experimental (v0.2.2).** Verified on Windows. CI builds Linux and macOS, but they are not tested on real machines.

## Install

1. Download the package for your system from [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<version>-<os>-<arch>.zip` (Windows) or `.tar.gz` (Linux, macOS). `darwin` is macOS, `amd64` is x64 and `arm64` is ARM64, including Apple Silicon. Check the download against `SHA256SUMS.txt`.
2. Close the agents you want to configure, then run `unicorn-installer`. The wizard asks for:
   1. language;
   2. scope: this project or all projects;
   3. clients;
   4. skill, MCP or both;
   5. engine: Qwen, potion (proposed, also with `--yes`) or none.
3. Open a new terminal and check the install with `unicorn admin status`.

The installer writes:

- `~/.unicorn/bin/unicorn`, added to the user PATH;
- `~/.unicorn/config.toml` (the semantic engine);
- the chosen model in `~/.unicorn/models/`, downloaded from a pinned Hugging Face revision and verified with sha256;
- the skill and the MCP entry for each client. In each client's MCP file it writes only the `unicorn` entry and keeps a `.bak-unicorn` backup.

It finds Claude profiles (`CLAUDE_CONFIG_DIR`, `~/.claude*`) and the config folders set by `CODEX_HOME`, `COPILOT_HOME`, `QWEN_HOME` and `GEMINI_CLI_HOME`. Running it again updates the installation. If it finds existing installations, it also offers **Uninstall everything**.

To install without questions:

```
unicorn-installer --yes --lang en --scope user --clients "Claude Code,Codex" --components skill,mcp --engine potion
```

| Flag | Meaning |
|---|---|
| `--scope project\|user`, `--project <path>` | Where the skill and MCP go |
| `--clients <a,b>`, `--components skill,mcp` | Which agents, and what to install |
| `--engine qwen\|potion\|none`, `--rerank` | Semantic engine; `--rerank` also downloads the Qwen reranker |
| `--brave` | Experimental: enable Brave Search (asks for the API key, kept only in the system secure store; with `--yes` it is read from `UNICORN_KEY_BRAVE`). Free web sources are always on |
| `--agents-md` | Also add the skill text to the project's `AGENTS.md` |
| `--no-path` | Leave the PATH unchanged |
| `--uninstall` | Remove everything Unicorn installed |
| `--yes` | Accept the defaults without asking |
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
| Web | `unicorn web "query"` · `unicorn web SOURCE "query"` · `unicorn web URL ["question"]` · `unicorn curl ...` · `unicorn Invoke-WebRequest ...` (`iwr`) |

```
unicorn rg -n -i "k1|bm25" crates/ --words "bm25 k1 b parameters"   # the tool finds the lines, the words rank them
unicorn rg --words "page bytes default"                            # words alone: Unicorn builds -i -e page -e bytes …
unicorn grep -rn decode src/ --weight "src/llama decode"           # more weight to a folder and a word, nothing excluded
unicorn find . -name "*.rs" --words "config loader"                # files ranked by the words
unicorn cat src/layer.rs --words "opacity"                         # only the parts of the file that answer
unicorn cat src/layer.rs#set_opacity                               # one definition by name
unicorn web https://docs.rs/serde "derive rename field"            # only the parts of the page that answer
unicorn admin index                                                # optional index (admin status, admin eval)
unicorn admin stats                                                # local usage stats (--all, --reset)
unicorn mcp                                                        # MCP server over stdio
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
- **Relation and omission:** a file relates if it shares a `--words` word, a synonym or its root (`decoding` = `decode`), a `--weight` zone or word, or (with a semantic engine) a high similarity. Files that relate go first; with 2 or more that do not, those are omitted and counted. If nothing relates, nothing is omitted.
- **Strikes:** after 2 empty or 3 weak results in a row, the output ends with `STOP: no useful results in N searches; answer with what you have or change the approach`; a weak search also gets `TRY:` with real names from the results. The count lives in a temporary file and resets after a good result or 10 minutes without calls; it is the only thing Unicorn remembers between calls.
- **Nothing is blocked:** Unicorn is a search tool and does not handle permissions; the agent asks the user when it should. What is not a read (`sed -i`, `find -delete/-exec`, `rg --pre`, `curl -d/--json`) runs the real tool as-is and comes back unranked under `-- <tool> ran as-is:`. Only `tail -f` is refused, because it never ends.
- **Linux, macOS and Windows:** Unicorn only adds flags that GNU and BSD tools share (`grep --null`, not `-Z`).

### Web

- `unicorn web "query"` picks sources by the shape of the query (an error message → stackoverflow, `owner/repo` → github, a crate → crates…), reads the best two pages and summarizes them; the rest come as a list.
- Sources without keys: wikipedia, stackoverflow, github (repos, issues and releases through its API), hackernews, arxiv, crates, npm, pypi (exact name) and ddg (best effort). **Brave Search** (experimental) needs your API key.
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
[run]
max_lines = 5000         # lines read from the tool
timeout_secs = 20
[strikes]
empty = 2
weak = 3
[web]
language = "es"          # default: the OS language
sources = ["wikipedia", "stackoverflow"]   # default: all free ones
candidates = 10          # per source
timeout_secs = 5
content_tokens = 600     # page text or excerpts
footer_tokens = 50       # what was omitted and related links
[web.keys]
brave = "UNICORN_KEY_BRAVE"   # id in the secure store, never the key itself
[ui]
language = "en"          # language of `unicorn admin stats` (written by the installer); the AI always reads English
```

**Local stats:** `unicorn admin stats` shows, per project (or all of them with `--all`), queries, searches and tries per search, average and p95 time, files and snippets per query, tokens delivered, tokens avoided (an estimate: the top file of each search, not read in full), cache and indexing; `--reset` clears them. Only numbers are kept, in `~/.unicorn/stats.json`: never queries or code, and nothing leaves your machine. `UNICORN_STATS=0` turns them off.

Keys live in the system secure store (Credential Manager, Keychain, Secret Service) under that id; an environment variable with the same name takes priority.

**MCP by hand** (without the installer):

- Claude Code: `claude mcp add unicorn -- unicorn mcp`.
- Codex: add `[mcp_servers.unicorn]` with `command = "unicorn"` and `args = ["mcp"]` to `~/.codex/config.toml`.
- VS Code / Copilot: add `"servers": {"unicorn": {"type": "stdio", "command": "unicorn", "args": ["mcp"]}}` to `.vscode/mcp.json`.

The MCP server has one tool, `unicorn`, with a `command` parameter (`rg -i decode src/ --words "batch"`); its description is the skill text.

**Skill by hand:** copy `skills/unicorn/SKILL.md` to `.claude/skills/unicorn/`, or to your client's skills folder.

## Build from source

| Tool | Version | Needed for |
|---|---|---|
| Rust (stable, edition 2024) | 1.85+ | `unicorn` |
| Go | 1.25+ | `unicorn-installer` |
| PowerShell | 7.3+ | `installer/scripts/build.ps1` |
| C/C++ compiler, CMake, libclang | — | Only the semantic engines (llama.cpp). On Windows: MSVC, and `LIBCLANG_PATH` pointing to the folder that contains `libclang.dll` |

```
cargo build --release                         # lexical binary, no native dependencies
cargo build --release --features embeddings   # with potion and Qwen
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd installer && go test ./... && go vet ./...

# Full installer for this system (unicorn with engines + skill embedded)
pwsh -File installer/scripts/build.ps1 [-Version v0.2.2] [-Package] [-TargetDir target] [-CMakeDir <dir>] [-LibClangPath <dir>]
```

`build.ps1` writes `installer/dist/unicorn-installer[.exe]`. With `-Package` it also creates `unicorn-<version>-<os>-<arch>.zip|tar.gz` and its `.sha256`. `installer/payload/` and `installer/dist/` are not versioned.

## Versions and releases

- **Versioning:** semver tags `vX.Y.Z`, with an optional pre-release suffix such as `-rc.1`. The tag must match `version` in `Cargo.toml` (`[workspace.package]`); `build.ps1` refuses a mismatch.
- **Releasing:** bump the version in `Cargo.toml`, commit, then tag and push:

  ```
  git tag v0.2.2
  git push origin v0.2.2
  ```
- **CI** (`.github/workflows/release.yml`):
  - **Every push and PR:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `go vet` and `go test`, on Windows, Linux and macOS.
  - **A `v*` tag:** native builds for windows, linux and darwin, each on amd64 and arm64 (llama.cpp is not cross-compiled). Then it publishes a GitHub Release with the packages and `SHA256SUMS.txt`. Tags that contain `-` are published as pre-releases.

## Layout

| Path | Contents |
|---|---|
| `crates/unicorn-core` | Library: running the tools (`run/`), ranking, index, semantic engines, web sources |
| `crates/unicorn-cli` | `unicorn` binary (CLI, `admin` and MCP) |
| `installer/` | Go installer |
| `skills/unicorn/SKILL.md` | Agent skill; the same text is the MCP tool description and the optional `AGENTS.md` block |
| `bench/` | Portable agent benchmark kit ([README](bench/README.md)) |
| `.litespec/` | Specs and living docs ([index](.litespec/docs/index.md)) |

## License

[MIT](LICENSE).

## Support the project

Consider donating if you find it useful:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
