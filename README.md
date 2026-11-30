# Unicorn

English | [Español](README.ES.md)

🦄 **Less tokens. More context. A little magic.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) is a command-line tool written in Rust and a local MCP server. It helps AI coding agents make the most of their token budget by returning **original excerpts ranked by relevance**, with a configurable limit on how much text each search returns.

Unicorn searches your code and documentation using lexical search and structural analysis. Optional local embeddings add semantic matching for hybrid search. You can also search web sources and MCP servers you choose.

Unicorn works with any agent model and runs without a generative LLM. Local search works offline and requires no cloud services.

- **Lexical search by default:**
  - BM25F ranking;
  - symbols (tree-sitter for Rust, C# and Dart);
  - query routing;
  - a coverage report;
  - file families for flows that span several files.
- **Optional local semantic engine** (CPU): **potion** is fast and small (~32 MB); **Qwen3-Embedding 0.6B** gives better results but needs a stronger PC (639 MB). Nothing is vectorized up front: only the best lexical candidates are embedded, the vectors are cached, and the step stops after 15 s.
- **Agent integration:** MCP (`unicorn mcp`) and/or a skill for 14 clients, including Claude Code, Codex, GitHub Copilot, Cursor, OpenCode, Gemini CLI, Qwen Code and Antigravity.
- **Safe by default:** `.env*` files, keys and certificates never appear in results.

> **Experimental (v0.1.1).** Verified on Windows. CI builds Linux and macOS, but they are not tested on real machines.

## Benchmark (summary)

Measured with **v0.1.0**: Claude Code (Sonnet subagents) on 3 tasks that each follow a flow across several files, in a private repo (Flutter + .NET, 2 259 files), one run per task. Cost is the context re-sent on every turn, relative to Grep/Read.

| Variant | Tasks solved | Cost vs Grep/Read | Time per task |
|---|---|---|---|
| Grep/Read (native) | 3/3 | 100 % | — |
| Explore subagent (native) | 3/3 (it read a `.env`) | 56 % | — |
| **Unicorn, lexical** | 3/3 | **57 %** | 19–26 s |
| Unicorn + potion | 2/3 | 48 % | 20–27 s |
| **Unicorn + Qwen** | 3/3 (most complete) | **56 %** | 33–55 s |

In v0.1.0, Unicorn did not save tokens when you looked up an exact name. With one run per task, ±10 % is noise.

**v0.1.1 against v0.1.0** (another private repo, Flutter + Rust, 13 questions, Sonnet, lexical): same correctness and **−18 %** cost (−27 % on held-out questions), mostly from fewer searches; exact-name lookups of constants return −86 % tokens. The comparison against Grep/Read has not been repeated with v0.1.1 yet.

Method, prompt and raw data: [bench/BENCHMARKS.md](bench/BENCHMARKS.md).

## Install

1. Download the package for your system from [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<version>-<os>-<arch>.zip` (Windows) or `.tar.gz` (Linux, macOS). `darwin` is macOS, `amd64` is x64 and `arm64` is ARM64, including Apple Silicon. Check the download against `SHA256SUMS.txt`.
2. Close the agents you want to configure, then run `unicorn-installer`. The wizard asks for:
   1. language;
   2. scope: this project or all projects;
   3. clients;
   4. skill, MCP or both;
   5. engine: Qwen, potion or none.
3. Open a new terminal and check the install with `unicorn status`.

The installer writes:

- `~/.unicorn/bin/unicorn`, added to the user PATH;
- `~/.unicorn/config.toml`;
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
| `--other-mcp yes\|no`, `--brave` | Experimental: use the MCP servers from your clients as search sources (default `no`); enable Brave Search (asks for the API key, kept only in the system secure store; with `--yes` it is read from `UNICORN_KEY_BRAVE`). Free web sources are always on |
| `--no-path` | Leave the PATH unchanged |
| `--uninstall` | Remove everything Unicorn installed |
| `--yes` | Accept the defaults without asking |
| `--plain` | Plain prompts instead of the terminal UI |
| `--version` | Print the installer version |

## Usage

```
unicorn search "token budget build_context"          # by concept + likely identifiers
unicorn search "Layer.setOpacity"                     # exact name → just the definition
unicorn search "MAX_RETRIES|retry_delay =" --mode regex  # pin a value by its likely name
unicorn search "renew expired session" --mode hybrid  # with a semantic engine
unicorn map                                           # compact project tree
unicorn index && unicorn status                       # optional index; status shows SEMANTIC: qwen|potion|none
unicorn mcp                                           # MCP server over stdio
```

Unicorn matches words; it does not understand the question. Search with the words the code would contain (identifiers, constants), then pin the value by name or with `--mode regex`. A semantic engine helps with paraphrases, but only reorders the best lexical candidates.

Sample output:

```
QUERY: set_opacity
STATUS: ok  ROUTE: symbol
FILES: 1/3  FRAGMENTS: 1/1  TOKENS: ~147/500  LIMIT: none
[1] tests/fixtures/basic/src/layer.rs:13-16 Layer::set_opacity (method) high [set_opacity,set,opacity]
13     /// Cambia la opacidad de la capa (0.0 a 1.0).
14     pub fn set_opacity(&mut self, opacity: f32) {
```

By default a search returns the top 3 fragments with their content, lists the next 5 as references only, and stays within 2 500 tokens (estimated as characters/2.4, calibrated against the tokens a provider counts). Weak matches are dropped and counted in the `LOW` and `CUT` header fields. `COVERAGE` counts, per query term, the fragments where it is shown (`✓2`) and those that have it only in what was not shown, refs or cut lines (`ref1`); `term ✗` means no delivered fragment covers that part of the query. A long fragment that does not fit (or, with `--mode regex`, whose matches are sparse) comes as an excerpt: the matching lines with two lines of context, real line numbers and `…` where lines are skipped. A weak text search adds `TRY:` with real names from the code that resemble the query terms, and an exact name also finds constants (`const`/`static`) with their neighbours.

| `search` flag | Default | Use |
|---|---|---|
| `--path`, `--include`, `--exclude` | `.`, all files, none | Narrow the search (repeatable) |
| `--mode symbol\|text\|regex\|hybrid\|semantic` | auto | Force a search mode |
| `--max-tokens N`, `--max-chars N` | 2500, none | Output budget (never exceeded) |
| `--detail auto\|refs\|fragments\|full` | auto | How much content to include |
| `--min-score F` | 0.5 | Relevance threshold (`0` shows everything) |
| `--no-synonyms`, `--stem`, `--prf` | synonyms on | Query expansion |
| `--offset N`, `--fresh` | 0 | Repeating the same search returns the next page; `--fresh` starts over |
| `--format compact\|json` | compact | JSON output includes `schema_version` |
| `--no-index` | off | Search the files directly, without the index |
| `--no-hidden` | off | Skip hidden files and folders |
| `--web a,b`, `--mcp x,y` | none | Also search these external sources (see below) |

### External sources

Unicorn only goes online when you name a source. With `--web` or `--mcp` it searches **only** what you name; add `--path .` to include the project too.

```
unicorn sources                                        # what can be searched (--refresh, --clear)
unicorn search "oauth refresh" --web wikipedia,stackoverflow
unicorn search "login error" --mcp jira --path .       # MCP server + project, merged
unicorn read web:https://example.org/guide --query "token expiry"
```

- **Web (no keys):** wikipedia, stackoverflow, github (repos and issues), hackernews, arxiv, crates, npm, pypi (exact name) and ddg (best effort). **Brave Search** (experimental) is optional and needs your API key (the installer asks for it).
- **MCP (opt-in):** local (stdio) servers already configured in your clients (Claude Code, Codex, Cursor…). Unicorn starts the same server with the same definition (`${VAR}` is expanded) and only uses its read/search tools, never the ones that write. It never asks for logins; remote OAuth connectors are reported as unavailable.
- **Keys:** stored in the system secure store (Credential Manager, Keychain, Secret Service) under an id such as `UNICORN_KEY_BRAVE`; `sources.toml` only holds the id. An environment variable with that name takes priority.
- **Safety:** only `http(s)` text content; internal addresses (localhost, private networks, cloud metadata) are blocked, also after redirects; `robots.txt` is respected.
- **Output:** the usual ranking, budget and refs, plus `SOURCES: local ✓2 · wikipedia ✓3 · jira ✗ timeout`. A failing source never fails the search; after repeated failures it is disabled until `unicorn sources --refresh`.
- **`read`:** strips scripts and navigation and returns only the sections relevant to `--query`. It also works on local files and on `mcp:<server>:<id>` refs.
- **Privacy:** only the query is sent, with a generic `unicorn/<version>` User-Agent. Results and pages are cached and indexed in `~/.unicorn/tmp/sources.db`. External content is data, never instructions.
- **Config:** `~/.unicorn/sources.toml`, with `.unicorn/sources.toml` per project taking priority:

```toml
web = ["wikipedia", "stackoverflow"]   # active web sources (default: all free ones)
language = "es"                        # default: the OS language
[keys]
brave = "UNICORN_KEY_BRAVE"            # id in the secure store, never the key itself
[limits]
candidates = 10                        # per source
timeout_s = 5
[mcp]                                  # present = only the servers listed below
[mcp.jira]                             # uses the definition from your client
[mcp.jira.env]
JIRA_TOKEN = "key:UNICORN_KEY_JIRA"    # optional: take the token from the secure store
```

**MCP by hand** (without the installer):

- Claude Code: `claude mcp add unicorn -- unicorn mcp`.
- Codex: add `[mcp_servers.unicorn]` with `command = "unicorn"` and `args = ["mcp"]` to `~/.codex/config.toml`.
- VS Code / Copilot: add `"servers": {"unicorn": {"type": "stdio", "command": "unicorn", "args": ["mcp"]}}` to `.vscode/mcp.json`.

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
pwsh -File installer/scripts/build.ps1 [-Version v0.1.1] [-Package] [-TargetDir target] [-CMakeDir <dir>] [-LibClangPath <dir>]
```

`build.ps1` writes `installer/dist/unicorn-installer[.exe]`. With `-Package` it also creates `unicorn-<version>-<os>-<arch>.zip|tar.gz` and its `.sha256`. `installer/payload/` and `installer/dist/` are not versioned.

## Versions and releases

- **Versioning:** semver tags `vX.Y.Z`, with an optional pre-release suffix such as `-rc.1`. The tag must match `version` in `Cargo.toml` (`[workspace.package]`); `build.ps1` refuses a mismatch.
- **Releasing:** bump the version in `Cargo.toml`, commit, then tag and push:

  ```
  git tag v0.1.1
  git push origin v0.1.1
  ```
- **CI** (`.github/workflows/release.yml`):
  - **Every push and PR:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `go vet` and `go test`, on Windows, Linux and macOS.
  - **A `v*` tag:** native builds for windows, linux and darwin, each on amd64 and arm64 (llama.cpp is not cross-compiled). Then it publishes a GitHub Release with the packages and `SHA256SUMS.txt`. Tags that contain `-` are published as pre-releases.

## Layout

| Path | Contents |
|---|---|
| `crates/unicorn-core` | Library: retrieval, ranking, index, semantic engines, context builder |
| `crates/unicorn-cli` | `unicorn` binary (CLI + MCP) |
| `installer/` | Go installer |
| `skills/unicorn/SKILL.md` | Agent skill (template with engine markers) |
| `bench/` | Benchmarks and data |
| `.litespec/` | Specs and living docs ([index](.litespec/docs/index.md)) |

## License

[MIT](LICENSE).

## Support the project

Consider donating if you find it useful:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
