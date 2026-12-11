# Offer newer Unicorn releases in the installed Manager

State: done. Explore confirmed and all three implementation steps authorized on 2026-12-11. Archive authorized explicitly on 2026-12-11, with native acceptance left to the user (see Closure).

## Agreement

When the installed Manager opens, offer the highest published Unicorn release with a compatible package and a version strictly greater than the running Manager's. Include releases marked as prereleases. The project publishes improvements and patches in one sequence. The user chose numeric version ordering, a two-click download/open flow in the title bar, the user's default Downloads directory, and the existing installer screen for the final update.

The handoff must work on Windows, macOS and Linux. The user expects to exercise the two real windows on Windows first. Keep the other two native handoff checks explicitly pending until run.

## Existing contracts

- **extend / compatibility required:** extend the installed Manager's Go/Wails service, Svelte title bar and ES/EN strings. Preserve ordinary startup, state refresh, the window's close guards, and manual installation from a downloaded Manager.
- **preserve / compatibility required:** keep the published package layout, embedded CLI, installed layout, external Manager update screen, version check before replacement, and post-install actions. No release channel, installation migration or CLI change is needed.
- The published `v0.5.12` release has six assets named by version, OS and architecture, plus `SHA256SUMS.txt`. GitHub supplies asset size and SHA-256 digest. The package holds the Manager executable and documentation. See [public release](https://github.com/quiro90/unicorn/releases/tag/v0.5.12), `.github/workflows/release.yml`, `unicorn_build.ps1` (`Resolve-Version`, `New-Package`), and `installer/payload.go`.
- The running Manager already has a build-time version. The foreign Manager separately reads the installed CLI version when deciding whether to offer Update. See `installer/main.go`, `installer/state.go` and `installer/frontend/src/views/Update.svelte`. Keep those two comparisons at their respective entry points.

## End-to-end acceptance

1. A first adopter who manually installs the feature in, for example, `0.5.13` sees no arrow for `0.5.9`, `0.5.12` or `0.5.13`. When `0.5.14` or `0.6.0` is published for the device, one arrow appears immediately left of **Solo local / Local only** and offers the highest eligible version. Versions are examples, not release dependencies.
2. One click downloads the selected package, reports actual progress in the circle, verifies integrity and prepares the new Manager outside the installation. Only then does the ready indicator pulse and its tooltip invite a second click.
3. The second click honors pending work, launches the prepared Manager once and then closes the old window. The user presses **Actualizar / Update** in the downloaded Manager. A failed download or launch leaves the installed Manager usable with an actionable error.
4. Verify with local fixtures, independently of the next public release. The Windows native test covers the entire transition back to the updated installed Manager. Record the native result separately for each OS.

## Implementation steps

| ID | Outcome | Prerequisite | Status |
|---|---|---|---|
| 01 | [Discover the highest eligible release and show the arrow](01-discovery.md) | None | done |
| 02 | [Download, verify and prepare the external Manager](02-download.md) | 01 | done |
| 03 | [Hand off to the new window and verify installation](03-handoff.md) | 02 | done (native acceptance excluded) |

Verification on Windows amd64: Wails generated the service bindings and four typed events. gofmt, go vet ./..., go test ./..., npm ci --offline (user cache), npm test, npm run check (zero errors and warnings), and npm run build passed. Metadata and downloads used local HTTP fixtures in tests. Repository-wide Rust checks are outside the changed Manager module. Native Windows two-package acceptance is pending a disposable user environment. macOS/Linux native checks and actual startup/check timing remain unmeasured. No release was published.

## Post-review changes (2026-12-11, user-requested)

Quality review applied without changing agreed behavior, plus two decisions the user made:

- Go: `eventReleaseProgress` constant; `eventUI.progress` routes only progress to the release event (logs stay on `manager:log`); `ManagerService.exclusive` shared by `run`, `DownloadRelease` and `OpenRelease`; `findRelease` split into `fetchReleases` / `fetchReleasePage` / `bestRelease` / `releaseAssetName` / `usableAsset`; same numeric core prefers the unsuffixed tag (`preferredTag`); `extractRelease` split into `extractZipEntry` / `extractTarEntry` with `releaseEntry`; `fetchVerified` checks size before SHA-256. The `"prepare"` progress label was removed: the window shows preparing once progress reaches the total.
- Frontend: release state moved to `lib/release.svelte.ts` (`Release`, host pattern like `Pending`).
- User decision: during an action only what is not allowed is disabled, with the existing look and no blocking full-window dialogs. `app.busy` (operation or release in progress) disables the close button and every control that starts an operation; one shared notice (`#refuseWhileBusy`) covers requests that still arrive.
- User decision: Apply, Reapply, Uninstall, Check models and Download llama.cpp run inside their page (`OperationInline`, now with next steps). `OperationModal` and `Modal`'s `closable` were removed. Closing with unapplied changes and choosing Apply goes to that page first.
- Alt+F4 during a release download keeps the existing silent veto in Go (`TestClosingWaitsForOperationsAndAsksForUnsavedChanges` retained).

Checks after these changes: `gofmt -l .` empty, `go vet ./...` and `go test ./...` OK in `installer/` (new `TestReleaseSameCorePrefersFinal`, `TestReleaseProgressUsesItsOwnEvent`; `TestDownloadWithWrongSHA256LeavesNothing` uses same-length content so it still exercises SHA-256). `npm run check` (0 errors, 0 warnings), `npm test` and `npm run build` OK; the frontend fixture also covers close and run refused while downloading. No Wails binding change. Rust untouched by this change.

## Closure (2026-12-11)

Docs: `.litespec/docs/instalador.md` (startup check, selection and tie-break, download and handoff, operations inside their page, `app.busy`, Sin verificar), `.litespec/docs/estado.md` (Manager downloads), `.litespec/docs/index.md` (pending native handoff), `README.md` and `README.ES.md` (update arrow and what is sent to GitHub).

Exclusion: native acceptance (step 03) was not run on any OS and is not marked complete. It stays pending in `instalador.md` "Sin verificar" and in the index, for the user to run with local release packages. The real-window check of inline operations and disabled controls, and actual startup/check timing, are also unmeasured.

Archived with explicit authorization.
