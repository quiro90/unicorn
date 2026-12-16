# 02 · Make Manager communication with the Rust CLI explicit

Original step 3 · [Handoff](README.md) · [Go organization](01_plan_refactorizar_backend_go.md) · [Next, shared rules](03_plan_refactorizar_reglas_compartidas.md)

**Goal.** Find the answer to “how does the Manager run Unicorn and interpret process output?” in one place. Keep the answer to “what does this command mean?” in the feature that requested it. Preserve the current integration between Rust core, the Rust command line and the Go Manager.

## 1. Evidence and first move

[Backend memory.go](../installer/backend/memory.go) currently contains two responsibilities. The first part defines file memory types and methods. The second part, starting at `cliJSON` around line 135, implements process execution and decoding for several unrelated features. [environment.go](../installer/backend/environment.go) already injects a `cliRunner` by value. [helpers_test.go](../installer/backend/helpers_test.go) and individual tests replace only the operations they need.

Start with a **same-package extraction** to `installer/backend/cli.go`. No additional Go module, HTTP layer, package dependency, new service or external library is necessary. If plan 01 moved code, search by symbol first.

| Keep with the feature | Move together to the existing executable package's CLI file |
|---|---|
| `MemoryProject`, `MemoryStatus`, `MemoryProgress`, `MemoryRelated`, `MemoryFile`, `MemoryListing` and the public `Memory*` methods | `cliRunner`, `defaultCLIRunner` |
| `memoryJSON` initially, since it supplies the `memory` prefix used by file and session commands | `cliJSON`, `decodeJSON` |
| The command-specific request arguments, response types and domain errors | `runUnicorn`, `runUnicornLong`, `runUnicornFor`, `startUnicorn` |
| Platform-specific launch and termination in [proc_windows.go](../installer/backend/proc_windows.go) and [proc_unix.go](../installer/backend/proc_unix.go) | Their existing references from the default runner. Keep `unicornBin` in [binary.go](../installer/backend/binary.go) as the shared installed-path calculation. |

Move comments with their declarations, retaining the reason for each timeout and detached process. Recalculate imports. At this snapshot the feature part uses `fmt` for pagination. The transport part uses `context`, `encoding/json`, `errors`, `os/exec` and `time`. Keep the function names, signatures, argument order, injected runners and receiver types on the first pass. No Wails change should be necessary. This move alone solves the discoverability problem.

## 2. Execution contracts to preserve

| Mode | Current path | Observable behavior |
|---|---|---|
| Short request | `env.cli.run → runUnicorn → runUnicornFor` | 30-second deadline. Execute `unicornBin(home)` directly with an argument slice, hide the console, return stdout on success. |
| Long request | `env.cli.long → runUnicornLong → runUnicornFor` | One-hour deadline. Calibration and cloud connection tests can exceed the short deadline. Both still return data or an error to the caller. |
| Detached job | `env.cli.start → startUnicorn → startDetached` | Return after successful start and release the process handle. No synchronous wait. Status comes from a later query. Closing the Manager should allow the job to continue. |
| Cancellation | `env.cli.kill → killTree` | Use the running PID reported by the corresponding status operation. Preserve child cleanup for a launched llama server. No running PID means no kill. |
| Synchronous scheduled job | `main → runSessionsOnce` in [sessions.go](../installer/backend/sessions.go) at handoff | Windows `--sessions` launches `memory sessions` without a window, waits for completion and ignores the returned execution error. Preserve the scheduler's lifetime and lack of ordinary request timeout. |

### Output and failure semantics

- `runUnicornFor` creates a context per invocation and defers cancellation. It uses `cmd.Output()`. When the error is an `*exec.ExitError` with stderr, the returned error text is that stderr. Otherwise preserve the process error. Do not merge stderr into JSON, strip prefixes globally, silently swallow failures or change timeout error types as part of the move.
- `cliJSON` runs first and propagates a command error before decoding. `decodeJSON(data, nil)` deliberately ignores the body, even an empty or non-JSON body. A non-nil destination uses `json.Unmarshal`. Keep malformed data as an error for callers expecting content. Preserve zero, an empty list, a JSON `null`, no output and command failure as separate cases.
- `memoryJSON` prepends exactly one `memory`. Keep command arguments as distinct values for spaces, Unicode, paths, glob patterns and JSON. A title starting with a dash uses `--title=<value>` in one argument. Never shell-join a command string. Never log credentials, headers, note contents or raw request objects for troubleshooting.
- Windows `startDetached` first tries a separate lower-priority process group outside the current job, then retries using a fresh command inside the job. Preserve the returned process handle and copied process configuration. Unix uses a new session and a lower priority. Unix cancellation targets the group with a single-PID fallback. The Windows implementation targets the process tree. Keep the OS files and [proc_test.go](../installer/backend/proc_test.go) together.
- The `home` passed to the runner selects the executable. Inspect environment inheritance independently. The production helper does not set an arbitrary test home in the child by assigning this argument. Use fakes for business tests. If an isolated process test is necessary, explicitly set `UNICORN_HOME` for that test and use only a controlled fixture.

