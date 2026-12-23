# Changelog

English | [Español](CHANGELOG.ES.md)

## [0.5.21] - 2026-12-23

### Security

- The hook reads each line with the quoting rules of its shell and no longer rewrites what it cannot read with certainty: `$( )`, backticks, `{ }`, comments, PowerShell subexpressions, typographic quotes and redirections next to `cd`. Before, some of those lines counted as simple reads, and in Codex they were approved without asking.
- A `Select-String` pattern with typographic quotes could run PowerShell code. It is now always literal.
- Abbreviations of `git grep --open-files-in-pager` (`--open`) and `tree -R` no longer count as reads.
- Empty or relative `PATH` entries are skipped, so a project cannot supply its own `rg`.

### Fixed

- The command suggested in place of a native search keeps its backslashes in bash (`\bword`).
- A search cut by a limit before finding anything no longer says `no results`: it says it did not finish, and it does not count toward `STOP:`. The notice also names the limit that cut the output.
- Error messages that are not UTF-8 are no longer lost.
- The npm packages can be prepared with the `tar` of Git for Windows.

### Changed

- The built-in search engine (used when the tool is missing, and for documents and simple PowerShell cmdlets) walks folders and reads several files at once, with the same output.
- With `--words` or `--weight`, when a search finds more files than Unicorn ranks (300), it ranks the ones most related by path and matching lines, not the first ones. The built-in engine also reads first the files whose path matches, so the line and time limits leave out the least related. With the real tool installed, the line limit still keeps what the tool returns first.
- The README states the required Rust version (1.93), what statistics and the hook store, and when the network is used.

## [0.5.20] - 2026-12-21

### Added

- Distribution via `npx @unicornhub/unicorn@latest` to launch Unicorn Manager on Windows, Linux (`glibc`), and macOS (`x64` and `arm64`), using per-platform npm packages (`@unicornhub/unicorn-<os>-<arch>`) published with provenance.
- Automated npm publishing in the release workflow (`publish-npm`) and `npm/` test suite (`node --test npm/test/*.test.mjs`) in CI and the build scripts.

## [0.5.19] - 2026-12-20

### Removed

- Session memory, Cloud Sessions, `llama-server` and the Gemma models: `unicorn recall`, the `memory sessions-*` commands, the scheduled task and their Manager screens.
- Web search and reading: `unicorn web`, `unicorn apis`, `apis.toml`, the web cache and the Web Searches page. `curl`, `wget` and `Invoke-WebRequest` are no longer rewritten by the hook, and the agents' native web tools pass through unchanged.
- API keys: Unicorn no longer asks for or stores any key.
- The Installed page.
- In the Manager: the Web Searches step of the installer, the web row in Statistics, the session and web rows in Overview, and the Web and Memory tabs in Advanced (with the `recall`, web, Cloud Sessions and `llama-server` options).
- The `-- session memory: …` line that the hook added when a session started.
- The `dev-pace` and `test-loopback` build features.

### Changed

- Memories is now **File relations**, a single page without tabs.
- Unicorn is described as a search and context engine: it keeps file relations and short-term memory of what each agent already saw, and no session memory or web.
- In Overview, the Blink row opens Advanced › Models.
- Advanced has three tabs: Output, Files and search (file priority, exclusions, no-result searches, semantic engine and file relations) and Models (the Blink models and **Check models**).
- An older `unicorn.toml` that this version does not accept is recreated with the defaults. Nothing is migrated.
- Install and update leave files from older versions untouched. Uninstall offers to delete them with a separate, unchecked box, shown only when they exist. Keys saved by older versions are removed from the system credential manager (service `unicorn`).

## [0.5.18] - 2026-12-15

### Added

- In Memories, you can select several projects and exclude, include or delete them together, in File relations and in Sessions. This replaces the buttons on each row.

### Changed

- Excluding a project from a memory asks for confirmation, because it deletes what was saved.
- The session memory limit is validated like the rest of Advanced: if `unicorn.toml` has another invalid value, it is not saved and the file stays as it was.
- In the code, the Manager is split into `installer/backend/` (Go) and `installer/frontend/` (Svelte). Installation does not change.

### Fixed

- Deleting an excluded project from session memory removes it from the list.
- In Memories, a project's list of topics or files can no longer show another project's when an answer arrives late.
- In Advanced, restoring one option no longer discards the other unsaved changes.
- In Advanced, a saved change no longer stays pending if reading the options fails afterwards.

