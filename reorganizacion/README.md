# Unicorn Manager reorganization

Working notes for the next implementation pass, based on the tree after the physical split on 2026-12-15. The four plans describe **proposed work**. Read the current source before choosing a change. The user wants small, reviewable steps and discretion about which improvements earn their cost. The handoff itself changes documentation only.

## Reading order

| File | Original step | First useful change | Stop and review before |
|---|---|---|---|
| [01 · Go backend](01_plan_refactorizar_backend_go.md) | 2 | Separate session persistence from the service methods in the same Go package | Introducing packages, exporting types or changing Wails ownership |
| [02 · Manager to CLI](02_plan_refactorizar_comunicacion_cli.md) | 3 | Give the existing process runner and JSON helpers their own home | Changing command arguments, timeouts, error policy or cancellation |
| [03 · Shared rules](03_plan_refactorizar_reglas_compartidas.md) | 4 | Trace and test each repeated rule, starting with scheduling intervals | Changing a payload, persisted format, validation scope or reset behavior |
| [04 · Svelte frontend](04_plan_refactorizar_frontend.md) | 5 | Move Advanced display text and pure conversions out of the view | Changing save order, reactive state lifetime, bindings or navigation |

Each plan includes its own starting files, expected behavior, suggested sequence, counterexamples and tests. File names in proposed trees are suggestions. References to existing source use the post-split paths. Search by symbol if an earlier pass has moved a definition. The numbering preserves the original order even though the first pending step is 2.

**Start with 01, section 3A.** It can land on its own. Plan 02 can proceed independently if it retains the same helper signatures. Plan 03 may touch both sides of a contract and needs its own review. Plan 04 can start with presentation alone even if 03 is deferred. Record the actual decision for each candidate, especially any intentionally retained duplication. A broader redesign of the Rust CLI or core is outside these four steps.

## What is already in place

- [Architecture and coding rules](../.litespec/docs/architecture.md) and [repository instructions](../AGENTS.md) describe the working style. These notes are direct handoff documentation. The user explicitly requested this series without the LiteSpec process. No proposal, archive or generated specification is needed.
- [Go and Wails](../installer/backend/) and [Svelte](../installer/frontend/) are siblings under `installer/`. [Design material](../installer/design/) stays separate. [Rust core](../crates/unicorn-core/) owns search, memory and their rules. [Rust CLI](../crates/unicorn-cli/) exposes commands and output. The installed CLI remains the Manager's bridge to those rules. There is no separate HTTP backend to introduce.
- Step 1 relocated 96 tracked files. The check at that time found 93 identical to the previous indexed content. The other three changed the asset embed in [main.go](../installer/backend/main.go), the icon example in [cmd/syso/main.go](../installer/backend/cmd/syso/main.go) and a test path in [skill_test.go](../installer/backend/skill_test.go). Rust hook tests and two Rust comments also refer to the new paths. No business behavior was intentionally changed.
- At handoff the move and earlier documentation edits were uncommitted. Git may show deleted `installer/*.go` and untracked `installer/backend/` together. Inspect `git status --short --untracked-files=all` and the working files before editing. A plain `git diff` can miss the new files. Preserve the move and any subsequent user changes. Do not restore the old layout or include unrelated work in a change.

## Contracts that cross directories

