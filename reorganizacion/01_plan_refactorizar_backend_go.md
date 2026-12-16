# 01 · Organize the Go backend by responsibility

Original step 2 · [Handoff and verification](README.md) · [Next, CLI communication](02_plan_refactorizar_comunicacion_cli.md)

**Goal.** A maintainer looking for a scheduler rule, a session setting or a model operation should find the owner directly. Start with the largest mixed responsibility that has obvious boundaries. Keep public methods, JSON, Wails registration, storage and the observable order of operations stable. The first change can be limited to [sessions.go](../installer/backend/sessions.go), its persistence helpers and tests.

## 1. Why moving every file into a folder would be expensive

The physical boundary is already in place. The root Go files in [installer/backend](../installer/backend/) share `package main`. [cmd/syso](../installer/backend/cmd/syso/main.go) is a separate command. Moving a Go file into a child directory creates a different package even if the package clause still says `main`. A file in that directory cannot add methods to the parent package's `ManagerService`. A child cannot solve this by importing the executable. Moving the receiver and every related type could change generated module paths, method identifiers and frontend imports.

Use two different tools for two different problems. A same-package file split gives related code a name while preserving access to private state. A child package makes a dependency boundary enforceable when it can accept small inputs, return useful results, and depend only on lower-level code. Inspect the call graph before choosing a directory. Do not export the whole `environment`, duplicate a service or add forwarding methods just to make a proposed tree compile.

## 2. Map of today's code

Paths in the following tables are relative to `installer/backend/`. Each row is a responsibility to investigate. Several rows can continue to share the executable package.

| Area | Source and entry points | Boundary to preserve |
|---|---|---|
| Startup, window and operations | [main.go](../installer/backend/main.go), [service.go](../installer/backend/service.go), [eventui.go](../installer/backend/eventui.go) | `defaultEnvironment`, hidden cleanup and scheduled modes run before normal window startup. One Wails service owns the mutex, update state, unsaved flag and event emitter. |
| External dependencies | [environment.go](../installer/backend/environment.go), `lang.go`, `locale_*.go`, [helpers_test.go](../installer/backend/helpers_test.go) | Keep path manager, home, user home, embedded payload, getenv, models, scheduler, llama, process functions, CLI and agent CLI injectable. Pass just the inputs needed to new pure helpers. |
| Read model | [state.go](../installer/backend/state.go), `diagnostics.go`, `stats.go` | `currentState` assembles selection, profiles, program identity, providers and model size. Diagnostics inspect the installation. Stats aggregate the existing file without writing. |
| Planning and installation | [plan.go](../installer/backend/plan.go), [install.go](../installer/backend/install.go), `registry.go`, `binary.go`, `payload.go`, `replace.go` | `ApplyRequest → newPlan → Plan`. Validate selected names, detected profiles, provider choices and explicit removals before performing writes. Preserve the partial installation marker and recovery flow. |
| Agent integrations | `clients.go`, `profiles.go`, `skill.go`, `hooks.go`, `hermes.go`, `openclaw.go`, `script.go`, `json_edit.go`, `yaml.go` | Detection, per-client destinations, merge, repair and removal are linked. Keep unrelated user entries, manual steps, shared skill destinations, line endings and embedded templates intact. |
| User settings, web services and secrets | [unicorn_toml.go](../installer/backend/unicorn_toml.go), `advanced.go`, `apis.go`, `providers.go`, `keys.go` | Distinguish checked writes from direct edits. Store credentials only in the secure store. Preserve provider stage, ordering and reuse. Only explicitly removed providers lose keys. |
| Memory | [memory.go](../installer/backend/memory.go), [sessions.go](../installer/backend/sessions.go), `sessions_topics.go`, `sessions_duplicates.go`, `sessions_cloud.go`, `schedule.go` | File relations, session activation, topics, duplicates, cloud providers and scheduling have distinct owners. Rust owns memory storage and algorithms. Plan 02 separates process mechanics. |
| Models and hardware | `models.go`, `models.json`, `llama.go`, `llama.json`, [llama_inventory.go](../installer/backend/llama_inventory.go), `hardware.go`, `hardware_*.go`, `archive.go` | Keep verified downloads, catalog order and build selection independent of UI interaction. Preserve ownership checks for removing a managed build or model. |
| Manager releases | `releases.go`, [release_download.go](../installer/backend/release_download.go), `downloads_*.go` | Selecting, downloading, verifying and launching a new Manager are separate from installing its embedded CLI. Preserve release-specific progress, state and hash verification. |
| OS and removal | [uninstall.go](../installer/backend/uninstall.go), `path*.go`, `shortcut*.go`, `selfremove_*.go`, `proc_*.go`, `fsutil.go` | Preserve platform tags and suffixes, preview, data groups, file ownership checks, stopping processes before deleting files and delayed self-removal. |