## [0.5.17] - 2026-12-14

### Added

- `[search] exclude` hides `*.min.js`, `.git/` and `.unicorn/` by default. Exclusions only apply while exploring: a file or folder asked for by name is always shown. Your own list replaces the defaults.
- `unicorn recall` settings, adjustable in Advanced: main points (16) and secondary topics (8).

### Changed

- Searching and reading no longer hide sensitive files (`.env`, keys, certificates): what the agent asks to read comes out as it is. Secrets are only masked in session memory.
- Session memory recognizes more secrets (passwords, keys, cards and bank details) and stops masking code, links, paths and hashes that are not secrets.
- `unicorn recall` returns the points that best answer, complete and from any topic, plus a short list of other topics. Up to 3 topics from other projects come first in that list.
- Exclusions are relative to the project root, also when searching from a subfolder. They also apply to the related definitions, the suggested files, the contents of archives and the output of the agent's own commands. The notice with the number of hidden files is gone.
- In `unicorn recall`, a topic asked for by its exact title comes first. The answer ends with related tags to search with other words.
- `unicorn recall` does not repeat points it recently showed to the same agent.
- Session memory saves notes complete, with no limit on line length or number of lines.

### Removed

- The `topics` and `tokens` settings of `[recall]`. A `unicorn.toml` that still has them does not load.
- The `bench/` benchmark suite and its results. They were from earlier versions and partial; measuring with agents will be redesigned.

### Fixed

- Session memory notes that start in bold no longer lose the opening `**`.

## [0.5.16] - 2026-12-13

### Added

- New Output settings, adjustable in Advanced: minimum (600 tokens), safety ceiling (5,000) and the share of the original given to high-relevance results (40%), the rest (20%) and listings (40%).

### Changed

- Output no longer has a fixed limit of ~1,000 tokens: it grows with the size of the original, between the minimum and the safety ceiling. It is a ceiling, not a target: when little is relevant, less comes out.
- Without `--words` or `--weight`, a search returns the lines reordered, with no code excerpts, plus the related definitions and suggested files.
- `cat` and documents come out whole up to the safety ceiling.
- Web pages return everything that answers, up to the safety ceiling. A short page comes out as its clean text.
- A web API answer can take up to 1,500 tokens (it was 900).
- `unicorn recall` uses up to 1,500 tokens (it was 600). A topic asked for by its title shows up to 25 lines instead of 5.
- The output of an agent's own command is only reordered up to 600 tokens. Above that it is reduced in proportion to its size.
- Grouped listings use the spare room to show more file names per folder.

### Removed

- The `content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor` and `after_trigger` settings of `[output]`, and `content_tokens` of `[web]`. A `unicorn.toml` in the previous format is replaced with the defaults on install.

## [0.5.15] - 2026-12-12

### Added

- **Cloud Sessions** processes session memory with free APIs from Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter and NVIDIA, in the order you choose. The local model is the last resort. It is optional and off by default: once on, fragments of your conversations leave your machine. Use accounts without billing, since a paid one could be charged.
- Session memory lets you choose between Gemma 4 E4B and the heavier Gemma 4 12B. The Manager recommends one for your hardware.
- Session memory also reads conversations from Pi, Cline, Hermes Agent, OpenClaw, VS Code Copilot Chat, DAEX and Zed, and a second Cursor history format.
- **Analyze duplicates** finds repeated topics in session memory. Nothing changes until you apply the merge, which keeps every date and source.

### Changed

- Session memory starts from scratch: the new version does not read notes saved by earlier ones.
- A message that was already processed is not processed again, even if the agent rewrites the history or copies it into another session.
- `unicorn recall` also shows proposals and decisions that changed later. The `--history` flag is gone.
- How long an API pauses depends on the failure: 20 minutes for an occasional error and 24 hours when it is out of quota or rejected the key. Both can be changed in Advanced.
- On uninstall, everything starts checked to be kept, and Cloud Sessions keys are chosen separately from API Services keys.
- Session memory hides more secrets before processing a conversation: Groq and NVIDIA keys, JWT tokens and passwords inside a URL.

### Fixed

- Saving a new key lifts that API's pause right away.

## [0.5.14] - 2026-12-11

### Added

