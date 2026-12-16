# 04 · Organize Svelte around the work each screen owns

Original step 5 · [Handoff and verification](README.md) · [Previous, shared rules](03_plan_refactorizar_reglas_compartidas.md)

**Goal.** Make a label change, a conversion, a draft rule and a window operation independently understandable and testable. Keep the existing visual design, keyboard navigation, ES/EN behavior and Wails API. Start with static Advanced text. Avoid a wholesale folder migration or a state library replacement.

## 1. The current boundary

All paths in this plan are under [installer/frontend](../installer/frontend/) unless otherwise stated. The frontend uses Svelte 5 runes and generated Wails bindings. The backend owns OS actions and configuration writes. The CLI and Rust core own search and storage behavior. These are already useful boundaries.

| Current area | Responsibility today | Keep or change |
|---|---|---|
| [src/App.svelte](../installer/frontend/src/App.svelte), `main.ts`, `app.css` | Startup, shell and mode selection, page composition, keyboard handling, window effects and global style | Keep top-level composition obvious. Separate duplicate navigation metadata from rendering. |
| [lib/app.svelte.ts](../installer/frontend/src/lib/app.svelte.ts) | 323 lines at handoff. State snapshot, draft construction, dirty detection, requests, navigation, toasts, operation lifecycle, release, pending changes, events, closing and formatting | Extract deterministic helpers first. Keep one window instance of the coordinating state. |
| [views/Advanced.svelte](../installer/frontend/src/views/Advanced.svelte) | 465 lines at handoff. Bilingual copy, metadata, conversions, grouping, two drafts, save/reset, exit guard, markup and scoped styles | Best first feature to separate. A copy edit currently shares a file with partial save and close behavior. |
| [views/Memory.svelte](../installer/frontend/src/views/Memory.svelte), [Sessions.svelte](../installer/frontend/src/views/Sessions.svelte), [SessionsCloud.svelte](../installer/frontend/src/views/SessionsCloud.svelte) | File relationship exploration, session activation and review, provider management | Preserve distinct flows. Keep shared listing, polling and existing topic/duplicate components. |
| [lib/actions.ts](../installer/frontend/src/lib/actions.ts), `errors.ts`, `filter.ts`, `reorder.ts`, `llama.ts`, `sessions.ts` | Small operations, error display and feature utilities | Reuse these when semantics match. Keep language-specific copy out of data transport. |
| [pending.svelte.ts](../installer/frontend/src/lib/pending.svelte.ts), [release.svelte.ts](../installer/frontend/src/lib/release.svelte.ts), [duplicates.svelte.ts](../installer/frontend/src/lib/duplicates.svelte.ts) | Distinct reactive lifecycles with explicit dependencies | Useful examples of an abstraction with a concrete purpose. Avoid wrapping every simple action in another class. |
| [components](../installer/frontend/src/components/) | Shared controls, dialogs, operation display and feature-specific widgets | Move a widget with a feature only when the ownership is clear and imports are updated. Keep actual shared controls accessible. |
| [bindings](../installer/frontend/bindings/) | Generated service calls, types and events | Keep generated files intact on a frontend-only pass. No duplicate API interfaces or manually copied response classes. |

## 2. First delivery · Advanced without behavior changes

A possible destination is shown below. The first change needs only the text file and its import. Retain the existing view path while the logic is being isolated. If a feature later needs its own folder containing both Svelte and TypeScript files, choose one convention and move all affected imports in a separate pass.

```text
src/
  views/
    Advanced.svelte
    LlamaArgs.svelte
  lib/
    advanced/
      labels.ts
      values.ts
      draft.svelte.ts          optional after tests
    navigation.ts              shared page metadata
    format.ts                  pure formatting functions
    app.svelte.ts              window state and orchestration
```

### 2A. Extract display metadata

