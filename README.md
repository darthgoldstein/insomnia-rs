# insomnia-rs

> **Work in progress: not ready for use.** The app is unfinished, has had no outside security review and has no
> release yet. Expect missing features, bugs and changes to the data format. Please don't rely on it for real work or
> real credentials until a first release is published.

A native [GPUI](https://www.gpui.rs/) re-implementation of the Insomnia desktop REST client, written in Rust.
It aims for feature parity with Insomnia, one feature at a time. It is an independent project: it is not affiliated
with, endorsed by, or sponsored by Kong Inc. or the Insomnia project.

> **AI-built.** This code was written by an AI coding agent (Claude, via Claude Code) under human direction. It has not had a
> security audit and may contain bugs that the tests do not cover. Do not store production secrets in it yet.
> See [AI usage](docs/ai-usage.md) for what that means and what the build cost.

## Status

Early and macOS-first. CI builds and tests on Linux (x86 and ARM), macOS (Apple silicon and Intel) and Windows. Packaging, signing and
notarization are not done yet, so there is no installer or `.app` bundle to download.

## Requirements

- **Rust:** the toolchain is pinned in `rust-toolchain.toml` to a dated nightly (gpui needs it). `rustup` installs it on first use.
- **macOS:** 11 (Big Sur) or later, on Apple silicon or Intel. The build targets macOS 11.0 (set in
  `.cargo/config.toml`), and CI checks that the built binary says so. CI runs the tests on macOS 15; older versions
  have not been run.
- **Linux:** needs the system libraries listed in `.github/workflows/ci.yml` (xkbcommon, wayland, xcb, fontconfig, alsa, vulkan).
- **Xcode:** the full Xcode app is not needed, because shaders compile at launch through gpui's `runtime_shaders` feature.

## How to run

    cargo run            # debug build
    cargo run --release  # release build

Data is stored in `~/Library/Application Support/insomnia-rs/data.json` on macOS (the platform config directory elsewhere).
To reset the app, quit it and delete that file. A corrupt file is moved aside as `data.json.corrupt-<time>`, not overwritten.

## How to build

Release builds use thin LTO, one codegen unit and stripped symbols (see `Cargo.toml`). A release build takes several minutes.
There is no universal binary, `.app` bundle or `.dmg` yet; those are planned (see `PLAN.md`).

## How to test

    cargo test                                     # the full test suite (several hundred tests)
    cargo fmt --all -- --check
    cargo clippy --all-targets -- -D warnings
    cargo llvm-cov --locked --ignore-filename-regex 'src/main\.rs$' --fail-under-lines 99 --summary-only
    scripts/lint-all.sh                            # every linter the CI runs, including actionlint, typos and gitleaks

Line coverage is gated at 99% (`src/main.rs` is excluded because it only starts the GUI). The tests drive the app headlessly
through gpui's test platform, and run local HTTP, HTTPS and WebSocket servers for the network paths.

## Features

### Done

- Dashboard, workspaces, folders, a drag-and-drop request tree, and tabs. Open tabs come back when a collection is reopened.
- Request types: HTTP, GraphQL, WebSocket, and gRPC (unary, server-streaming, client-streaming and bidirectional).
- Request editor: params (with path params), body (JSON, XML, text, form, multipart, GraphQL, and a binary file body that streams from disk),
  auth, headers, docs.
- Auth: Basic, Digest, Bearer, OAuth 2.0 (client credentials, password, authorization code), API key.
- Response viewer: preview and raw, headers, cookies, a console timeline showing the request as sent and the response body,
  JSONPath filter, Save Response As…, Copy Response Headers, and image and PDF preview (the first 30 pages). Find in the response (⌘F)
  steps through matches. The response view shows the first 3 MB of a body; Save Response As… writes all of it.
- Send menu: Send Now, Send After Delay, Repeat on Interval, Cancel; response history (last 20 per request).
- Environments: `{{ _.var }}`, `{% uuid %}`, `{% now %}`, colours, private environments (kept out of Git sync), sub-environments nested under
  other environments, and per-folder environments. Secret-looking values are masked in the timeline and the sent body.
- Quick Open (⌘P): find a request by name or URL. Move a folder or request to another collection.
- Scripts: pre-request and after-response JavaScript (`insomnia.request`, `insomnia.response`, `insomnia.environment`, `insomnia.test`,
  `insomnia.expect`, `console.log`), `{% response %}` request chaining, with loop, recursion and 10 s wall-clock limits.
- Import: Insomnia v1 to v4, Postman v2.1 and environments, HAR, OpenAPI 3 / Swagger 2 (JSON or YAML), cURL.
- Export: Insomnia v4. Generate client code for cURL, Python, fetch, axios, Go, PHP, Ruby, wget and HTTPie.
- Tools (pane header): Collection Runner (with script test results), Mock Server (per-collection routes), WebSocket client,
  and Git Sync (commit, pull and push through the `git` CLI).
- WebSocket: text and binary (hex) messages, ping, subprotocols, message history, auto-following log, and a per-request TLS switch.
- TLS: CA certificate and host-matched client certificates (PEM) per collection. Certificate checking is on by default; a request can turn it off.
- Preferences: all 18 Insomnia themes (or follow the system appearance), interface zoom (70–200 %), editor font size, tab width,
  line wrapping and line numbers, redirects, SSL validation,
  cookies, timeout, proxy and no-proxy (a proxy address may include `user:pass@`), and layout.
- Cookies: each collection has its own cookie jar (the Cookies button), where cookies can be added, edited and deleted.
  Git Sync leaves the jar out.
- Request settings: follow redirects, send and store cookies, certificate checking, and a proxy for the request alone (the
  app's proxy, none, or its own address).
- Keyboard shortcuts can be changed in Preferences (a key already used by another shortcut is refused); they are saved in
  `settings.shortcuts` in `data.json`.
- Large responses: bodies over 8 MiB are written to a file in the app's `responses` folder instead of being held in memory.
  The files are cleared when the app starts and when a response leaves the history.
- JavaScript plugins: drop `*.js` files in `~/Library/Application Support/insomnia-rs/plugins/` (`requestHooks`, `responseHooks`,
  `templateTags`; `require` gives a sandboxed `path`, `crypto`, read-only `fs` and other plugin files).

### Partial

- **TLS:** the per-request switch covers HTTP(S) and WebSocket, but not gRPC. Client certificates only accept PEM.

### Not implemented

- Cloud sync, teams and accounts (these need Insomnia's proprietary backend).
- A Docker image. This is a GUI app, so none is planned.
- Packaged installers (`.dmg`, `.deb`, Homebrew, and others). These are in `PLAN.md`.

## Shortcuts

⌘↵ send · ⌘N new request · ⇧⌘N new folder · ⌘L focus URL · ⌘D duplicate · ⌘P quick open · ⌘\ sidebar · ⌘, preferences · ⇧⌘D dashboard

On Linux and Windows the same shortcuts use Ctrl in place of ⌘. All of them can be changed in Preferences; see
[the user guide](docs/user-guide.md#keyboard-shortcuts).

## Performance

Measured on Linux with both apps started the same way from outside; the table is generated from
[`bench/results/latest.json`](bench/results/latest.json). [docs/benchmarks.md](docs/benchmarks.md) has the machine,
every measurement, what was not measured and why, and [bench/README.md](bench/README.md) says how to rerun it.

<!-- bench:comparison:start -->

|                                  | insomnia-rs 0.1.0 | Insomnia 13.5.0 |
| -------------------------------- | ----------------: | --------------: |
| Start, launch to window shown    |            567 ms |        1,524 ms |
| Idle memory (PSS, all processes) |           161 MiB |         773 MiB |
| Idle CPU (share of one core)     |            0.50 % |          66.6 % |
| Processes                        |                 1 |               7 |
| Size on disk                     |          62.9 MiB |       1,652 MiB |

<!-- bench:comparison:end -->

## Project layout

- `model`: the data model (workspaces, items, environments, settings), template rendering, and storage.
- `http`: request preparation and sending, cookies, and auth. `http/curl` is the cURL import and export.
- `io`: importers and the Insomnia exporter.
- `codegen`: client-code generation.
- `script`: the JavaScript runtime for pre-request and after-response scripts.
- `plugins`: user JavaScript plugins.
- `ws` and `grpc`: WebSocket and gRPC clients.
- `mock`: the mock server.
- `ui` and `icons`: design tokens, themes and icons.
- `app`: application state, actions and the send pipeline.
- `views` and `overlays`: the panes, tabs, request and response views, dialogs and menus.
- `bootstrap`, `platform`, `property`: start-up, the OS boundary, and the property helpers.
- `view_tests`: tests that drive the whole app through gpui's test platform.

## Compatibility

- **Import:** Insomnia v1 to v4, Postman v2.1 collections and environments, HAR, OpenAPI 3 and Swagger 2 (JSON or YAML), and cURL. Nested
  environments, private flags and folder environments survive an Insomnia export and import.
- **Export:** Insomnia v4 only.
- **Differences from Insomnia:** no cloud sync or teams; plugins get a sandboxed `require` (`path`, `crypto`, read-only `fs`), not Node; the scripting API is a subset
  of Insomnia's `insomnia.*` surface (see `src/script.rs`); the UI is not pixel-identical.

## Security and privacy

- Data stays on your machine in `data.json`. Credentials, cookies and client-certificate paths are stored there in **plain text** for now.
- The app sends only the requests you send, plus Git operations you start. It writes crash reports to the app directory on panic.
  Nothing is sent to the project or to a third party by the app itself.
- Secret-looking environment values (names containing token, secret, password, key or credential) are masked in the timeline and the
  sent body. This is a name-based heuristic.
- Certificate checking is on by default. Turning it off for a request accepts any certificate for that request only, and the timeline says so.
- To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Contributing, license and credits

Read [CONTRIBUTING.md](CONTRIBUTING.md) first; it covers the checks to run and the rules for AI-assisted contributions.

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Acknowledgements: [GPUI](https://www.gpui.rs/) and [gpui-component](https://github.com/longbridge/gpui-component), FontAwesome Free (bundled icon font),
`reqwest`, `tonic`, `boa`, `tungstenite` and `rustls`. Third-party licences are listed in `NOTICE` once it exists (tracked in `PLAN.md`).

## AI usage

This project was built with an AI coding agent. [docs/ai-usage.md](docs/ai-usage.md) describes the roles and lists the
resource figures, which are not yet recorded in full.

## Also included

- URL field: `{{ var }}` and `{% tag %}` render as pills (red when the variable is undefined). Typing `{{` offers the environment's
  variables (↑↓ Enter or Tab to accept, Esc to dismiss) in a list under the field. Header, query and form values and the body
  editor offer the same variables and tags. Clicking a pill opens a small editor that shows its value and can swap it for
  another variable or tag, or remove it.
- GraphQL: Fetch Schema sends the introspection query with the request's URL, headers and auth; the query editor then suggests
  fields for the selection the cursor is in, and arguments inside a field's parentheses.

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