- Hermes Agent and OpenClaw get the skill and the hook in each chosen profile. Hermes asks you to approve the hook the first time you open `hermes chat`; OpenClaw needs a gateway restart, and its session guide needs a permission you grant.
- MiniMax Code (in each profile) and Antigravity get the skill and the hook. They are removed when unselected or on uninstall, without touching other programs' hooks.
- The installed Manager offers newer Unicorn releases with an arrow in the title bar. One click downloads and verifies the package; a second click opens the new Manager to update.
- Uninstall can keep metrics, API keys, memory, models or configuration. Reinstalling reuses whatever still applies.
- The setup wizard asks whether to create the menu and desktop shortcuts.

### Changed

- Manager operations show their progress in their own page instead of a blocking dialog. While one runs, only the actions that cannot run at the same time are disabled.
- Turning off an agent or profile removes its skill and hooks completely. Unicorn no longer leaves `.bak-unicorn` backups.
- The agent guide (`SKILL.md`) is shorter and more direct.
- The Stats page refreshes every 15 seconds while it is open.

### Fixed

- With only named profiles (`~/.claude-work`, `~/.codex-work`, `~/.openclaw-work`), the Manager no longer selects and creates a main profile folder that does not exist.
- The warning about `unicorn` missing from the PATH no longer appears for Claude Code when the install path has spaces: its hooks use the full path.
- Updating no longer fails when `unicorn` or the installed Manager is in use. The old executable is moved aside without closing anything and is deleted silently once it is released.

## [0.5.13] - 2026-12-10

### Added

- Active smart APIs and search APIs can be reordered within their groups in Unicorn Manager. A failing provider pauses for 20 minutes by default. The duration is configurable.

## [0.5.12] - 2026-12-10

### Changed

- `unicorn recall` finds topics by their title and by short queries. It searches every project: the current one first, others marked with `project:`. The `--all` flag is gone.
- `unicorn web` returns more results without API keys. It reads section anchors and preformatted pages, and tells you when an anchor is not on the page.

### Fixed

- The Claude Code hook works in sessions opened before installing Unicorn.

## [0.5.11] - 2026-12-09

### Changed

- In Statistics, you can filter projects by name. The full-width picker accommodates long paths.

## [0.5.10] - 2026-12-09

### Added

- In Memories, you can edit a topic title and correct individual note lines. The Manager lets you undo the change before saving.

## [0.5.9] - 2026-12-08

### Changed

- The CLI and Manager show new savings metrics for agent queries.

## [0.5.8] - 2026-12-08

### Added

- Added support for Zed, DAEX and Pi. Date filters in `unicorn recall` let you narrow a search across saved conversations.

## [0.5.6] - 2026-12-08

### Changed

- The index retries files it could not read. The Manager can resume interrupted installations and keeps API keys when you adjust a provider.

## [0.5.5] - 2026-12-07

### Added

- Short-term memory per agent and project prioritizes files the agent has yet to see. Session memory processes recent conversations first and reserves time for older ones.

## [0.5.3] - 2026-12-07

### Changed

- Updated the layout of Unicorn Manager.

## [0.5.2] - 2026-12-06

### Added

- Unicorn reads Office and OpenDocument files as Markdown. You can also browse ZIP, 7z and tar.gz archives as folders.

## [0.5.1] - 2026-12-05

### Added

- Optional session memory uses Gemma 4 E4B in the background to save notes from agent conversations.

## [0.4.3] - 2026-12-04

### Added

- File memory connects paths through usage and, when Git history is available, through shared changes.

## [0.4.2] - 2026-12-04

### Added

- Unicorn Manager introduces a graphical interface for configuring the engine and agents.

## [0.4.1] - 2026-12-04

### Changed

- Blink refines result rankings by meaning. A local service keeps the models loaded between queries.

## [0.3.1] - 2026-12-03

### Added

- The web search engine combines sources and supports optional providers that answer with citations.

## [0.2.2] - 2026-12-02

### Added

- `unicorn admin stats` displays local statistics. Repeated searches are tracked per project.

## [0.2.1] - 2026-12-02

### Changed

- Agents can use familiar commands such as `rg` and `cat` and receive output in stages.

## [0.1.3] - 2026-12-01

### Changed

- Query output became more compact, with updates to definition and reference searches.

## [0.1.2] - 2026-11-30

### Added

- Agents can list files with `unicorn files` and request a read by location.

## [0.1.1] - 2026-11-30

### Added

- Added experimental support for external sources.

## [0.1.0] - 2026-11-29

### Added

- First version of the search and context retrieval engine for agents.
