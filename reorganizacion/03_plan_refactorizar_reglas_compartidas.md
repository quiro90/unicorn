# 03 · Give shared decisions a clear owner

Original step 4 · [Handoff](README.md) · [CLI contract](02_plan_refactorizar_comunicacion_cli.md) · [Next, Svelte](04_plan_refactorizar_frontend.md)

**Goal.** When one rule changes, make it clear where to edit it and which consumers must follow. Inspect each candidate independently. The current values below are evidence from the source, not a request to change product defaults, models or limits. For any change across a process boundary, agree on the resulting contract first. A useful first delivery can be tests plus a local reduction in duplication.

## 1. Decision map

| Rule | Observed copies or consumers | Proposed owner | First safe action |
|---|---|---|---|
| Scheduled intervals and default | Go scheduler and saved setup, Svelte list and two fallback literals | Manager backend | Co-locate Go policy and test current scheduling before removing UI literals |
| Session storage range | Rust validation and message, Go setter, Svelte number field | Rust configuration | Derive the Rust diagnostic from the existing range and test exact edges |
| Typical block estimate | Rust choice of flags, Go estimate for display | Rust owns model selection. Manager owns the recommendation shown to a user. | Characterize both missing-measurement policies before sharing arithmetic |
| Cloud and web provider metadata | Rust catalogs, Go static cards, stored key identifiers and status mappings | Rust owns supported behavior. Go owns installation, help and secure-store integration. | Check catalog agreement without exposing any credential |
| Advanced field metadata | Rust catalog, CLI response, Go type conversion and UI copy | Existing Rust catalog for configurable values, frontend for presentation | Preserve the current catalog, validation and reset boundary |
| Matching numbers in unrelated features | File memory limit, session limit, elapsed seconds, timers | Their respective features | Leave them independent |

The key question is whether a correction in one location must always change the others. The UI can format, display immediate feedback and present a choice. The component performing the write must still enforce its own contract when called directly.

## 2. Existing pattern to reuse

Trace a normal setting such as `output.max_candidates` before designing a new path.

1. [config/catalog.rs](../crates/unicorn-core/src/config/catalog.rs) defines `BOUNDS`, `Config::numbers`, `Bound::fits_step` and `catalog`. The catalog zips bounds, defaults and current values in order. It inserts the string list `search.exclude` after the noise group. [config/layer.rs](../crates/unicorn-core/src/config/layer.rs) applies validation. Check the tests for ordering, grouped keys, step sizes and edge values before changing the list.
2. [CLI settings.rs](../crates/unicorn-cli/src/settings.rs) uses `Config::load_user` for the catalog. `settings --check FILE` parses the supplied user configuration. `--compatible` answers a different installation question, described in [plan 02](02_plan_refactorizar_comunicacion_cli.md).
3. [advanced.go](../installer/backend/advanced.go) decodes `Setting` with key, tab, group, unit, kind, min, max, step, default and value. `changeAdvanced` builds the allowed-key map, reads the TOML, applies the requested change and hands the result to [writeChecked](../installer/backend/unicorn_toml.go). `tomlValue` converts JSON numbers to TOML integers only when integral, keeps floats and checks list element types. Unknown keys are rejected.
4. [Advanced.svelte](../installer/frontend/src/views/Advanced.svelte) supplies ES/EN labels, display units, controls, draft management and immediate feedback. Rust still validates the stored values, including valid steps and patterns. Maintain the difference between a warning in the UI and a rejected write.
5. `ResetAdvanced([])` removes **all keys known to the catalog** and prunes empty sections. A selective reset removes only the requested keys. The window tells the user that interval, session budget, while-away behavior and llama-server settings are kept. Inserting a new key in the catalog silently changes what a reset can delete.

