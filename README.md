# rustomnia

> **Work in progress: not ready for use.** The app is unfinished, has had no outside security review and has no
> release yet. Expect missing features, bugs and changes to the data format. Please don't rely on it for real work or
> real credentials until a first release is published.

[![CI](https://github.com/darthgoldstein/insomnia-rs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/darthgoldstein/insomnia-rs/actions/workflows/ci.yml)
[![Licence: MIT or Apache-2.0](https://img.shields.io/badge/licence-MIT%20or%20Apache--2.0-blue)](#license)

rustomnia is a desktop API client for HTTP, GraphQL, WebSocket and gRPC, written in Rust with
[GPUI](https://www.gpui.rs/). It opens collections from Insomnia, Postman, HAR, OpenAPI and cURL, and runs their
scripts, so existing work carries over.

![rustomnia with a GET request and its JSON response](docs/images/screenshot.png)

**Why:** Electron API clients are large and slow to start, and some have moved features behind accounts and cloud
services. rustomnia is one native process that starts in about half a second, keeps everything on your machine, and
stays fast with 10,000 requests open (see [Performance](#performance)).

> **AI-built.** The code was written by an AI coding agent (Claude, via Claude Code) under human direction. It has not
> had a security audit and may contain bugs that the tests do not catch. [docs/ai-usage.md](docs/ai-usage.md) says who
> did what and what the build cost.

It is an independent project, not affiliated with, endorsed by or sponsored by Kong Inc. or the Insomnia project.

## Status

macOS first. CI builds and tests on Linux (x86 and ARM), macOS (Apple silicon and Intel) and Windows. There is no
installer, signed build or tagged release yet.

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
- Scripts: pre-request and after-response JavaScript with `request`, `response`, `environment`, `test` and `expect` on one
  object named `api` (also `insomnia` and `pm`, so existing scripts run), `{% response %}` request chaining, and loop,
  recursion and 10 s limits. See [the scripting chapter](docs/book/src/scripting.md).
- Import: Insomnia v1 to v4, Postman v2.1 and environments, HAR, OpenAPI 3 / Swagger 2 (JSON or YAML), cURL.
- Export: Insomnia v4. Generate client code for cURL, Python, fetch, axios, Go, PHP, Ruby, wget and HTTPie.
- Tools (pane header): Collection Runner (with script test results), Mock Server (per-collection routes), WebSocket client,
  and Git Sync (commit, pull and push through the `git` CLI).
- WebSocket: text and binary (hex) messages, ping, subprotocols, message history, auto-following log, and a per-request TLS switch.
- TLS: CA certificate and host-matched client certificates (PEM) per collection. Certificate checking is on by default; a request can turn it off.
- Preferences: 14 colour themes (or follow the system appearance), interface zoom (70–200 %), editor font size, tab width,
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
- JavaScript plugins: drop `*.js` files in `~/Library/Application Support/rustomnia/plugins/` (`requestHooks`, `responseHooks`,
  `templateTags`; `require` gives a sandboxed `path`, `crypto`, read-only `fs` and other plugin files).

### Partial

- **TLS:** the per-request switch covers HTTP(S) and WebSocket, but not gRPC. Client certificates only accept PEM.

### Not planned

- Cloud sync, teams and accounts. The app keeps everything on your machine; Git Sync shares collections.
- A Docker image. This is a GUI app, so none is planned.

### Not done yet

- Packaged installers (`.dmg`, `.deb`, Homebrew and others) and signed releases. These are milestone 10 in `PLAN.md`.

## Requirements

- **Rust:** the toolchain is pinned in `rust-toolchain.toml` to a dated nightly (gpui needs it). `rustup` installs it
  on first use.
- **macOS:** 11 (Big Sur) or later, on Apple silicon or Intel. CI runs the tests on macOS 15; older versions have not
  been run. The full Xcode app is not needed: shaders compile at launch.
- **Linux:** the system libraries listed in `.github/workflows/ci.yml` (xkbcommon, wayland, xcb, fontconfig, alsa,
  vulkan).
- **Windows:** builds and passes the tests in CI, but has not been tried by hand.
- **Disk space:** about 1 GB for the toolchain, 2 GB for downloaded crates and 2 GB for a release build. Debug builds
  grow with every feature set and test run (past 30 GB on the maintainer's machine); `cargo clean` frees them.

## Run, build and test

```sh
cargo run --release                            # build and start the app
cargo test                                     # the full test suite (over 900 tests)
cargo llvm-cov --locked --ignore-filename-regex 'src/main\.rs$' --fail-under-lines 99 --summary-only
scripts/lint-all.sh                            # every linter CI runs, including actionlint, typos and gitleaks
```

CI's `readme-commands` job runs these as written, so they stay correct:

<!-- ci -->

```sh
cargo build --release                          # the binary is target/release/rustomnia
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

A release build takes several minutes (thin LTO, one codegen unit). The tests drive the whole app headlessly through
gpui's test platform and start local HTTP, HTTPS, WebSocket and gRPC servers for the network paths. Line coverage is
gated at 99% in CI.

The app keeps its data in one file, `data.json`, in `~/Library/Application Support/rustomnia/` on macOS,
`~/.config/rustomnia/` on Linux and the roaming application data folder on Windows. The Windows portable download keeps it
in a `data` folder beside the program instead. To start afresh, quit the app and
delete that file. A file that cannot be read is moved aside as `data.json.corrupt-<time>`, not overwritten.

The user guide is a small book in [docs/book](docs/book/src/SUMMARY.md) (`mdbook build docs/book` builds it).

## Shortcuts

⌘↵ send · ⌘N new request · ⇧⌘N new folder · ⌘L focus URL · ⌘D duplicate · ⌘P quick open · ⌘\ sidebar · ⌘, preferences ·
⇧⌘D dashboard

On Linux and Windows the same shortcuts use Ctrl in place of ⌘. All of them can be changed in Preferences; see
[the keyboard chapter](docs/book/src/keyboard.md#keyboard-shortcuts).

## Performance

Measured on Linux with both apps started the same way from outside; the table is generated from
[`bench/results/latest.json`](bench/results/latest.json). [docs/benchmarks.md](docs/benchmarks.md) has the machine,
every measurement, what was not measured and why, and [bench/README.md](bench/README.md) says how to rerun it.

<!-- bench:comparison:start -->

|                                  | rustomnia 0.1.0 | Insomnia 13.5.0 |
| -------------------------------- | --------------: | --------------: |
| Start, launch to window shown    |          567 ms |        1,524 ms |
| Idle memory (PSS, all processes) |         161 MiB |         773 MiB |
| Idle CPU (share of one core)     |          0.50 % |          66.6 % |
| Processes                        |               1 |               7 |
| Size on disk                     |        62.9 MiB |       1,652 MiB |

<!-- bench:comparison:end -->

The same jobs timed in both windows with 10,000 requests open (start, search, a 50 MB response, typing, 500 sends) are
in [docs/benchmarks.md](docs/benchmarks.md#the-same-jobs-in-both-windows).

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

- **Import:** Insomnia v1 to v4, Postman v2.1 collections and environments, HAR, OpenAPI 3 and Swagger 2 (JSON or
  YAML), and cURL. Nested environments, private flags and folder environments survive an Insomnia export and import.
- **Export:** Insomnia v4, which Insomnia and rustomnia both read.
- **Scripts and plugins:** the `insomnia.*` and `pm.*` script objects and the Insomnia plugin shape work, within the
  limits in the user guide. Plugins get a sandboxed `require` (`path`, `crypto`, read-only `fs`), not Node.
- **Not the same as Insomnia:** no cloud sync, teams or accounts; the scripting API is a subset; the window looks
  different.

## Security and privacy

- Data stays on your machine. Passwords, tokens and other secrets go to the system's secret store (the macOS
  Keychain, Windows Credential Manager or the Secret Service on Linux), not to `data.json`. Where there is no secret
  store they stay in the file, and the app says so.
- The app sends only the requests you send and the git commands you start. On a crash it writes a report to its own
  folder. Nothing is sent to the project or to anyone else by the app itself.
- Scripts and plugins run in a separate process with a time limit and no network or process access; plugins can read only their own folder.
- Certificate checking is on by default. Turning it off for a request accepts any certificate for that request only,
  and the timeline says so.
- To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first; it covers the checks to run and the rules for AI-assisted
contributions. How upstream Insomnia changes are meant to be tracked is in [docs/upstream.md](docs/upstream.md).

## Debug screenshots

`cargo run --features screenshots` with `RUSTOMNIA_SHOT=<dir> RUSTOMNIA_SCENES=get,params,prefs` renders the named scenes offscreen to PNGs (see `debug_scene` in `src/app.rs`) and exits. The `screenshots` feature enables gpui's `test-support`; default and release builds leave it out. On Linux, gpui's `render_to_image` is not implemented, so run `scripts/screenshots-xvfb.sh <dir> get,params` under `xvfb-run` instead (it captures the virtual screen). The `prefs` scene currently captures a black screen on Linux.

## Acknowledgements

[GPUI](https://www.gpui.rs/) and [gpui-component](https://github.com/longbridge/gpui-component), Font Awesome Free (the
bundled icon font), `reqwest`, `tonic`, `boa`, `tungstenite` and `rustls`. The size tokens and colour themes are derived
from Insomnia (Apache-2.0); [NOTICE](NOTICE) lists what and where.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