### Flows worth tracing before rearranging anything

- `ManagerService.Install → run → newPlan → install`. Check downgrade and layout, save keys, install programs, check compatibility with the incoming CLI, write base setup, write and resume APIs, apply integrations, restore sessions, verify models, then mark complete. If a later step fails, some earlier operations already succeeded. The order protects user-entered keys and supports retry.
- `Apply` requires a complete installation. `applySelection` updates keys, APIs and integrations. Keep it independent of binary replacement, PATH, shortcuts and model downloads. `Reapply` calls `Install(appliedRequest(State()))` and is a full repair. `Update` needs a foreign executable, checks versions, replaces programs, validates preserved files, rebuilds the plan from installed state and returns `Result.Reset` and `Result.Next`. It has its own sequence.
- `installIntegrations → installSkills → installHooks → pruneDeselected` protects both newly written and chosen destinations. `detect` also looks outside the registry. Nested profiles use the deepest matching directory, and shared destinations may belong to another selected client. Test installation and removal together when moving these helpers.
- `ManagerService.run` uses `exclusive` with `TryLock`, releases it on every exit and refuses operations during update handoff. `DownloadRelease` and `OpenRelease` have their own use of exclusivity. `closing` cancels without prompting while working, prompts for unsaved changes when idle and otherwise allows closing. Avoid wrapping every service method in `run`. Short calls and background jobs currently have different lifetimes.
- `uninstall` removes integrations, selected credential groups, PATH and the schedule, stops running jobs and the engine, then cleans the home according to `UninstallKeep`. It accumulates failures. `dataGroup` classifies `memory/sessions-setup.json` and calibration logs as configuration even though they live under `memory/`. Keep that distinction in both preview and execution.

## 3. Proposed sequence for sessions

The inspected `sessions.go` has 594 lines. Its size is a symptom. The concrete issue is that setup-file changes, TOML edits, calibration math, model downloads, scheduled execution and the state shown by the window all require opening the same file. The existing `sessions_topics.go`, `sessions_cloud.go` and `sessions_duplicates.go` demonstrate that this can be improved without a new package.

### 3A. First isolated change, persistence

1. Locate all uses of `sessionsSetupRel`, `sessionsSetup`, `sessionsSetupPath`, `readSessionsSetup`, `writeSessionsSetup`, `sessionsConfig`, `readSessionsConfig` and `writeSessions`. Check `uninstall.go`, `install_test.go`, `diagnostics.go`, `state.go`, `llama_inventory.go` and `sessions_cloud.go` as well as the session tests.
2. Add characterization tests for the two storage formats in a temporary home. Exercise absent files, unreadable or invalid data, valid calibration plus an invalid interval, and edits that leave unrelated TOML sections intact. Capture actual behavior for malformed JSON. The current decoder starts with a default, ignores the unmarshal error and can leave partially populated fields.
3. Move those declarations, unchanged, to a sibling such as `sessions_config.go`. Keep setup JSON and the TOML accessors in clearly named sections. Preserve `filepath.FromSlash`, the JSON tags, the `Interval` fallback and the callback passed to `updateUnicornConfig`. Leave scheduler actions, status calls and model downloads outside this file. Keep interval policy where it is until the next small change.
4. `readSessionsConfig` reads only enabled, server and model, returning a zero value on read failure. `writeSessions` uses a read-modify-write operation that preserves unrelated values. It does not call `writeChecked`. Changing validation or error reporting here would change behavior. See [plan 03](03_plan_refactorizar_reglas_compartidas.md).
5. Check imports and run focused tests, then vet and the full Go suite. Compare the service signatures, generated bindings and serialized fixture data. This is a complete first delivery even if every later idea is deferred.

### 3B. Separate scheduling decisions from OS execution

Move `defaultInterval`, `validInterval`, `checkInterval`, `SessionsSetInterval` and `setInterval` near `sessionIntervals` or into `sessions_schedule.go`. Keep [schedule.go](../installer/backend/schedule.go) responsible for OS-specific task setup, removal, existence and generated definitions. Keep `runSessionsOnce` near scheduled execution and preserve the early return in `main`. Choose one owner for interval policy when [plan 03](03_plan_refactorizar_reglas_compartidas.md) is considered.