Useful precedent in [config/tests.rs](../crates/unicorn-core/src/config/tests.rs) includes `every_number_has_a_bound_and_the_defaults_fit`, `every_bound_accepts_its_edges_and_rejects_outside`, `the_catalog_lists_every_setting_with_default_and_value`, `every_value_goes_in_its_step` and `each_group_of_the_catalog_is_one_block`. Do not build a second schema for the same fields or duplicate a test that already covers the invariant.

## 3. Candidate A · Scheduled intervals

**Observed.** [schedule.go](../installer/backend/schedule.go) declares `sessionIntervals = []int{5, 15, 30, 60}` in minutes. [sessions.go](../installer/backend/sessions.go) defines `defaultInterval = 15`, `validInterval`, `checkInterval`, saved setup fallback and the scheduling methods. [lib/sessions.ts](../installer/frontend/src/lib/sessions.ts) exports `SESSION_INTERVALS`. [Sessions.svelte](../installer/frontend/src/views/Sessions.svelte) initializes `interval` to 15 and assigns `status.interval || 15` on refresh. Advanced and Sessions import the same frontend list. The selected interval is stored in `memory/sessions-setup.json`. It controls an OS task, so Rust's search configuration has no role in choosing the list.

**Incremental proposal.**

1. Group the Go default, list and membership check. Ensure the default is a valid member, choices are distinct and display order stays stable. Keep localized errors based on that same list. See [plan 01](01_plan_refactorizar_backend_go.md) for disabled and enabled behavior.
2. If only a local cleanup is approved, keep the existing frontend list and define the default beside it once. This still leaves a Go/TypeScript copy. Record that limitation and stop there.
3. If an API change is justified, both screens already request `ManagerService.SessionsStatus()`. Consider adding the choices to the Manager's enriched response, populated by Go after the Rust query. Return a copy of the slice. Use the validated effective `interval` from setup for the current selection. A separate default field is useful only if a screen truly offers “restore default” or needs the default without a current value. Avoid exposing a second service method just for a list both views already load.
4. Resolve the initial loading state explicitly. `Sessions.svelte` can have a local selection before activation. Keep controls disabled or unpopulated until valid choices exist if that interaction change is agreed. Preserve the selected value and the current refresh behavior. Handle load errors explicitly. Avoid converting an absent field or zero to a silently invalid scheduled value.
5. After a contract decision, regenerate bindings as documented in the [handoff](README.md), review the exact model change, update both views and remove superseded literals and imports. Keep `engineNames` and `skipReason` in `lib/sessions.ts`. Do not remove the file merely because the interval list moved.

**Tests.** Exercise all allowed values and at least one intervening value such as 10. Reject invalid input on enable and on change before any write. Test missing setup, invalid interval, saved 30 with calibration retained, and a changed interval while disabled, enabled and during scheduling failure. Inspect the generated Windows task, Linux timer and macOS plist with injected fakes. In the frontend, supply an unusual list through a fixture to prove both views actually render backend data and submit a number. Avoid a test that passes only because its fixture reproduces a hardcoded list.

## 4. Candidate B · Session storage budget

**Observed.** [config/mod.rs](../crates/unicorn-core/src/config/mod.rs) defines `SESSIONS_MB = 300..=3072` and the session default of 500 MB. [layer.rs](../crates/unicorn-core/src/config/layer.rs) checks that range and independently spells out both endpoints in the diagnostic. The Go setter checks `sessionsMinMB` and `sessionsMaxMB` and writes `[sessions] budget_mb` through `writeSessions`. Advanced repeats both limits in `SESSION_BUDGET`. [Rust session status](../crates/unicorn-core/src/memory/sessions/run/mod.rs) currently reports the effective `budget_mb` and `while_away` without the allowed range. The CLI serializes that status in [memory.rs](../crates/unicorn-cli/src/memory.rs).

**Low-risk start.** Format the existing Rust error from `SESSIONS_MB.start()` and `.end()` while preserving its exact English text. Add tests for 299, 300, 3072 and 3073 MB, default 500 and invalid data types. Keep project-file rejection of `[sessions]` and `[sessions_cloud]`. Only the user file may select executables and cloud behavior.