## 3. Caller inventory

Read the Go caller alongside the Rust dispatch in [main.rs](../crates/unicorn-cli/src/main.rs), [memory.rs](../crates/unicorn-cli/src/memory.rs), [settings.rs](../crates/unicorn-cli/src/settings.rs) and [apis.rs](../crates/unicorn-cli/src/apis.rs). The command fragments below follow the executable. Each space denotes an argument boundary except where a value itself contains spaces.

### Queries and memory mutations

| Go caller | Command or argument pattern | Keep this interpretation local |
|---|---|---|
| [memory.go](../installer/backend/memory.go) | `memory status`, `memory list --project P --filter F --offset O --limit L` | Status has optional running PID and progress. Listing transmits the empty filter and numeric pagination explicitly. |
| Same file | `memory forget --project P` optionally followed by `--file F` or `--pair A B`, or `memory forget --all` | Only the process result matters to these methods. Keep the exact scope of each mutation. |
| Same file | `memory exclude --project P` with `--undo` when including again, `memory explore` detached | Exclusion polarity and background start are decisions of the memory feature. |
| [sessions.go](../installer/backend/sessions.go) | `memory sessions-status`, `memory sessions` detached, `memory sessions-calibrate --server S --model M` long | The service enriches status and may disable sessions. Calibration interprets trials, warns on individual failures and requires a non-nil chosen result. |
| [sessions_topics.go](../installer/backend/sessions_topics.go) | `memory sessions-list` with the same ordered paging options, `memory sessions-topic --id N` | A missing topic is JSON `null`. Preserve the pointer destination so the UI can distinguish it from a populated topic. |
| Same file | `memory sessions-forget --all` or `--note N`, `--topic N`, `--project P`. Also `memory sessions-exclude --project P [--undo]` | Reject unknown forget kinds before calling the CLI. Preserve an ignored reply when no value is requested. |
| Same file | `memory sessions-edit --topic N --title=TEXT` or `--note N --lines JSON` | Serialize the entire edits array into one argument. An empty line text requests deletion. A successful process with `edited=false` is a localized “no longer exists” error. |
| [sessions_duplicates.go](../installer/backend/sessions_duplicates.go) | `memory sessions-duplicates`, `memory sessions-combine --groups F1 F2 …` | Analysis and combination have distinct outputs. Pass the selected fingerprints in order and return `removed`. Reject more than 1,500 groups before execution due to the Windows command-line limit. Avoid implicit batching that changes atomicity. |
| [sessions_cloud.go](../installer/backend/sessions_cloud.go) | `memory sessions-cloud`, `memory sessions-cloud-test --provider NAME` long, `memory sessions-cloud-resume --provider NAME` | Status is joined to presentation metadata. Validate the name first for a connection test. Preserve `ok`, `ms` and `failure` even when the provider declines a request. A resume failure after a new key is best effort. |

### Configuration, setup and teardown

| Caller | CLI contract | Failure policy |
|---|---|---|
| [advanced.go](../installer/backend/advanced.go) | `settings` returns a JSON array with current values, kinds and ranges | Return errors to the view. An empty catalog cannot stand in for an unreadable configuration. |
| [apis.go](../installer/backend/apis.go) and [state.go](../installer/backend/state.go) | `apis` returns an object with provider rows and file-level diagnostics. `apis --resume NAME` has no required response body. | `readApis` signals unavailability with a boolean. Preinstallation can still display provider cards and apply saved priority. Resume after a new key is best effort. Preserve valid reports carrying a file error. |
| [unicorn_toml.go](../installer/backend/unicorn_toml.go), `writeChecked` | `settings --check CANDIDATE` or `apis --check CANDIDATE` | Validate the adjacent `.check` file before rename. Remove the candidate on failure. Trim surrounding whitespace and the `error:` prefix only at this boundary. A rejected candidate must leave the original file intact. |
| Same file, `resetIncompatible` | `settings --check PATH --compatible`, then the analogous `apis` invocation for existing files | Trim stdout. Only explicit `false` authorizes resetting that file to empty. `true` preserves it. Unexpected text, read failure and command failure are errors. A missing file is skipped. Never equate a validator failure with incompatibility. |
| `restoreSessions` in [sessions.go](../installer/backend/sessions.go) | Raw `memory sessions-status` | Missing CLI response or disabled state skips restoration. Missing prerequisites warn and disable. Valid state reinstalls the saved schedule. The full UI status method would add side effects. |
| [uninstall.go](../installer/backend/uninstall.go), `runningMemory` and `stopProcesses` | Raw `memory status` and `memory sessions-status` decoding only the optional PID | Query both even if one fails. Stop reported processes before home cleanup. A failed kill warns, then the engine shutdown path still runs. Do not call the window's status getter here. |

