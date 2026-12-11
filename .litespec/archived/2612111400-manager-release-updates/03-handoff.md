# Open the downloaded Manager and complete the existing update

Outcome: the second click hands control to the downloaded Manager on Windows, macOS and Linux. Prerequisite: step 02 supplies the prepared executable associated with the verified release.

- [x] Route the second click through the current closing protections in `installer/frontend/src/lib/app.svelte.ts`, `installer/main.go` and `installer/service.go`. Wait for active operations, flush pending quick edits and preserve the existing choices for unsaved drafts. Cancelling or failing to save keeps the current window and starts no child. On approval, continue the original open action exactly once.
- [x] Recheck the prepared file before executing it from user-writable Downloads. If it was removed or replaced, offer to prepare it again from verified content. Launch the expected executable directly by path, outside the installed bin directory. Reuse `environment.launch` / `launchDetached` and the launch-then-close pattern in `AppState.openInstalled`. That existing action opens the installed copy, so its target is appropriate only for the final return after installation.
- [x] Serialize the launch and close sequence, including repeated clicks. On OS launch failure keep the current window open, release the busy state, report the reason in ES/EN and allow retry. On successful process start, let the old Manager close normally without waiting for the new process to exit. Release any operation guard that would veto this authorized close. Use normal process ordering first. Avoid a guessed sleep as a condition of correctness.
- [x] The new process follows `currentState` / `isForeign` into `views/Update.svelte`. The user explicitly presses **Update** there. Preserve `ManagerService.Update`, the installed-version recheck, the existing post-update screen or return to the installed copy, and any next steps that screen must display. Ensure an immediate Update click can complete once the outgoing process releases the installed binary, including on Windows. If native testing exposes a race, resolve that specific ordering issue and repeat the test.
- [x] Update `.litespec/docs/instalador.md` with the handoff, retry, first-adoption behavior and native test status. Regenerate affected Wails bindings using the repository workflow. Run the applicable repository checks including frontend check/build and Go format/vet/tests.

## Verification

**Automated:** inject a launcher that records the target and can fail. Assert no launch on cancelled changes, failed flush or a busy operation; exactly one launch of the prepared external path on approval; close after success only; usable retry on failure. Exercise a file deleted or modified between clicks. Retain `TestClosingWaitsForOperationsAndAsksForUnsavedChanges`, `TestForeignManagerOnlyUpdatesAndCopiesBothBinaries` and `TestReplacementRefusesChangedVersionBeforeWriting` in `installer/service_test.go`. Use temporary user directories, mock credential stores where touched, and a local HTTP server.

**Native acceptance:** use two packaged builds with different matching Manager/CLI versions, a disposable user environment and a local release fixture served to the test build. This exercise must neither publish a release nor update the developer's installation. Start the older installed Manager, use the two clicks, confirm the old process exits and the external window remains usable, then press **Update** promptly. Verify replacement of both binaries, the installed Manager reports the newer version, the expected post-install flow works and the same fixture yields no offer on reopening. Also try cancelling with an unsaved edit and retrying a failed launch. Record OS/architecture, version pair and observed results.

| Native environment | Status at proposal |
|---|---|
| Windows | Pending. First environment available for a real two-window test. |
| macOS | Pending native verification. Required handoff behavior is identical. |
| Linux | Pending native verification. Required handoff behavior is identical. |

Passing mocks or building packages on CI does not establish a native window result. Record unavailable systems as pending in the living documentation.

Automated checks passed. TestReleaseServiceHandoff injects failed and successful launches, changed and deleted files, and busy operations. The frontend fixture drives failed flush, cancelled changes, duplicate clicks, retry, and launch before close. The full Go suite includes existing external update, downgrade and closing tests.

Docs: instalador.md records handoff, first adoption and native verification status. Native acceptance remains open. Windows needs a disposable environment for the production installer PATH, shortcuts and integration writes. macOS and Linux windows have not been exercised.

Excluded at archive (2026-12-11): native acceptance was not run on Windows, macOS or Linux and stays pending in `instalador.md` "Sin verificar".
