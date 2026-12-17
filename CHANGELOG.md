# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/) from `0.1.0`.

## [Unreleased]

### Added

- WebSocket and gRPC request types (unary and server-streaming gRPC), with a Proto tab and method picker.
- URL pills for `{{ var }}` and `{% tag %}`, with autocomplete from the environment.
- Collection runner, mock server, Git sync via the `git` CLI, and CA and client certificates (PEM).
- Crash report written to the app directory on panic.
- Release workflow that builds Linux, Apple Silicon macOS and Windows archives with SHA256SUMS.

### Changed

- The WebSocket view repaints when a connection logs something, instead of every 150 ms.
- Release builds use thin LTO, one codegen unit and stripped symbols.
- The screenshot hook is behind the non-default `screenshots` feature.

### Fixed

- The Postman importer rejects JSON that is not a Postman collection, instead of creating an empty workspace.
- A corrupt `data.json` is kept as `data.json.corrupt-<time>` instead of being overwritten on the next save.
- Writes to `data.json` are flushed to disk before replacing the old file.
- On Linux the app now opens a window: the X11 and Wayland backends were not enabled.
- Mutex poisoning no longer panics the UI thread.

## [0.1.0]

Initial development snapshot. Not published.