- Locate `texts`, `groups`, `units` in Advanced. Preserve every key, ES/EN title and description, group label, icon name, unit and ordering. Use the existing `IconName` type through a type-only import. Keep the maps independent of the global app and the Wails runtime.
- Keep language selection reactive. Store both language strings, then call `app.t` at render time or pass an explicit translator as an argument. Translating at module initialization freezes the initial language.
- Keep current fallback behavior for an unknown key, missing description or unknown unit. The view displays the key when it has no title. Preserve accessibility labels, key text, hints, range and default descriptions, and the memory groups `files`, `recall` and `cloud`.
- Leave catalog values and ordering with Rust. Keep `TABS`, `app.takeTab`, load state, dialogs, save callbacks and local drafts in the component for this slice. Compare both languages before and after. The tab order remains search, web, memory.

### 2B. Extract value operations with tests

Move only operations that can accept plain inputs. Use a type-only import of `Setting` or the minimal fields the function needs. Pass the current value to an extracted range checker instead of letting it reach into the view. When a helper needs only one call and is already obvious, leave it close to the control.

| Helper or operation | Exact behavior worth pinning |
|---|---|
| `shown`, `stored`, `step` | Show byte values and step in KB by dividing by 1024. Store KB as `Math.round(value * 1024)`. Other units pass through. Round-trip 1,048,576 bytes to 1,024 KB and back, and cover a fractional KB input. |
| `slider`, `sliderText` | Weight fields use a slider and display two decimals. Preserve the underlying number. Avoid formatting a value before submission. |
| `setGlobs` | Split on newline, trim individual lines, discard empty entries, keep order. Validate the list length in the UI. Rust validates the actual patterns. Preserve the textarea's current change event. |
| `same`, `outside` | The current comparison uses JSON serialization for numbers and string lists. Array order matters. Range feedback detects NaN, out-of-range numbers, fractional integers and excess patterns. Step and final validation come from Rust. |
| `number`, `tip` | Keep displayed units, empty-list marker, actual key, default value and bounds, including byte conversion. Supply a translator where needed. |
| `visible`, `grouped`, `memoryGroup` | Keep the received order. Adjacent items with the same group form a block. Do not sort by key or merge non-adjacent groups. Memory uses dedicated sections. |

An empty numeric input currently passes through `Number(text)`. The “bad” visual class does not itself block the Save button. Altering either behavior is an interaction decision. Capture existing behavior before proposing improvements. Do not impose new bounds, filter entries differently or normalize user text while extracting a helper.

### 2C. Protect the draft and save lifecycle

The view has **two drafts**. The catalog draft is a `SvelteMap<string, Value>` where `Value` is a number or string list. The session draft contains optional `interval`, `budget` and `whileAway`. A missing draft value and a valid `false` have different meanings. Preserve nullish fallback. The `changes` count compares to saved values. The “changed” badge compares to a default. A saved non-default setting can show a badge with zero unsaved changes.

Trace this complete sequence before moving asynchronous logic.

1. On creation run `load()` and `loadSessions()`. A catalog failure sets `loadError`. A session-status failure sets `sessions = null`. The two requests have distinct errors and availability. Advanced can show the shared catalog even if session controls cannot be edited.
2. Install one page-local `app.guard` through the existing effect. It reports dirty state, saves or discards and clears itself on destruction. Keep the draft scoped to the mounted view. Avoid a singleton that survives leaving the page. Preserve reactivity with `.svelte.ts` only where runes are used.
3. `save()` returns true with no changes and refuses an overlapping save. It sends only changed catalog entries together to `SetAdvanced`. After success it reloads the catalog. It then tries the changed session fields individually in the order interval, budget, while-away, using the existing typed callbacks. Keep the writes sequential. Multiple operations touch the same TOML file and one can reschedule a task.
4. Clear each successful session field independently. Retain a failed field, continue the remaining attempts, refresh session state, aggregate messages into one error toast and return false on a recorded failure. That boolean controls whether navigation or closing may continue. Preserve already successful writes. Avoid parallel saves and automatic rollback.
5. Advanced's inner `attempt` collects failures and runs a success callback. [lib/actions.ts](../installer/frontend/src/lib/actions.ts) exports a different `attempt` that shows a toast and returns a boolean. Renaming the inner helper to describe partial saves can remove shadowing. Substituting the global helper would change error reporting.
6. `discard` clears both local drafts. `resetOne` deletes the local entry and calls reset only when a persisted value differs from default. A successful backend reset calls `load()`, which clears the entire catalog draft. `ResetAdvanced([])` has the wider catalog scope described in [plan 03](03_plan_refactorizar_reglas_compartidas.md). Preserve the confirmation text and the separate session controls.
7. [LlamaArgs.svelte](../installer/frontend/src/views/LlamaArgs.svelte) has its own editor for `[sessions] args`, save, reset-to-calibration and recalibration. It loads `SessionsStatus` itself and refreshes after an operation. Advanced also loads that status. A shared snapshot could avoid a request when both mount, but must keep independent refresh and dirty input behavior. Remember that status may disable sessions in Go. Measure actual calls before combining reads.

