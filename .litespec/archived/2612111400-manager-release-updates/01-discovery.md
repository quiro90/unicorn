# Discover an eligible release at startup

Outcome: the installed Manager can announce exactly one downloadable version while the user continues using the window. Prerequisites: none.

- [x] Start one asynchronous check after initial local state loads in `installer/frontend/src/App.svelte`. Scope it to the installed copy with a complete installation and a comparable version. State refreshes, navigation, the wizard, the external update screen, a `dev` build and the scheduled sessions entry point must not initiate checks. Discard a late result if the installation has since been removed.
- [x] Add the release lookup to the Go Manager service. Use the public [GitHub list-releases API](https://docs.github.com/en/rest/releases/releases#list-releases) for `quiro90/unicorn`, with pagination, a bounded request lifetime and no token. Send no project, configuration or installed-version data. Fetch only metadata at startup. The UI must remain usable when offline or rate-limited. On lookup failure leave the indicator hidden and allow a fresh check at the next launch.
- [x] Consider published releases including `prerelease: true`. Skip drafts, bare tags and malformed versions. Select by numeric major, minor and patch independent of publication order or GitHub's Latest label. Use the running Manager's `version` and the existing `versionNumber` / `compareVersions` ordering in `installer/state.go`. The build accepts a suffix and the comparator ignores it: a suffix alone does not make the same numeric version newer. Preserve the full tag for asset matching and display.
- [x] Match the exact uploaded asset `unicorn-<full-tag>-<os>-<arch>.<extension>` for the running target. Windows uses zip, Linux and Darwin use tar.gz, each for amd64 and arm64. Inspect all relevant pages before offering the highest eligible release. If the newest version lacks the right package, the next highest compatible version can qualify only if still strictly newer. Require usable size and SHA-256 metadata for the offered package. Keep the selected release and asset identity in Go for the download step.
- [x] Render the available button directly before the existing local-only pill in `TitleBar.svelte`. Make it reachable by keyboard and exclude it from the draggable area. Use the same message for hover and keyboard focus, localized through the Manager's existing ES/EN mechanism. Spanish example: “Nueva versión v0.5.14 disponible”.
- [x] Update `.litespec/docs/instalador.md` with when GitHub is contacted, what is sent, how release selection works and when the control is hidden.

## Verification

Use a local HTTP server with injectable platform/version inputs. Check `0.5.12 > 0.5.9`, equality, older releases, a higher minor version and a higher numeric version marked as a prerelease. Include a suffixed tag with the same numeric core, a draft and a malformed tag. Put a higher compatible version on page two and a newer incompatible package on page one. Exercise all six asset names, a failed response and an empty result. Check that repeated local state loads produce one lookup, zero asset downloads and no startup dialog.

Go release fixtures cover numeric patch/minor ordering, a prerelease on page two, unavailable assets, drafts, malformed tags, rate limiting, all six platform names and same-core suffixes. TestReleaseServiceHandoff checks one lookup and zero startup downloads. The frontend fixture exercises installed, external and dev entry states and the accessible Spanish label.

Docs: instalador.md records startup scope, data sent, selection and failure behavior.
