# Unicorn

English | [Español](README.ES.md)

🦄 **Less tokens. More context. A little magic.**

**Unicorn** (Unified Navigation Indexing, Context Optimization & Retrieval Network) is a **search and context engine for AI agents**. It gives the agent what matters from **your code** and **your documents**, so it spends fewer tokens and fewer turns finding it.

- **The usual tools, ranked:** the agent uses `rg`, `find` or `cat` with the same flags. Unicorn runs the real tool (or its built-in engine if the tool is missing, and for documents and simple PowerShell cmdlets) and puts the most relevant results first, with the code and definitions that help explain them.
- **Documents and archives:** it reads Word, Excel, PowerPoint and LibreOffice files as Markdown, and `.zip`, `.7z` and `.tar.gz` as folders, with nothing extracted.
- **File relations:** it learns which files change or are used together and suggests which ones to check.

> **Experimental (v0.5.21).** The integration may behave differently depending on the client and its version. Verified on Windows. CI builds and tests on Linux and macOS, but it has not been tried on everyday machines.

A real example, shortened:

```
$ unicorn rg relations_mb crates/unicorn-core/src --words "relations space limit forget"
-- high relevance (3 of 15 matches in 5 files):
[1] crates/unicorn-core/src/config/mod.rs:120-128 Memory
…
123-pub struct Memory {
124-    /// Tope de `memory/relations.db` en MB.
125:    pub relations_mb: u64,
…
[2] crates/unicorn-core/src/config/mod.rs:135-140 Memory::default
135-    fn default() -> Self {
136-        Self {
137:            relations_mb: 300,
…
```

## Install

**Via `npx` (requires Node.js 18+):**

```
npx @unicornhub/unicorn@latest
```

Close the agents you want to configure, run the command to open **Unicorn Manager** for your system (published on [npm](https://www.npmjs.com/package/@unicornhub/unicorn) with provenance), and follow the wizard. On Linux, Unicorn Manager requires `glibc`, GTK 4 and WebKitGTK 6.0.

**Or download from GitHub:**

1. Download the package for your system from [GitHub Releases](https://github.com/quiro90/unicorn/releases) and check it against `SHA256SUMS.txt`. `darwin` is macOS, `amd64` is x64 and `arm64` includes Apple Silicon.
2. Close the agents you want to configure, then open `unicorn-manager`. The wizard asks for language, agents and shortcuts.

After installing, open a new terminal and verify with `unicorn admin status`.

Everything is installed for your user only, in `~/.unicorn`, without admin rights. The Manager downloads two embedding models (~318 MB), adds `unicorn` to the PATH, and sets up the skill and the hook of each agent you choose. It is also where you change settings, view statistics, manage file relations, update and uninstall. [Manager guide (Spanish)](.litespec/docs/instalador.md)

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
| View usage | `stats` |

```
unicorn rg decode src/ --words "video frame decoder"    # the pattern finds; the words rank
unicorn rg --words "page bytes default"                 # words alone: Unicorn builds the search
unicorn cat src/layer.rs#set_opacity                    # one definition by name
unicorn cat report.docx --words "2026 budget"           # the parts of the document that answer
```

- **`--words`** says what you are looking for. It adds synonyms and ranks by relevance; unrelated files may be left out, with a note of how many.
- **`--weight`** gives more weight to a folder or a word, without excluding anything.
- **The size adapts:** output grows with the original, up to a ceiling of 5,000 tokens. Small searches are only reordered.
- **What is not a read** (`sed -i`, `find -delete`) runs in the real tool with the same arguments and its output is not ranked. The limits still apply: 20 seconds and 15,000 lines by default (`[run]`).

Full details, in Spanish: [commands and output](.litespec/docs/cli.md) · [file relations](.litespec/docs/memoria.md)

## AI models

Search, reading and file relations use lexical ranking and two Blink embedding models (code and multilingual text), on your machine. Unicorn runs no generative LLM.

## Privacy and security

- **Your code and your file relations stay on your machine.**
- **Unicorn does not hide sensitive files.** If the agent searches or reads a `.env`, a key or a certificate, it sees it as it is. To keep them out while exploring, add them to `[search] exclude`; if the agent asks for them by name, they are still shown. To prevent that, use the agent's permissions.
- **When it goes online:** only when the Manager checks for new versions, downloads one you accept, or downloads the models. The `unicorn` command never does.
- **Permissions are your agent's:** Unicorn does not add its own. In Codex, the hook approves the simple reads it adapts, because Codex requires it in order to change them. A line that expands variables, runs another command or cannot be read with certainty is left as it was.
- **Statistics are local:** counts per project folder and hashes of the search words, never their text or your code. `UNICORN_STATS=0` turns them off.
- **Outputs shortened by the hook** are kept whole in `~/.unicorn/after/`, so the agent can read the rest. Those older than 24 hours are deleted the next time one is saved.

## Configuration

Almost everything can be changed in **Advanced**, in the Manager. You can also edit `~/.unicorn/unicorn.toml`, or `.unicorn/unicorn.toml` for a single project. Everything is optional:

```toml
[output]
max_tokens = 5000        # safety ceiling of any output
[search]
exclude = ["*.min.js", ".git/", ".unicorn/", "dist/"]   # hidden while exploring ("dist/" is an added example)
[memory]
relations_mb = 300       # disk limit of file relations
[semantic]
idle_minutes = 2         # how long the models stay in memory (user file only)
```

Your own `exclude` list replaces the default one. [All the settings (Spanish)](.litespec/docs/cli.md#unicorntoml-config-tipos-en-modrs-capas-en-layerrs-rangos-y-catálogo-en-catalogrs)

## Build from source

You need Rust 1.93+, Go 1.26+ and Node.js 24+. On Linux, also `libgtk-4-dev` and `libwebkitgtk-6.0-dev`.

```
./unicorn_build.ps1          # Windows: unicorn and the Manager, into out/
./unicorn_build.sh           # Linux and macOS
./unicorn_build.sh --test    # checks before building
./unicorn_build.sh --help    # every option
```

If Windows does not let you run scripts: `powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1`.

| Path | Contents |
|---|---|
| `crates/unicorn-core` | Engine: search, reading and file relations |
| `crates/unicorn-cli` | The `unicorn` command and the hook |
| `installer/backend/` | Unicorn Manager (Go and Wails 3) |
| `installer/frontend/` | Unicorn Manager UI (Svelte and TypeScript) |
| `npm/` | `npx` distribution (`@unicornhub/unicorn`) |
| `skills/unicorn/SKILL.md` | The guide agents read |
| `.litespec/` | [Documentation](.litespec/docs/index.md) and specs (Spanish) |

[Changelog](CHANGELOG.md) · [How to publish a release (Spanish)](.litespec/docs/instalador.md#publicar-una-versión)

## License

[MIT](LICENSE).

## Support the project

Consider donating if you find it useful:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
