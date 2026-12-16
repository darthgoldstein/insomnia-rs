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
Cloud sync / teams (needs Insomnia's proprietary backend), autocomplete and variable pills in the URL field.

## Also included
- WebSocket and gRPC are real request types (sidebar "+" → WebSocket Request / gRPC Request; tabs, history-free message log, Proto tab with method picker; unary + server-streaming), exported/imported with the collection. Also: Mock server, Collection runner, Git sync (via the `git` CLI), client certificates.
- JS plugins: drop `*.js` files in `~/Library/Application Support/insomnia-rs/plugins/` (`requestHooks`, `responseHooks`, `templateTags`; no Node `require`). Preferences → Plugins has "Add example".

Data lives in `~/Library/Application Support/insomnia-rs/data.json`.

## Debug screenshots
`INSOMNIA_SHOT=<dir> INSOMNIA_SCENES=get,params,prefs ./target/debug/insomnia-rs` renders the named scenes offscreen to PNGs (see `debug_scene` in `src/app.rs`) and exits. Needs gpui's `test-support` feature, which is enabled in Cargo.toml.