**Test before deciding whether to fix.** A successful catalog save followed by a failed reload can set `loadError` without rejecting the save callback because `load()` catches internally. A single-key reset can also clear other unsaved catalog edits after reload. Reproduce these paths with mocked calls, describe the user-visible result and separate any agreed correction from the file move. These are code observations, not results of an interactive reproduction.

Only after tests exist, consider a view-owned `draft.svelte.ts` for changes, save outcomes and discard. Pass the narrow functions it actually needs. Keep confirmation UI, rendering, styles, guard registration and navigation in the view. If extraction adds a second copy of state or a series of forwarding methods, keep the functions local.

## 3. Window state · Extract pure work before reactive coordination

### 3A. Navigation and formatting

- Page identity and order are defined by `Page` and `pages` in `lib/app.svelte.ts`. [App.svelte](../installer/frontend/src/App.svelte) defines the view map and a second label map. [Sidebar.svelte](../installer/frontend/src/components/Sidebar.svelte) independently declares the same ES/EN labels with icons. A small typed `navigation.ts` can own page IDs, order, icons and bilingual labels. Derive `Page` from the ordered IDs or use a checked record. Keep actual Svelte component imports in the shell to avoid a cycle through views importing `app`.
- Preserve home, agents, api, stats, memory, installed, settings, advanced in that order. Ctrl+1 through Ctrl+8 and their tooltips depend on it. Preserve arrow-key focus wrapping, current-page accessibility, busy/dirty dots, setup and foreign-mode exclusions, and suppression when a modal is open. `requestPage` consults the guard. `go` commits an approved transition. `takeTab` consumes the requested tab once with a validated fallback.
- Extract `monogram`, `percent` and number/date/size/duration conversions when they can receive their values explicitly. `fmt` currently reads `app.lang` on each call. Avoid importing the app from a module that the app itself imports. Keep `es-AR` and `en-US`, division by 1,048,576 and rounding for MB, timestamps in seconds, the missing date marker, and the 1,000 ms cutoff for one-decimal seconds. Ordinary progress rounds and caps at 100, with zero for absent totals. Release progress uses a different phase transition.
- Check importers such as [Wizard.svelte](../installer/frontend/src/views/Wizard.svelte), [AgentCards.svelte](../installer/frontend/src/components/AgentCards.svelte), [ReorderList.svelte](../installer/frontend/src/components/ReorderList.svelte), operation widgets, release code and every view using `fmt`. Update actual consumers in the same change. Avoid leaving duplicate exports or an unused forwarding module.

### 3B. Selection draft shared by Agents, API and setup

The main `Draft` is distinct from the Advanced page draft. Follow `resetDraft → #agentsDiffer / #apiDiffers → request → applyDraft → load` and compare the generated [ApplyRequest model](../installer/frontend/bindings/github.com/quiro90/unicorn/installer/models.ts) with [Go newPlan](../installer/backend/plan.go). Good candidates for a single testable selection module are `emptyDraft`, `selectedPaths`, `chosenProfiles`, `differs`, constructing a draft from state, and building the request. Keep a single live draft and derive dirty flags from that same instance.

