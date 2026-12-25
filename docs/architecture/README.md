# Architecture map

A map of the modules and the files that change most, for reviewers and for picking where tests and refactors pay
off. It was written from a [Repowise](https://github.com/repowise-dev/repowise) 0.65.0 index of `dev` on
2026-12-25 (129 commits, 216 files, 2,328 symbols). Repowise is AGPL-3.0 and is used only as a separate analysis
tool: no Repowise code is in this repository, and this page is a summary in our own words. The findings are
advisory; any change they suggest becomes a PLAN.md item first.

## Modules

| Module                  | Rust files | What it holds                                                                 |
| ----------------------- | ---------- | ----------------------------------------------------------------------------- |
| `model`                 | 17         | Workspaces, items, environments, settings, templates and `data.json` storage. |
| `http`                  | 20         | Request preparation, sending, cookies, auth, the JSON filter and cURL.        |
| `io`                    | 16         | Importers (Insomnia, Postman, HAR, OpenAPI, cURL) and the Insomnia exporter.  |
| `codegen`               | 2          | Client code generation.                                                       |
| `script`, `plugins`     | 6          | The JavaScript runtime for scripts and user plugins.                          |
| `ws`, `grpc`, `mock`    | 7          | WebSocket and gRPC clients and the mock server.                               |
| `app`                   | 22         | Application state, actions and the send pipeline (gpui).                      |
| `views`, `overlays`     | 30         | Panes, tabs, request and response views, dialogs and menus (gpui).            |
| `ui`, `icons`           | 6          | Design tokens, themes, shared controls and icons.                             |
| `bootstrap`, `platform` | 2          | Start-up and the OS boundary.                                                 |
| `view_tests`            | 43         | Tests that drive the whole app through gpui's test platform.                  |

File counts include each module's own tests.

`scripts/check-layers.sh` keeps `model`, `io`, `http`, `script` and `codegen` free of gpui and the UI modules.

## Hotspots

Files ranked by how often they changed in the last 90 days, with Repowise's health score (out of 10, lower is
worse) and cyclomatic complexity of the worst function.

| File                           | Commits | Health | Complexity | Note                                             |
| ------------------------------ | ------- | ------ | ---------- | ------------------------------------------------ |
| `src/app.rs`                   | 21      | -      | -          | The most changed file; the app's state types.    |
| `src/overlays/settings/mod.rs` | 17      | -      | -          | Preferences; grew with every new setting.        |
| `src/views.rs`                 | 12      | 6.24   | 6          | Tested only through the view tests.              |
| `src/ws.rs`                    | 11      | 6.24   | 17         | 870 lines; the largest file.                     |
| `src/app/state/init.rs`        | 11      | 4.81   | 16         | Lowest health score: 417 lines, no direct tests. |
| `src/http/send.rs`             | 10      | 5.45   | 16         | Split into helpers in milestone 2.               |
| `src/plugins/mod.rs`           | 10      | -      | -          |                                                  |
| `src/io/openapi.rs`            | -       | 5.54   | 26         | `import_openapi` is the most deeply nested code. |
| `src/http/curl/import.rs`      | -       | 6.38   | 31         | The highest complexity in one function.          |
| `src/io/insomnia/import.rs`    | 6       | 6.59   | 20         | Split into helpers in milestone 2.               |

Overall health was 8.9 out of 10, with 75% of the code by volume rated excellent and none at risk. Repowise found
no dead code (it judges unreachable files, unused exports and unused packages for Rust).

## Regenerating

Run it on a full clone, offline, without editor setup, so nothing leaves the machine and only `.repowise/` is written:

```sh
export REPOWISE_OFFLINE=1 REPOWISE_TELEMETRY_DISABLED=1
repowise init --yes --no-prose --no-editor-setup
repowise health
repowise export --format json --full -o /tmp/repowise-export
```

`.repowise/` is local output and is not committed.

## Text

User-facing text is looked up by key with `strings::t` (`src/strings.rs`) from `assets/strings/en.json`, so a
translation is one more file with the same keys. A test fails if the code uses a key the file does not have. The
menus, title and status bars, empty panes and Preferences use it so far; the rest of the views still write their
text inline (a PLAN.md Milestone 7 item).
