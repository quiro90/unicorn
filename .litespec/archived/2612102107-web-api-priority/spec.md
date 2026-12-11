# Web API priority and temporary provider penalties

**State:** done. Archived on 2026-12-11 after checking the code. **Explore:** confirmed. Implementation of all three steps and lightweight verification were authorized. All steps are complete.

## Agreement

For text searches, keep three concurrent paths: the intelligent API chain, the search API chain and the available native sources. Within each API chain, try one eligible provider at a time in user-defined order. Stop that chain at its first success. Intelligent success means a nonempty answer. Search success means a nonempty set of search hits, before reading the pages.

Only active API cards can be reordered within their own group in the install wizard and the Manager API settings. Inactive cards sit below active cards and receive no requests. A paused provider stays active, keeps its priority and is skipped until its recorded expiry. Show the reason and expiry date/time. The default failure penalty is 20 minutes and is configurable.

## Continuity

**Extend, compatibility required.** Existing installations and fresh installs use the current priorities when no order is set. Keep existing key lookup, model and endpoint choices. Direct URL reads, native source health rules, ranking, extraction, output budgets and formatting retain their current behavior. Native sources include DuckDuckGo, Wikipedia, Stack Overflow and Hacker News.

## Evidence and acceptance

`sources/answers.rs::configured` and `sources/web/mod.rs::register` resolve the configured priority within each chain. `run/web/online.rs::answer_or_wsm` runs answers alongside web gathering. Both Manager screens use `ProviderRows.svelte`. Reuse those entry points and the persistent source-health store.

With Brave Answers before Gemini and Brave Search before Tavily, two successful Brave calls produce zero requests to Gemini or Tavily. Available native sources still run. Reordering either group changes only that group's sequence. A failed API gives way to its successor and stays skipped on subsequent searches until its penalty expires.

## Implementation index

| Step | Prerequisites | Status |
|---|---|---|
| [01. Ordered API chains](01-ordered-chains.md) | None | done |
| [02. Persistent failure penalty](02-failure-penalty.md) | None | done |
| [03. Manager controls](03-manager-controls.md) | 01, 02 | done |

Targeted Rust, Go and frontend checks passed, including the local request-count and overlap regression and a two-screen drag smoke test. Formatting and diff checks passed. The user requested lightweight checks. Packaging, full workspace verification and latency or quota measurements were outside this run.
