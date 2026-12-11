# Persistent failure penalty

Outcome: a failed API yields immediately after the failed attempt, and later queries skip that provider until its recorded expiry. Its position and eligibility after expiry are preserved.

- [x] Add a numeric minutes setting to the Rust settings catalog for `unicorn.toml` (proposed key: `web.api_penalty_minutes`). Use 20 when absent. Expose the same unit and default through the existing Advanced settings workflow. Keep request timeouts separate.
- [x] Extend `crates/unicorn-core/src/sources/store.rs` and both API chains to record provider-specific expiry and a safe reason on timeout, rejected credentials, exhausted quota, service/transport failure, or empty/malformed intelligent response. Honor a longer server-requested wait. A successful search with zero hits advances without a penalty. An unreadable result page is not a search provider failure. Keep native source health rules independent.
- [x] Check availability at dispatch, including across CLI invocations. Keep Brave Answers and Brave Search independent. Preserve active penalties across restarts and concurrent updates. Report the reason and expiry through `unicorn apis` for display. Persist no credentials, headers or response bodies in penalty state.
- [x] With isolated state, mock providers and controlled time, verify immediate fallback, zero calls on a second invocation during the pause, and reuse at expiry in the original position. Cover the 20-minute default, a nondefault duration, longer server wait, empty search results and failures from overlapping queries. Update `.litespec/docs/fuentes.md` with the setting, triggers and expiry behavior.

Verification passed with isolated stores and local HTTP fixtures. Unit checks covered 20 minutes by default, a 3-minute override, longer numeric and HTTP-date Retry-After, exact expiry, independent provider IDs, reopening the database and overlapping writers preserving the later deadline. Integration checks covered fallback, skipping during a pause, invalid responses cleared from cache and zero hits without a penalty.

Docs: `.litespec/docs/fuentes.md` documents the setting, triggers, persistent expiry and native health rules.