- Invalid minutes must fail before writing. A disabled installation saves the choice without scheduling. When enabled, save setup first, copy the Manager on Windows, then install the task. A scheduler failure can leave setup updated. Capture this state explicitly before proposing rollback.
- On Windows, the generated task runs the installed Manager with `--sessions` to avoid a console window. XML is UTF-16 with a BOM. macOS uses a user LaunchAgent, Linux a user systemd service and timer. Both invoke the installed CLI. Keep paths with spaces, escaping, cleanup and per-user scope.
- Test with a fake `scheduler.system` and temporary home **and userHome** on all branches. Never register a task or edit the actual user timer directory from a test.

### 3C. Isolate calibration and activation

| Proposed location | Move together | Coupling to keep visible |
|---|---|---|
| `sessions_calibration.go` | `CalibrationTrial`, `calibration`, `blockSeconds`, token estimates, `calibrateAndSave`, `SessionsRecalibrate` | Long-running CLI call, ordered per-trial UI events, selected flags and persistence of the last successful calibration. Keep `valueOr` private and check its use by status before renaming. |
| `sessions_plan.go` if useful | `SessionsPlan`, `PlanBuild`, `PlanModel`, plan method and ranking of found servers | Catalog order, hardware recommendation, presence by reported file size, installed build preference and custom paths. A size check in the plan cannot replace checksum verification during download. |
| `sessions.go` | `SessionsStatus`, `SessionsProject`, `SessionsRun`, status method, enable/disable and restoration flow | Keep the main lifecycle easy to find. Split status further only when it improves the call trace. Cloud labels come from `labelEngines`. |
| `sessions_model.go` if activation remains crowded | `catalogModel`, `catalogServer`, `prepareModel`, `SessionsSetModel`, `SessionsRemoveModel` | Reuse the existing llama catalog, downloader and inventory functions. Keep model selection distinct from deleting an engine build. |
| Existing settings or lifecycle file | `SessionsSetArgs`, `SessionsResetArgs`, `SessionsSetServer`, `SessionsSetBudget`, `SessionsSetWhileAway`, `SessionsRunNow`, `SessionsCancel` | Group the small setters by what they write. Keep run and cancel together. Use the process runner in plan 02. Avoid an extra file per method. |

Treat this table as a menu. Move one cohesive group at a time. Preserve the following behavior with tests before simplifying any flow.

1. **Status has side effects.** `SessionsStatus` reads `memory sessions-status`, merges the saved interval, trials, chosen flags, estimated block duration, model title and last-run engine labels. When enabled with `Missing != nil`, it calls `disableSessions`, sets `Enabled=false` and `DisabledNow=true` after success. It checks scheduling only when enabled and resolves a server only if the file exists. Replacing the raw CLI query in restoration or uninstall with this getter would introduce writes.
2. **Activation.** Validate interval and catalog model before `run`. Ensure layout, reuse or install the chosen build when the server string is empty, otherwise verify the supplied path. Download or verify the model, calibrate and save the chosen flags, write the enabled configuration, then set the interval. If scheduling fails after the TOML write, preserve the reported error and the resulting disk state. Avoid claiming this operation is atomic.
3. **Model changes.** `SessionsSetModel` requires an enabled configuration and a server. Prepare and calibrate the new model before switching the active TOML values. A failed preparation leaves the old model selected. A successful switch keeps its file. `SessionsRecalibrate` currently checks server and model paths in the configuration and replaces custom flags. Preserve the distinction between no chosen flags and an empty slice.
4. **Removal and restoration.** Removing the current model disables sessions and forgets only `model` before removal. Removing an in-use owned build forgets only `server`. `ownBuildDir` rejects an external path. `disableSessions` attempts both a TOML update and schedule removal through `errors.Join`. Normal disable retains notes and settings. `restoreSessions` skips an unavailable CLI or disabled state, warns and disables on missing prerequisites, otherwise reinstalls the saved interval.
5. **Independent settings.** Custom arguments use `strings.Fields`. Reset loads the most recent calibration. Server changes verify file existence. A while-away change preserves other keys. Avoid introducing shell parsing, silent defaults, reactivation or rescheduling for an unrelated setting.

### 3D. Review other real boundaries once sessions are stable