- Preserve `SvelteMap` and `SvelteSet` for collections updated in place. Copy shortcut options. Reset transient key and reuse choices on a full reset. Never persist entered secrets in storage, the URL, fixtures copied from real state, serialized diagnostics or logs.
- `load(true)` refreshes installed state while preserving selections. The initial load chooses language. Later refreshes must not reset an immediate language choice. A fresh or setup window suppresses the regular installed dirty indicators.
- Agent differences compare selected clients and profile membership. `chosenProfiles` flattens paths only for checked clients in the wizard. `request()` serializes the profiles map and Go ignores profiles of unselected clients. Do not silently make these operations identical.
- API differences compare configured provider order against active priority, a nonblank new key and changed model or URL. Preserve current treatment of reuse and inactive choices. `request()` filters providers in priority order and supplies `reuseFrom`, newly entered key, model and URL. Its `remove` list contains only previously configured names explicitly unchecked. Never infer deletion from the absence of a new key.
- `applyDraft` uses `app.run`, records `Result.next` and reloads after success. Both Agents and API use the same Apply operation. `reapply` uses `load(true)`. Avoid splitting them into independent save workflows.

### 3C. Keep the window lifecycle coherent

| Situation | Existing behavior to protect |
|---|---|
| Mount | `App.svelte` registers listeners, loads state, selects setup and checks for a release. Render modes distinguish uninstalled, missing state/load failure, foreign executable update, wizard and normal navigation. The keyed page remounts when the page changes. |
| Operation | `app.run` refuses a busy window, initializes a fresh operation and records success or error. Logs append and clear ordinary progress. Progress updates the current operation. Release progress has its own event. Preserve `place`, `next` and the difference between inline operations and the wizard. |
| Registering changes | `app.unsaved` includes the shared draft, page guard and pending changes. The shell mirrors it through `SetUnsaved`. The backend's close hook may emit `manager:close-requested`. Keep the binding event path active once per window. |
| Navigate with a dirty page | [UnsavedDialog.svelte](../installer/frontend/src/components/UnsavedDialog.svelte) handles the page guard first. A failed save stops navigation. Changing pages keeps Agents/API choices. Discard on page navigation must not erase the shared draft. |
| Close | A busy operation blocks closing. Flush pending work first. If the flush fails, stay open. For unsaved state, prompt and apply the page guard before the global selection. `closeNow` clears the backend's unsaved flag before `Window.Close()`. Preserve cancellation and errors. |
| Undo | `Pending` allows one deferred change and owns a five-second timer independent of the toast. A repeat flush awaits the in-flight save. Undo or save failure reverts the change. Replacing a toast must not cancel the scheduled write. |
| Release handoff | `Release` handles available, download, prepare, ready and open. At 100% verification and extraction may still be running. A missed or changed prepared file requires download again. A launch exception permits retry with the prepared copy. The unsaved dialog's release branch must launch the update before closing. |

Do not turn navigation, toasts, operation events and closure into independent stores in one pass. Existing `PendingHost`, `ReleaseHost` and `DuplicatesHost` illustrate a small consumer-defined dependency. Extract a new one only when moving a specific lifecycle that can be tested independently. Type-only imports can prevent runtime cycles. A generated binding import wrapper adds value only if it centralizes a real policy. Keep service calls visible otherwise.

## 4. Memory views and existing reuse

