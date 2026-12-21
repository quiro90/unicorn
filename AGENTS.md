# AGENTS.md — Unicorn

Keep this guide brief and up to date. All agent-facing content (AGENTS.md, skills, hooks, and search results) must be in English, regardless of the conversation language.

## Project

Unicorn is a search and context engine for AI agents, developed in Rust. It selects and returns relevant original content within a token budget.

- **Search:** lexical ranking, Blink embeddings (code and multilingual text), daemon, and content extraction.
- **File relations:** deterministic associations based on Git changes and file usage. Always active.
- **Integration:** Unicorn Manager (Go + Wails 3) manages installation, configuration, skills, and hooks under `~/.unicorn`.

Unicorn uses no generative LLM.

## Repository

| Path | Responsibility |
|---|---|
| `crates/unicorn-core/` | Core, search, content, ranking, engine, and file relations. |
| `crates/unicorn-cli/` | CLI, hooks, stats, and administration. |
| `installer/backend/` | Manager backend and Wails 3 entry point (Go). |
| `installer/frontend/` | Manager UI (Svelte). Build it before Go to generate `installer/backend/dist/`. |
| `npm/` | `npx` distribution (`@unicornhub/unicorn`): platform launcher, packager, publisher, and Node tests. |
| `skills/unicorn/SKILL.md` | Agent guide: LF line endings, under 450 tokens. |
| `.litespec/docs/` | Living documentation. Start with `index.md`. |
| `.litespec/specs/`, `.litespec/archived/` | Active and archived specifications. |

## Workflow

- Use LiteSpec and its skills for every non-trivial change.
- Update affected documentation within the same change. Describe current behavior and limitations; keep historical decisions in archived specs.
- Explicitly identify pending measurements.
- Prefer Unicorn for code exploration when installed.

## Code rules

- **Authorship:** no signatures, credits, or authorship references to people, tools, agents, or models.
- Follow the [architecture and coding rules](.litespec/docs/architecture.md). Keep each rule in one place and introduce abstractions only for a concrete need.
- **Compatibility:** no migrations, legacy adapters, or defaults for obsolete formats unless explicitly requested.
- **Cleanup:** remove dead code, obsolete flags, and outdated comments within the same change.
- **Security:** Unicorn stores no credentials. Non-read commands pass through unchanged.
- **Diagnostics:** test builds only. May log commands, inputs, and paths. Use only `unicorn_core::dev_log!`.
- **Portability:** Windows, Linux, and macOS. Use GNU/BSD-compatible flags and platform-independent paths.
- **Tests:** test every new behavior. Isolate real user state (`UNICORN_HOME`) and network access (local mock servers).

## Verification

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix installer/frontend ci
npm --prefix installer/frontend run check
npm --prefix installer/frontend test
npm --prefix installer/frontend run build
gofmt -l installer/backend
go -C installer/backend vet ./...
go -C installer/backend test ./...
node --test npm/test/*.test.mjs
```

- Full verification: `./unicorn_build.ps1 --test` or `./unicorn_build.sh --test`. Use `--core` for Rust only.
- Diagnostics: `--debug` (`--dev-log`). Never combine it with `--package`.
- Run long benchmarks only when explicitly requested.

## User authorization

- Ask before downloading anything (name, source, and size) or performing sensitive operations.
- Archive, commit, or push only when explicitly requested.
- Ask about technical uncertainties. Do not make unapproved technical decisions or assume authorization for additional changes. Questions are not requests for implementation.