- **State assembly.** In `currentState`, separate provider ordering from key-store and CLI reads. A function receiving the catalog, reported API rows and configured flags can return the ordered states. Keep a stable sort by stage, then reported order, preserving catalog order for missing names. Keep `preinstallPriority` limited to an unavailable CLI before installation. Preserve separate `ApisError` and `KeysError`. Extract profile selection only if useful. Existing `profileStates`, `owningProfile` and `selectedPaths` already express that rule.
- **Version handling.** `versionNumber` and `compareVersions` in `state.go` also serve `refuseDowngrade` and release choice. A private `version.go` is sufficient. If an actual package is needed later, this is a low-coupling candidate for `internal/version` with only parsing and comparison. Preserve `dev`, the optional `v`, numeric comparison, ignored suffix, missing components and unreadable inputs. Keep release-specific tie breaking in `preferredTag` and file identity in `isForeign`. Avoid replacing the current algorithm with a new version policy.
- **Cloud.** In [sessions_cloud.go](../installer/backend/sessions_cloud.go) static labels, quota explanations, URLs and key IDs sit beside CLI decoding, TOML mutation, credential changes and order validation. A private `sessions_cloud_providers.go` can hold the static records and name lookup. Keep status composition and commands easy to inspect. Cross-language ownership is addressed in plan 03.
- **Installation.** If navigation remains difficult, put update orchestration and upgrade checks together, leave common program/base/integration helpers with installation, and keep preview/data grouping close to removal tests. Resist a generic pipeline. The actual sequences differ for good reasons.
- **Models versus releases.** `fetchVerified` already shares a verification concern. `archive.go:extract` expands a llama build including its directory structure. `release_download.go:extractRelease` streams a single expected executable and rejects bad entries. These are different contracts. `insideDir` also serves profiles, inventory and removal. Do not copy it into a proposed archive package.
- **System code.** If an OS-specific family can become a real leaf, move all build-tag variants and native tests together. Inspect references to `hideWindow`, `startDetached` and `killTree` across the executable first. A directory called `internal/system` containing unrelated operations would hide those dependencies.

A possible longer-term map is installation, agents, memory, models, configuration, releases, system integration and CLI transport. Translate a group into an actual subpackage only when it has a small API, isolated tests and no dependency back into the executable. Avoid new `common`, `utils`, `contracts` or `services` directories that merely redistribute names. Keep `main.go`, service registration, `main.version`, embeds and generated bindings stable during these passes.

## 4. Verification and stopping point

Reuse [helpers_test.go](../installer/backend/helpers_test.go) for isolated homes, fake payload and path, [sessions_test.go](../installer/backend/sessions_test.go) for model fixtures, mock scheduler and calibration, [llama_inventory_test.go](../installer/backend/llama_inventory_test.go) for removal and [service_test.go](../installer/backend/service_test.go) for service behavior. Some scenario tests deliberately cross features. Leave those near the entry point. Move private helper tests with the extracted code when practical.

| Risk | Existing test anchors or files | Add a focused case where missing |
|---|---|---|
| Broken activation or restoration | `TestEnableDownloadsTheModelCalibratesWritesTheConfigAndSchedules`, `TestEnableFailsWhenNoConfigurationWorksAndLeavesItOff`, `install_test.go` | Failure after the configuration write, saved interval retained, disabled branch avoids scheduling |
| Lost model or data | `TestChangingTheModelKeepsTheOldOneIfTheNewOneFails`, `TestStatusTurnsItOffWhenTheModelIsMissingAndKeepsTheData`, `llama_inventory_test.go` | Active versus inactive removal, unrelated TOML preserved, missing CLI during restore |
| Changed system effects | `TestSchedulerCommandsPerSystem`, `TestUninstallRemovesTheScheduledTask`, `uninstall_test.go` | Paths with spaces, schedule removal after write error, separation of retained data groups |
| Lost operation guard | `TestOneOperationAtATime`, `TestClosingWaitsForOperationsAndAsksForUnsavedChanges`, `TestReleaseServiceHandoff` | Failure releases the lock, handoff blocks another operation |
| Changed provider, upgrade or integration behavior | `TestCompareVersions`, `TestReleaseSelection`, `TestReplacementValidatesWithIncomingCLIAndKeepsKeys`, `clients_test.go`, `hooks_test.go`, `skill_test.go` | Equal version ties, absent provider rows, shared destinations and nested profiles |

From the repository root with the prerequisites in the [handoff](README.md), a focused first pass can use the following commands. The full suite covers names outside the filter.

```text
go -C installer/backend test . -run 'Test(Sessions|Status|Enable|Changing|Scheduler|WhileAway|Uninstall|Plan|Install)' -count=1
gofmt -l installer/backend
go -C installer/backend vet ./...
go -C installer/backend test ./...
```

**Done for a structural slice** when the original callers resolve, the affected group has a clear owner, signatures and tags match, forced failures have the same observable effects and no public API or generated files changed. Report the actual file moves and remaining candidates. Do not fold a transport rewrite or a new settings contract into this step.