- `Memory.svelte` owns the files, sessions and cloud tabs. [Poller](../installer/frontend/src/lib/poll.ts) checks file exploration every second and session processing every three seconds. The file view reloads an open listing when exploration finishes. Destroying the relevant view stops its timer. A refresh refactor must not create extra pollers or leave one running after navigation.
- [ProjectListing](../installer/frontend/src/lib/listing.svelte.ts) already shares paging between files and session topics. Keep page size 25, 200 ms search delay, reset on project/filter change, nonnegative offset and the injected fetch. `close()` currently clears the project and data without canceling the delayed search or invalidating an older request. A useful separate test is to start search A, open B, resolve B, then resolve A. Also close while the delay is pending. If stale results are reproduced, consider cancellation or a request counter modeled on `Duplicates` as a separate correction.
- `Sessions.svelte` updates `app.state.sessionsOn`, uses the first current server or the empty-string download choice, and prefers the in-use model or the recommendation. Keep the download size breakdown, confirmation, cloud reactivation privacy warning, success refresh, model switching and operation placement. A proposed split could separate activation controls from stored-topic review after the simpler Advanced work.
- `Duplicates` shares one analysis and selection across card and modal. It preselects verified groups only, guards against double submission, invalidates late analysis and retains a failed proposal for retry. A new run expires the proposal. Combining zero lines is a valid result distinct from no application. Preserve [SessionsDuplicates.svelte](../installer/frontend/src/components/SessionsDuplicates.svelte) and [SessionsTopic.svelte](../installer/frontend/src/components/SessionsTopic.svelte) behavior. A pending topic edit may revert only the corresponding current topic.
- Both API and cloud screens display providers and reordering. Look at [ProviderRows.svelte](../installer/frontend/src/components/ProviderRows.svelte), [CloudProviderEditor.svelte](../installer/frontend/src/components/CloudProviderEditor.svelte) and [reorder.ts](../installer/frontend/src/lib/reorder.ts). Shared visual controls can stay shared. API uses a global Apply draft. Cloud has its own activation, account, privacy and key operations. Preserve those separate save contracts.

## 5. Test plan and completion

Use the existing [package scripts](../installer/frontend/package.json). [release.test.mjs](../installer/frontend/tests/release.test.mjs) and [duplicates.test.mjs](../installer/frontend/tests/duplicates.test.mjs) use Node tests with Vite, the Svelte plugin, controlled service mocks and SSR. Both load modules by explicit path and intercept exact relative binding imports. Moving a file one level deeper changes those paths. Update mocks together with source imports. Keep injected globals isolated, restore storage and close the Vite server after each suite. Do not add a new testing dependency for these checks.

| Proposed test area | Minimum cases |
|---|---|
| Advanced values and labels | ES/EN switch without remount, unknown key, byte conversion, decimal weights, invalid integer, maximum list length, trimmed ordered globs and catalog group order |
| Advanced draft | Unchanged value, change then revert, false toggle, one failed field among successes, rejected catalog with successful session write, duplicate click, failed reload after save, partial reset with other edits, save/discard on exit |
| Selection | Fresh setup, installed state, nested profiles, provider reorder, existing key preserved, explicit removal only, model/URL changes, `load(true)`, reset and exact request shape using synthetic inputs |
| Navigation and lifecycle | Eight pages and translated names, shortcut order, dirty guard cancel/save/discard, pending flush success and failure, progress separation, release handoff, no duplicate listener registration |
| Memory | Poller stopped after unmount, listing reset, late results, duplicate analysis expiry, retry and pending edit undo. Keep all existing duplicate and release tests passing. |

```text
npm --prefix installer/frontend --offline run check
npm --prefix installer/frontend --offline test
npm --prefix installer/frontend --offline run build
go -C installer/backend test ./...
```

The build regenerates `installer/backend/dist`. Keep it out of version control. For a private frontend extraction, generated Wails files and Rust should be unchanged. Use [common verification](README.md) for additional cross-layer work. SSR tests alone cannot prove focus, client effects or a native close prompt. In an isolated environment, inspect both languages, dark and light themes, keyboard navigation, the minimum 900 × 600 window, narrow controls, modals and error recovery. Avoid real installation, network calls or provider tests. Record any unperformed interactive checks.

**Stop after the selected slice.** Report what became easier to find, how behavior was checked and what still needs a separate decision. Performance, stale-response behavior and visual equivalence need actual evidence before being described as improved.
