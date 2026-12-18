# insomnia-rs

A native GPUI re-implementation of the Insomnia desktop REST client.

## Run

    cargo run --release

(Shaders compile at launch via gpui's `runtime_shaders` feature, so full Xcode is not required.)

## Features

- Dashboard, workspaces, folders, drag-and-drop request tree, tabs
- Request editor: params (with path params), body (JSON/XML/text/form/multipart/GraphQL), auth, headers, docs
- Response viewer: preview/raw, headers, cookies, console timeline, JSONPath filter, save to Downloads
- Environments (`{{ _.var }}`, `{% uuid %}`, `{% now %}`), cookie jar
- Import: Insomnia v4, Postman v2.1, HAR, OpenAPI 3 / Swagger 2 (JSON or YAML), cURL
- Export Insomnia v4; Generate Client Code for cURL, Python, fetch, axios, Go, PHP, Ruby, wget, HTTPie
- Auth: Basic, Digest, Bearer, OAuth 2.0 (client credentials / password / authorization code), API key
- Send menu: Send Now, Send After Delay, Repeat on Interval, Cancel; response history (last 20 per request), image preview
- Scripts: pre-request and after-response JavaScript (`insomnia.request`, `insomnia.response`, `insomnia.environment`, `insomnia.test`, `insomnia.expect`, `console.log`); `{% response %}` request chaining
- Tools (pane header): Collection Runner (run every request, with script test results), Mock Server (per-collection routes), WebSocket client, Git Sync (commit / pull / push via the `git` CLI)
- Collections: CA certificate + host-matched client certificates (PEM)
- Preferences: all 18 Insomnia themes (+ follow system appearance), redirects, SSL validation, cookies, timeout, proxy / no-proxy, layout

## Shortcuts

⌘↵ send · ⌘N new request · ⇧⌘N new folder · ⌘L focus URL · ⌘D duplicate · ⌘\ sidebar · ⌘, preferences · ⇧⌘D dashboard

## Not implemented

Cloud sync / teams (needs Insomnia's proprietary backend).

## Also included

- URL field: `{{ var }}` / `{% tag %}` render as pills (red when the variable is undefined) and typing `{{` offers the environment's variables (↑↓ Enter/Tab to accept, Esc to dismiss).
- WebSocket and gRPC are real request types (sidebar "+" → WebSocket Request / gRPC Request; tabs, history-free message log, Proto tab with method picker; unary + server-streaming), exported/imported with the collection. Also: Mock server, Collection runner, Git sync (via the `git` CLI), client certificates.
- JS plugins: drop `*.js` files in `~/Library/Application Support/insomnia-rs/plugins/` (`requestHooks`, `responseHooks`, `templateTags`; no Node `require`). Preferences → Plugins has "Add example".

Data lives in `~/Library/Application Support/insomnia-rs/data.json`.

## Keeping up with upstream Insomnia (automation — planned, not built yet)

This app only mirrors Insomnia as of the version it was last synced against. The goal is to make "what changed upstream?" a
machine-answered question, and to automate everything that can be automated. **Not everything can:** Insomnia is a TypeScript/React app and this
is Rust, so new _features_ cannot be ported by a script. What can be automated is detection, regeneration of derived assets, compatibility
checks and the release plumbing. Anything beyond that arrives as a PR or issue for a human (or an AI agent plus human review) to act on.

### 1. Track the upstream version

- `upstream.lock` (committed) records the Insomnia release and commit this app is aligned with:

      repo = "Kong/insomnia"
      tag  = "core@<version>"
      sha  = "<commit>"
      synced = "<date>"

- A scheduled GitHub Action (`.github/workflows/upstream-sync.yml`, weekly + manual `workflow_dispatch`) asks the GitHub API for the latest
  upstream release. If it is newer than `upstream.lock`, it checks that release out into a temp directory and runs `scripts/sync-upstream`.

### 2. What `scripts/sync-upstream` regenerates or checks

| Area                                         | Automated action                                                                                                                                                                |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Themes                                       | Re-run the theme extraction (the script that produced `assets/themes.json`) against the new tag; commit the regenerated file.                                                   |
| Design tokens (colours, spacing, font sizes) | Re-extract the CSS variables and diff against `src/ui.rs`; fail with a readable diff if values drifted.                                                                         |
| Export/import format                         | Diff upstream's model definitions (`__export_format`, `_type` values, request/auth/body fields) against `src/io.rs`; add golden-file import tests from upstream's own fixtures. |
| Scripting API                                | Diff the exported `insomnia.*` surface against `src/script.rs`; list added/removed members.                                                                                     |
| Auth, body and request settings              | List new fields or enum values so they show up as a checklist instead of being missed.                                                                                          |
| Release notes                                | Pull the upstream changelog between the old and new tag into the PR description.                                                                                                |

### 3. Open a pull request, never push to `main`

The workflow opens (or updates) one PR named `chore(upstream): sync to <tag>` containing the regenerated assets, the drift report and an
auto-generated checklist of upstream features with no counterpart here. CI (fmt, clippy, tests, coverage) runs on it like any other change; the
sync cannot merge if the importer round-trip tests fail.

For the checklist items that need real code, the workflow can optionally label the issues `upstream` and hand them to an AI coding agent
(for example Claude Code's GitHub Action) to attempt a first implementation. Those PRs are reviewed and tested like any other; they are never merged
automatically.

### 4. Version this app automatically

- Commits follow [Conventional Commits](https://www.conventionalcommits.org/); `release-please` (or `cargo-release`) turns them into a
  release PR that bumps `Cargo.toml`, updates `CHANGELOG.md` and, when merged, tags `vX.Y.Z`.
- The tag triggers the release workflow (build, sign, notarize, `.dmg`, GitHub Release).
- The "synced with Insomnia <tag>" line shown in the About dialog is read from `upstream.lock` at build time, so users can see exactly which upstream
  behaviour the build matches.

### 5. Limits (please read)

- Detection and asset regeneration are automatic; feature parity is not.
- Upstream changes that need a backend (cloud sync, teams, accounts) are intentionally ignored.
- If upstream changes licence terms, a sync PR must be blocked until a human has re-checked what may be reused (see `NOTICE`).

## Debug screenshots

`cargo run --features screenshots` with `INSOMNIA_SHOT=<dir> INSOMNIA_SCENES=get,params,prefs` renders the named scenes offscreen to PNGs (see `debug_scene` in `src/app.rs`) and exits. The `screenshots` feature enables gpui's `test-support`; default and release builds leave it out. On Linux, gpui's `render_to_image` is not implemented, so run `scripts/screenshots-xvfb.sh <dir> get,params` under `xvfb-run` instead (it captures the virtual screen). The `prefs` scene currently captures a black screen on Linux.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Third-party material (bundled FontAwesome Free icon font, ported design tokens and themes, dependencies) keeps its own licence;
a consolidated `NOTICE` is tracked in [PLAN.md](PLAN.md). This project is not affiliated with Kong Inc. or the Insomnia project.