| Contract | Where to inspect | What to preserve |
|---|---|---|
| Go identity | [go.mod](../installer/backend/go.mod), [generated module](../installer/frontend/bindings/github.com/quiro90/unicorn/installer/index.ts) | Module remains `github.com/quiro90/unicorn/installer`. Adding `/backend` changes binding paths and may change method identifiers. |
| UI assets | [Vite](../installer/frontend/vite.config.ts), [Go entry](../installer/backend/main.go), [ignore rules](../.gitignore) | Vite builds to `../backend/dist` with `emptyOutDir`. Go embeds `all:dist`. Keep generated output disposable. Build the UI before Go on a clean checkout. Never put sources in `dist`. |
| Embedded data | [payload.go](../installer/backend/payload.go), [payload instructions](../installer/backend/payload/README.md), [script.go](../installer/backend/script.go), [models.go](../installer/backend/models.go), [llama.go](../installer/backend/llama.go) | Embed paths are relative to the declaring Go package. Track the README, templates and catalogs. Keep generated binaries and build outputs out of source control. |
| Integration templates | [Rust hook tests](../crates/unicorn-cli/src/hook/tests.rs), [Pi](../installer/backend/pi_extension.ts), [OpenClaw](../installer/backend/openclaw_plugin.ts) | These TypeScript files ship to agents from Go. Their language alone does not make them Svelte UI code. Check Rust compile-time includes when moving them. |
| Packaging | [PowerShell](../unicorn_build.ps1), [shell](../unicorn_build.sh), [release workflow](../.github/workflows/release.yml) | Backend working directory, Go module cache paths, Windows resources, `main.version`, payload contents and installable artifact names. Preserve the PowerShell file's existing encoding. |
| Generated Wails API | [service bindings](../installer/frontend/bindings/github.com/quiro90/unicorn/installer/managerservice.ts), [models](../installer/frontend/bindings/github.com/quiro90/unicorn/installer/models.ts), [events](../installer/frontend/bindings/events/index.ts) | Keep service identity, method names, argument order, JSON casing, optional fields, return types and typed events. Compare generated output for intentional API changes. |

For a required binding change, first read the generation instructions in the [Manager documentation](../.litespec/docs/instalador.md). From `installer/backend/` the documented command is `wails3 generate bindings -clean -ts -i -d ../frontend/bindings`. It cleans its destination. Inspect outstanding edits and verify the destination before using it. Avoid hand edits to generated TypeScript. A private, same-package file move should leave the existing API usable without a new binding contract.

## How to make a change reviewable

1. Pick one observed maintenance problem. Trace a real caller to a result and to any writes or events. Identify one owner and a reason for the move.
2. Capture behavior before touching it. Prefer a failing or passing focused test that describes the invariant over testing names or file placement. Reuse existing fakes.
3. Move existing code with its tests and update imports, build references and affected living documentation. Compare signatures and outputs. Separate formatting churn and any logic change from the move.
4. Add an abstraction only if a specific rule must stay identical across callers or a dependency must be replaceable. A file split, a named private function, or a function parameter often suffices. Preserve Spanish comments that explain constraints. Agent-facing documentation stays in English.
5. Recheck the narrow case, then the wider affected suites. Report what changed, tests actually run, failures, pending measurements and unresolved decisions. Leave the next independent step for the user to select. Do not commit, push or archive without a request.

## Verification from the repository root

Use already installed dependencies first. Keep `UNICORN_HOME` isolated in a disposable directory, use `keyring.MockInit()` and local network fixtures, and avoid the real scheduler, user integrations or credentials. Confirm name, source and size with the user before any download. Use cached modules with `GOPROXY=off` and `GOTOOLCHAIN=local` where available. If a dependency is missing, report which check is blocked. Avoid running setup, uninstall or real model calibration against the user machine as a smoke test.

```text
npm --prefix installer/frontend --offline run check
npm --prefix installer/frontend --offline test
npm --prefix installer/frontend --offline run build
gofmt -l installer/backend
go -C installer/backend vet ./...
go -C installer/backend test ./...
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
git diff --check
git status --short --untracked-files=all
```

Use the applicable subset after a small move. Check Rust whenever a CLI contract, build path, template or core rule changes. Follow [repository verification](../AGENTS.md#verification) for a clean dependency install or the full build when applicable and authorized. Avoid long benchmarks unless requested.

**Baseline from step 1 only.** Windows passed Svelte checks, 6 frontend tests, UI build, Go formatting, vet and tests, Rust formatting, Clippy and 816 Rust tests. The Windows release build produced both executables and the embedded UI, CLI and skill were checked. Shell syntax was checked. Tests used the existing frontend dependencies. A fresh dependency install, native Linux and macOS builds, and interactive GUI validation remain unverified. Some Windows sandbox runs blocked link creation, process-tree cleanup or used unusual temporary paths that affected Rust tests. The affected suites passed on authorized reruns. Diagnose any new failure against the current tree before attributing it to the environment. No speed, memory or startup improvement has been measured or claimed.