## 4. Where further consolidation is justified

After the mechanical extraction, look for a correction that would otherwise have to be made twice. Pick at most one of these for a separate change.

1. **Long JSON calls.** `calibrateAndSave` calls `env.cli.long` then `json.Unmarshal`. `SessionsCloudTest` calls `env.cli.long` then `decodeJSON`. A small `cliLongJSON` or a private helper taking the run function is useful if it removes the duplicated execution/error/decoding sequence. Keep the deadline choice visible at each call site. Avoid a boolean mode parameter, reflection or a command registry. Assign decoded values before returning them, then test an actual populated response.
2. **Paging.** `MemoryList` and `SessionsList` currently construct the same four flags. If they must evolve together, a private function returning that argument slice can prevent drift. Keep their commands and result types separate. The UI's chosen page size is outside this helper. The same reasoning applies to exclusion and `--undo` only if the two commands keep the same semantics.
3. **Memory prefix.** Consider a private helper taking `environment` only if restoration and teardown meaningfully benefit from it. Preserve raw status access. Do not instantiate a throwaway `ManagerService`, introduce hidden global dependencies or remove a local decision to tolerate failure.
4. **Other processes.** [diagnostics.go](../installer/backend/diagnostics.go) runs `--version` against a supplied binary with a five-second timeout and returns an empty string on error. [binary.go](../installer/backend/binary.go) runs `engine --stop` with a ten-second timeout, ignores failure and waits 300 ms for shutdown. Both already have injected functions. Keep their separate policies. The OS scheduler, hardware probes, `llama-server --version`, agent CLIs, Manager launch and cleanup are different executables. Do not route them through a helper that always selects the installed Unicorn binary.

## 5. Verification

Start with [memory_test.go](../installer/backend/memory_test.go). Its `fakeMemory.runner` records invocations and indexes replies by `args[1]`. It assumes a memory subcommand. Reusing it unchanged for `settings` or `apis` would index a missing argument. Use a minimal `cliRunner{run: …}` with a recording function for non-memory tests. Some existing fakes populate only one function field. Do not accidentally invoke a nil field or substitute real processes.

| Check | Starting coverage and proposed cases |
|---|---|
| Transport | Add focused tests in `cli_test.go` for exact home and arguments, command error before decode, valid JSON, invalid JSON, empty output with nil destination and a nullable pointer. For long calls use separate spies for `run` and `long`. No real one-hour wait. |
| Memory | Preserve `TestMemoryListAndForgetPassTheirArguments`, `TestMemoryExploreStartsWithoutWaitingAndCancelKillsTheRunningOne`, `TestMemoryCancelWithNothingRunningDoesNothing` and `TestMemoryErrorsFromTheBinaryReachTheWindow`. Add a space-containing path and a non-ASCII filter as distinct arguments. |
| Sessions | Use `TestSessionsEditsReachTheBinaryWithTheirArguments`, `TestSessionsEditOfSomethingGoneIsAnError`, duplicate selection and retry tests, [sessions_test.go](../installer/backend/sessions_test.go) and [sessions_cloud_test.go](../installer/backend/sessions_cloud_test.go). Check a leading-dash title, valid zero removed, unexpected JSON, 1,500 versus 1,501 groups, correct timeout route and provider failure distinct from CLI failure. |
| Configuration | Use [advanced_test.go](../installer/backend/advanced_test.go), [apis_test.go](../installer/backend/apis_test.go) and `TestReplacementValidatesWithIncomingCLIAndKeepsKeys`. Test `true`, `false`, malformed text, a failed executable and a missing file independently with disposable files. Inspect contents after failure. |
| Lifecycle | Preserve `TestReinstallRestoresSessionMemory`, `TestUninstallStopsRunningMemoryAndRemovesALeftoverHome` and `TestKillTreeEndsTheChildren`. Restrict process tests to their own helper subprocesses. |

```text
go -C installer/backend test . -run 'Test(CLI|Memory|Sessions|Cloud|Advanced|SetAdvanced|Replacement|Reinstall|Uninstall|KillTree)' -count=1
gofmt -l installer/backend
go -C installer/backend vet ./...
go -C installer/backend test ./...
```

Review the [common verification notes](README.md) and run the Rust checks if the Rust boundary changed. A pure extraction should leave Rust, bindings, generated events, argument vectors and all current consumers unchanged. Report any retained special path and its reason before considering [shared rules](03_plan_refactorizar_reglas_compartidas.md).