**Decision before crossing layers.** Choose the smallest approach compatible with the intended API and failure modes.

| Option | Benefit | Cost or decision required |
|---|---|---|
| Keep copies temporarily with a contract test | Minimal production diff and no runtime dependency change | Retained duplication. A useful test must compare consumers to the real owner, not another independent fixture of literals. |
| Expose Rust range metadata in the existing session status and forward through Go | The window already loads status and can derive input bounds from it without affecting Advanced reset | Changes the status JSON and Wails model. Decide how direct calls to `SessionsSetBudget` validate without relying on a previous UI read. Avoid an extra database status read for each validation without reviewing cost and side effects. |
| Use dedicated settings metadata or checked candidate validation for the setter | Rust can decide validity without a copied Go range | A new metadata command or mode needs a real consumer. `writeChecked` validates the entire file and requires a working CLI. This can reject edits currently allowed and change localized error text. It also uses an adjacent `.check` path. Inspect concurrent saves and error cleanup. |

**Recommendation.** Start with the diagnostic and characterization tests. If cross-language work is selected, keep the special controls outside the resettable catalog. Use the existing status channel for display metadata where practical. Review the actual write path separately. A field shown in the UI cannot replace validation on a direct Wails call. If the intended validation would add a CLI dependency to a previously local setter, present that trade-off before implementation. Avoid a global cache or an extra `SessionsStatus()` service call that may disable the feature. A raw CLI query and a Manager status request have different effects.

**Regression cases.** Confirm failed edits leave the file intact. Preserve unrelated TOML values, interval, model, custom flags, cloud configuration, disabled state and last calibration. Exercise both languages, both endpoints, out-of-range values and the existing UI feedback for non-integers. Test a catalog reset with session-specific settings present. `memory.relations_mb` is file memory, with a different range of 300–1024 MB and a default of 300. Its existing catalog row and [Memory.svelte](../installer/frontend/src/views/Memory.svelte) have a separate purpose. The 300-second slow-model threshold is another independent decision.

## 5. Candidate C · Calibration and the meaning of a missing measurement

Read [calibrate.rs](../crates/unicorn-core/src/memory/sessions/calibrate.rs) alongside Go's `calibration.blockSeconds`, `calibrateAndSave` and `SessionsStatus`. At handoff the Go comment names `BLOCK_IN` and `BLOCK_OUT`, while the Rust implementation uses literals inside `choose`. Search for the expression itself. The Rust probe uses 3,000 words and 64 output tokens. Those are measurement inputs, separate from the estimate for a typical block.

| Input | Rust `choose` | Manager `blockSeconds` |
|---|---|---|
| Successful trial, read 100 tokens/s and write 5 tokens/s | Score of 150 seconds, from `450 / 5 + 6000 / 100` | 150 seconds if flags equal the chosen arguments |
| Read absent, write 5 | Uses 1.0 for the missing rate. The successful trial still participates. | Unknown estimate, represented by zero when no matching fully measured trial exists |
| Zero or negative rate | Clamps the rate to at least 0.1 for selection | Requires both measured rates to be positive |
| Failed trial | Ignored when choosing the fastest working option | Ignored even when flags match |
| No successful trial | `chosen = None` | A nil choice is an activation error. Keep the last successful setup intact. |

Preserve the Rust ladder order, tie behavior and selection among successful trials. Go matches the chosen arguments using ordered equality. The Manager uses an estimate strictly greater than 300 seconds to suggest the lightest catalog model when the current one is heavier. An unknown or exactly 300-second estimate must not trigger the suggestion. A manually configured model outside the catalog has no such catalog label. The UI formats minutes separately.

