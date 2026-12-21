# Architecture and coding rules

Start with the behavior that changes. Trace one call from its entry point to the result. Find who owns the decision, which callers need it, and what must stay the same.

## Where code belongs

| Area | Responsibility |
|---|---|
| [Core](../../crates/unicorn-core/src/) | Search, content, ranking, file relations, and their rules. Keep the core independent of CLI arguments, hooks, and Manager UI. |
| [CLI](../../crates/unicorn-cli/src/) | Parse commands and hook input, supply dependencies, invoke the core, and handle process output and exit status. |
| [Manager backend](../../installer/backend/) | Coordinate installation, system integration, and configuration changes. Use the CLI for rules owned by Rust. |
| [Manager frontend](../../installer/frontend/src/) | Own interaction, view state, and presentation. Use the backend for system operations. |

For example, Rust defines the [settings catalog](../../crates/unicorn-core/src/config/catalog.rs). The [CLI](../../crates/unicorn-cli/src/settings.rs) exposes it and validates files. [Go](../../installer/backend/advanced.go) checks changes through the CLI before saving. [Svelte](../../installer/frontend/src/views/Advanced.svelte) uses the catalog for immediate feedback. A range change belongs in Rust.

## Organize by responsibility

- Give each module one reason to change. Name it after the work it owns. Keep its types, rules, and tests together.
- Start with a private function. Split a file when distinct responsibilities become hard to follow. Group related files under their feature and keep the entry point easy to find.
- Keep coordination readable from top to bottom. In [memory](../../crates/unicorn-core/src/memory/), `explore.rs` coordinates an exploration, `history.rs` reads agent histories, `git.rs` reads commits, and `store.rs` saves relations.
- Give each rule one owner. If a correction must reach every caller, share just that decision in the narrowest module they can use. Keep similar code separate when it changes for different reasons.
- Add a configuration option only when users need to choose between supported behaviors. Keep internal details private.

## Choose the simplest useful abstraction

| Need | Choose |
|---|---|
| Repeat one calculation or validation | A named function with explicit inputs and a result. |
| Keep related data valid together | A type that enforces the invariant when created or updated. |
| Replace one dependency, such as the clock or an embedding call | Pass a value or function at the call site. |
| Support interchangeable implementations with the same behavior | A small trait or interface limited to what the caller needs. Test each implementation against the shared contract. |

Inject external dependencies at the entry point. Use a pattern when you can name what varies and what stays fixed. For example, [`PathManager`](../../installer/backend/path.go) lets each platform edit the user PATH while the installer only adds or removes a folder. Keep platform-specific details with the platform. Avoid layers that only forward arguments.

## Keep changes easy to review

- Use descriptive names and short, single-purpose functions. Put the main flow first and details below. Write comments in Spanish to explain why a constraint exists.
- Keep APIs narrow and helpers private. Separate decisions from I/O so rules can be tested with ordinary values. Distinguish an empty result from a failure and handle each where the response is decided.
- Before refactoring, cover observable behavior with focused tests. Check relevant outputs, errors, ordering, limits, and side effects. Keep intentional behavior changes separate.
- Remove obsolete paths and run the relevant [repository checks](../../AGENTS.md#verification). Ask yourself which file would change if the rule changed again.
