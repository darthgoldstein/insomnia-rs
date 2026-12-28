# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/) from `0.1.0`.

## [Unreleased]

### Added

- WebSocket and gRPC request types (unary and server-streaming gRPC), with a Proto tab and method picker.
- WebSocket binary messages (hex input), ping, subprotocol logging, message history, and a per-request TLS switch.
- A binary file request body that streams from disk, with `curl --data-binary @file` export.
- URL pills for `{{ var }}` and `{% tag %}`, with autocomplete from the environment.
- Nested sub-environments ("Nested in…", loops refused) and per-folder environments.
- Secret masking of environment values named like token, secret, password, key or credential, in the timeline and the sent body.
- Quick Open (⌘P) to find a request by name or URL.
- Moving a folder or request to another collection.
- Open tabs are kept per collection and restored when it is reopened.
- Save Response As… and Copy Response Headers; the Console tab shows the request as sent and the response body.
- A PDF response notice with a save button (PDFs are not rendered).
- Per-request "Verify TLS certificate" switch for HTTP(S) requests, as well as WebSocket.
- Interface zoom (70–200 %) in Preferences; a proxy address may include `user:pass@`.
- Keyboard shortcut overrides in `settings.shortcuts`.
- Collection runner, mock server, Git sync via the `git` CLI, and CA and client certificates (PEM).
- Crash report written to the app directory on panic.
- Release workflow that builds a universal macOS disk image, a Windows installer for x86-64 and ARM64, Windows portable
  zips, and Linux `.deb`, `.rpm` and AppImage downloads for x86-64 and ARM64, with SHA256SUMS, onto a draft release.
- A check for a newer release on GitHub at startup, shown in the status bar; Preferences can turn it off.
- A portable mode: a copy with a file named `portable` beside it keeps its data in a `data` folder there.
- Nightly workflow: fuzzes each `fuzz/` target, runs `cargo update` and the full tests, and reports outdated dependencies.
- Secret scanning: `.gitleaks.toml` (test fixtures allowlisted), `gitleaks protect` in the pre-commit hook, and a CI job.

### Changed

- The WebSocket view repaints when a connection logs something, instead of every 150 ms.
- Release builds use thin LTO, one codegen unit and stripped symbols.
- The screenshot hook is behind the non-default `screenshots` feature.
- The release job creates the GitHub release with `gh release create` and no longer restores the build cache.

### Fixed

- Menus opened from inside a dialog are drawn above its backdrop; they were hidden behind it.
- Open tabs were not saved when a request was created or a collection was switched, so they were lost on reopen.
- Moving an item to a collection that no longer exists would have removed it from the source; the move is now refused.
- The environment options row wrapped off-screen, hiding the privacy switch; it now wraps.
- The Postman importer rejects JSON that is not a Postman collection, instead of creating an empty workspace.
- A corrupt `data.json` is kept as `data.json.corrupt-<time>` instead of being overwritten on the next save.
- Writes to `data.json` are flushed to disk before replacing the old file.
- On Linux the app now opens a window: the X11 and Wayland backends were not enabled.
- Mutex poisoning no longer panics the UI thread.

## [0.1.0]

Initial development snapshot. Not published.