**Suggested sequence.** Correct stale source references when editing this code. Name the two weights in Rust if that makes their shared meaning explicit. If eliminating the Go formula is worth a contract change, Rust can compute an optional display estimate for the selected successful trial using the current positive-measurement requirement. Keep the selection score and display estimate distinct. Verify serialization through CLI, Go JSON decoding, `memory/sessions-setup.json`, restart, `SessionsStatus.block_seconds` and recalibration. An absent estimate in a previously saved calibration creates a real persistence decision. Establish the expected restart behavior before changing the file shape. Do not silently add migrations, compatibility adapters or a second fallback formula. Retain the existing implementation when the storage cost outweighs the improvement.

**Tests.** Extend `the_fastest_working_configuration_wins`, `TestStatusProposesTheLighterModelOnlyWhenTheHeavyOneIsSlow` and calibration failure tests with the rows above, ties, unmatched flags, no chosen trial and exactly 300 versus above 300 seconds. Verify the last successful calibration and interval survive a failed replacement. Use deterministic fixtures. No model download, GPU benchmark or real conversation is needed.

## 6. Candidate D · Provider catalogs and settings

- [Rust cloud catalog](../crates/unicorn-core/src/memory/sessions/cloud/catalog.rs) defines runtime provider names, auth identifiers, recommended and alternative models, pacing, request limits and classifiers. [cloud/mod.rs](../crates/unicorn-core/src/memory/sessions/cloud/mod.rs) builds status. [Go cloud cards](../installer/backend/sessions_cloud.go) include the six names at this snapshot, matching secure-store identifiers, help, quota descriptions, privacy notes and links. Go maps the CLI rows by name in the order received. An unknown name currently fails lookup. The static cards are still needed for key handling and human-facing explanations.
- The Cloudflare configuration selector `gpt-oss` is repeated in Go and Rust. It differs from the API model ID `@cf/openai/gpt-oss-20b`. Preserve that distinction. `needs_account` in the CLI becomes `needsAccount` in the view model. Keep other JSON casing, account validation and localized provider errors intact.
- [CLI apis.rs](../crates/unicorn-cli/src/apis.rs) exposes API stages, recommendation, model, URL, problems and pause information. [providers.go](../installer/backend/providers.go), [apis.go](../installer/backend/apis.go) and [keys.go](../installer/backend/keys.go) support the wizard before an installed CLI is available. The Go provider catalog can still be necessary for first installation, explicit removal and key reuse. Preserve the distinction between `answer` as a stage and `answers` as a priority group.
- Prefer a focused agreement test or fixture derived from the actual catalog before changing production ownership. Check missing, extra and duplicate names, supported alternatives, lookup IDs and order. A Go mock generated solely from the Go list cannot detect Rust drift. Avoid parsing Rust source with a regular expression, querying real providers, sending conversations or exposing credentials in CLI output. If an identifier comparison needs a new build-time dependency, weigh it against the small list before adding one.
- Keep cloud and web key spaces separate even when a vendor overlaps. In cloud save, validate Cloudflare settings before storing a new key. An empty key retains the stored one. Resume after a new key is best effort. Deactivation retains the key. A failed key deletion keeps the provider active. A reorder must keep exactly the same active members. Disabling session memory must preserve the saved cloud choice and privacy warning on reactivation.

Start with [sessions_cloud_test.go](../installer/backend/sessions_cloud_test.go), [apis_test.go](../installer/backend/apis_test.go), [advanced_test.go](../installer/backend/advanced_test.go), [keys_test.go](../installer/backend/keys_test.go) and `TestResolveProvidersOrderAndReuse`. Use the mock keyring and local fixtures. External provider facts and quotas have not been remeasured. This plan concerns contract ownership only.

## 7. Acceptance for one rule

Record the owner, the remaining copies and their reason, example input and expected result, all changed wire or storage fields and the decision on reset/error behavior. Run the applicable Rust, Go and frontend suites from the [handoff](README.md). For a changed contract test the producer, decoder and rendered consumer with the same meaning, including null and failure paths. Compare generated bindings and update affected living documentation. Avoid coupling unrelated rule changes into a single review. Measure extra process calls, if any, before making performance claims.
