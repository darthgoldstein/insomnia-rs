# PLAN

Everything still to do on this project, in priority order. Work top to bottom; each phase ends with a
"done when" check. `[ ]` = open, `[x]` = done.

Current state (for reference): ~13k lines of Rust on gpui 0.3 + gpui-component 1.0, pinned to nightly-2026-12-16 (gpui needs it).
51 unit tests pass. `cargo clippy --all-targets -- -D warnings` passes with restriction lints. `cargo deny check` passes.
CI workflow covers Linux, macOS and Windows but has only run locally. Work is pushed to `claude/gracious-tesla-5gfhyf`, not `main`.
Line coverage baseline is 24.17%. The GUI renders under Xvfb on Linux (dashboard and request view verified by screenshot). Known Linux bug: screenshots under Xvfb are unreliable. Scenes after a modal often capture black or noise (`prefs`, `env`), and `get` sometimes does too. A window refresh before each capture helps but does not fix it. Suspect the software-Vulkan presentation path (lavapipe) rather than app layout; next step is to try a GL backend or a real GPU and compare.

---

## Phase 0 — Get the code safely on GitHub

- [ ] Authenticate as the repo owner (scoped to this repo only — see the credential notes in the chat history: per-repo
      `credential.username` + token, or a repo-local SSH key via `core.sshCommand`).
- [x] Rename the local branch to `main` (already done) and `git push -u origin main`. (done locally; `main` push still needs a decision, see Phase 0 notes)
- [ ] Set a repo-local commit identity (`git config --local user.name/user.email`, GitHub no-reply address) and
      amend the initial commit **before** the first push if the global identity should not be public.
- [ ] Protect `main` (require PR + passing CI once Phase 4 exists).
- [x] Add `.gitignore` entries: `target/`, `.DS_Store`, `*.png` scratch shots, `.idea/`, `.vscode/` (partly done).

**Done when:** `origin/main` has the code and `git status` is clean.

---

## Phase 2 — Linting and formatting (zero warnings)

- [x] Add `rustfmt.toml` (`max_width = 120`, `edition = "2024"`) and run `cargo fmt --all` once; commit alone.
- [x] Fix all ~60 `cargo clippy` warnings (`cargo clippy --all-targets -- -D warnings` now passes; two documented `allow`s for
      `field_reassign_with_default` in importers/tests). Original groups:
  - [ ] 25× collapsible `if` statements
  - [ ] 6× field assignment outside initializer (`Default::default()` then assigns) → struct-update syntax
  - [ ] 4× needless borrow, 2× no-effect operations, 2× index-only loops (`cert_inputs`)
  - [ ] dead code: `RunAll`/`CancelSend`/`Noop` variants, `short`, `active_item`, `icon_sm`, unused fields (`hits`,
        `drop_hover`, `color`, `input`, `client_streaming`) — delete or use them
  - [ ] `Some(x).filter(..)`, `sort_by_key`, no-op struct update
- [x] Add `[lints]` to `Cargo.toml`: `clippy::all = warn`, then deny in CI (`-D warnings`); consider `clippy::pedantic` selectively — done: `unsafe_code` forbidden; unwrap/expect/panic/todo/dbg!/print_stdout warn outside tests; CI denies warnings.
      (`unwrap_used`/`expect_used` outside tests, `dbg_macro`, `todo`).
- [x] Gate the screenshot hook behind a cargo feature (`screenshots`) so release builds do not enable gpui's `test-support` — done: non-default `screenshots` feature enables gpui test-support and the INSOMNIA*\* hook.
      or read `INSOMNIA*\*`-style env vars; update README.
- [x] Remove `unwrap()`/`lock().unwrap()` on user-visible paths; return errors or toast instead (grep `unwrap()` in `src/app.rs`, — done for non-test code: poisoned mutexes recover; the remaining `expect`s carry a reason attribute.
      `src/ws.rs`, `src/mock.rs`).
- [x] Add `cargo deny` (licences, advisories, duplicate crates, banned sources) and `cargo audit`. — `cargo deny check` passes. `cargo audit`: 0 vulnerabilities, 6 unmaintained-crate warnings (paste, ttf-parser, unsafe-libyaml, zbus_names, zvariant, zvariant_derive), accepted in `ci.yml` by ID until upstream replaces them.
- [x] Spell/typo check (`typos`) and a markdown lint for README/PLAN. — `typos` clean (allowlist in `.typos.toml`); `markdownlint-cli2` clean; both run in the CI `docs` job.
- [x] Pre-commit hooks (`cargo fmt --check`, `cargo clippy -D warnings`) via `lefthook` or `.githooks/`. — `lefthook.yml` committed (run `lefthook install` to activate; not yet exercised).

**Done when:** `cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo deny check` all exit 0.

---

## Phase 2b — Code quality and static analysis

Goal: catch bugs, dead code, unsafe patterns and maintainability problems automatically, on every PR, on all three platforms.
Each tool is added to CI (Phase 4) and to the local `justfile`, with its configuration committed so results are reproducible.

Rust compiler and lint configuration:

- [ ] `[lints]` table in `Cargo.toml` (or `[workspace.lints]` once split): `rust` lints `unsafe_code = "forbid"` (or `deny` with
      a documented allowlist for any FFI), `missing_debug_implementations = "warn"`, `unused_qualifications = "warn"`,
      `rust_2018_idioms = "warn"`; `clippy::all`, `clippy::pedantic` and `clippy::nursery` enabled with a documented allow list.
- [x] Decided: `clippy::pedantic` and `clippy::nursery` are not adopted as errors. With them on, the tree gives about 1,000 style warnings
      (wildcard imports, redundant struct names, `;` placement, by-value arguments); fixing them is churn with no bug-finding payoff.
      The restriction lints below are enforced in `Cargo.toml`, and the default clippy run is clean with them.
- [ ] `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, `clippy::todo`, `clippy::dbg_macro`,
      `clippy::print_stdout`/`print_stderr` deny outside `main.rs` and tests.
- [ ] `clippy.toml`: `cognitive-complexity-threshold`, `too-many-lines-threshold` (so `app.rs`/`views.rs` splits in Phase 3.2 are enforced),
      `disallowed-methods` (e.g. `std::fs::remove_dir_all` outside the data-dir module, `std::env::set_var`).
- [ ] `rustfmt.toml` kept; `cargo fmt --check` enforced.

Dependency and supply-chain checks:

- [ ] `cargo deny check` with `deny.toml`: licences (allowlist: MIT, Apache-2.0, BSD-\*, ISC, Unicode-3.0, Zlib, MPL-2.0 with review),
      advisories, bans (duplicate major versions reported, banned crates listed), sources (crates.io only, no git deps without review).
- [x] `cargo audit` on the lockfile on every PR (`audit` job in `ci.yml`, via rustsec/audit-check). Nightly run still open.
- [x] `cargo machete` or `cargo udeps` (nightly): unused dependencies removed. — `cargo machete` clean; removed unused `image`. Installed with `cargo +nightly-2026-12-16 install cargo-machete` (0.10.1 needs the nightly). `md-5` is a false positive (package name differs from crate name), listed under `[package.metadata.cargo-machete]`.
- [ ] `cargo outdated` (weekly, report only) and Dependabot for Cargo and GitHub Actions.
- [ ] `cargo vet` or an equivalent audit record for new dependencies (who reviewed, what was checked), once the dependency count settles.
- [ ] `cargo geiger` report to track `unsafe` usage across our code and dependencies; no growth without review.

Bug-finding and deeper analysis:

- [ ] `cargo miri test` on the pure-Rust modules (`model`, `io`, `http` parsing, `json_filter`, `interpolate`) to catch undefined
      behaviour and UB in tests; exclude gpui-touching tests.
- [ ] Sanitizers in a nightly CI job: AddressSanitizer and ThreadSanitizer (`-Zsanitizer=address|thread`) on the WebSocket, mock
      server and gRPC tests (the concurrency-heavy code).
- [ ] `cargo mutants` (mutation testing) on `model`, `io`, `codegen`, `http` pure logic; a surviving-mutant budget enforced in CI
      for the modules that reach 100% coverage (coverage alone does not prove the tests check anything).
- [ ] `proptest`/`cargo fuzz` findings from Phase 3.5 wired to the same nightly job.
- [ ] `cargo semver-checks` is not needed for an application; skip unless a library crate is split out.

Code-level and architecture analysis:

- [ ] `cargo modules` / `cargo-depgraph` to produce a module dependency graph; fail CI if the `ui` layer is imported by
      `model`, `io`, `http`, `script` or `codegen` (keep logic free of gpui).
- [ ] Complexity and size metrics: `rust-code-analysis` (or `tokei` + `scc`) reports for cyclomatic complexity and function length;
      thresholds enforced for new code, a baseline recorded for existing code (`app.rs`, `views.rs`, `overlays.rs`).
- [ ] Duplicate-code detection: `jscpd` or `cargo dupes` with a threshold; ratchet down after the Phase 3.2 refactor.
- [ ] Dead-code check across features (`cargo clippy -- -W dead_code` on each feature combination) and `cargo udeps` on `--all-features`.
- [x] `typos` (spelling in code, docs, `PLAN.md`) and `markdownlint-cli2` for every Markdown file. — both clean; CI `docs` job.
- [ ] `actionlint` and `zizmor` for the GitHub Actions workflows (shell injection, untrusted inputs, pinned action SHAs). — `actionlint` passes locally and runs in the CI `docs` job; `zizmor` and SHA pinning still to do.
- [ ] `gitleaks` (or `trufflehog`) secret scanning on every PR and in the pre-commit hook.
- [ ] `shellcheck` for `scripts/` and any shell in workflows (`bench/`, `scripts/sync-upstream`).

Repowise codebase analysis (<https://github.com/repowise-dev/repowise>, `pip install repowise`, currently v0.64.1, AGPL-3.0):

- [ ] Before adopting it, check what it sends off the machine (code, paths or prompts to an LLM provider) and whether it can run fully
      local with no API key; record the answer here. Do not run it on private code until that is confirmed.
- [ ] Run `repowise` once on a clean checkout (tree-sitter parsing across languages, dependency graph, git history) and commit the
      generated map of modules, entry points and ownership to `docs/architecture/` so reviewers have a current picture of `app.rs`,
      `views.rs` and `overlays.rs`.
- [ ] Use its caller/dependent and test-coverage views to plan the Phase 3.2 splits: list every function that `app.rs` and `views.rs`
      call into from other modules, and split along the seams it shows rather than by line count.
- [ ] Use its git-history and churn data to rank hotspots (high churn × high complexity × low test coverage) and feed the top 10 into
      Phase 3.3 test work first.
- [ ] Dead-code and unused-export report from its graph, checked against `cargo udeps` and clippy before anything is deleted.
- [ ] Keep it out of the build and CI as a required tool. It is an analysis aid run by a human or on a schedule, and any report it
      produces is advisory: a finding becomes a PLAN item or a PR, never an automatic change.
- [ ] Licence check: repowise is AGPL-3.0. Use it only as a separate tool, never copy its code into this repo, and confirm the
      generated docs are fine to publish under our `MIT OR Apache-2.0` licence before committing them.

Process:

- [ ] Pre-commit hook runs `cargo fmt --check`, `cargo clippy -D warnings`, `typos`, `gitleaks protect --staged`; `lefthook` config committed.
- [ ] `CODEOWNERS` review required for `Cargo.lock`, `deny.toml`, `clippy.toml` and `.github/workflows/**` changes.
- [ ] Code-quality dashboard: one `quality.md` report generated by CI (clippy count, complexity, duplication, unsafe count, deny/audit
      status, mutation score, coverage) and posted as the PR summary; regressions block merge, not just warn.
- [ ] Review of every AI-generated PR also runs the same tools; the AI disclosure (Phase 1b) says which checks were run.

**Done when:** `cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo deny check && cargo audit &&
actionlint && typos && gitleaks detect` all pass in CI on Linux, macOS and Windows, and `quality.md` is generated on every PR.

---

## Phase 3 — Tests and 100% coverage

Be explicit about what "100%" means for a GUI app: render code that only builds element trees is the hard part. Strategy is to
make everything _except_ gpui element-building directly testable, then test the views through gpui's `TestAppContext`,
and enforce the number in CI. Any line excluded from coverage must be annotated with a reason.

### 3.1 Tooling

- [ ] Install `cargo-llvm-cov` (`rustup component add llvm-tools-preview` is already available); add `cargo cov` alias
      and a `just`/`make` target.
- [x] Baseline measured (nightly-2026-12-16, `cargo llvm-cov --summary-only`, 79 tests). Correction: earlier notes quoted the **Regions** column (24.17%, 36.30%). The gated **Lines** figure is **31.07%** at `e577ae3` and **31.84%** at `fb395a0`; the CI floor was wrongly set at 36 and failed.
      Latest per file (line coverage): app/helpers 97.4 · codegen 95.1 · mock 95.7 · model 88.6 · script 87.5 · ws 84.9 · grpc 85.5 ·
      plugins 78.6 · io 70.1 · http 68.0 · ui 29.9 · app 0 · views 0 · overlays 0 · icons 0 · main 0. - [x] CI floor set at the measured line coverage: the `coverage` job runs `cargo llvm-cov --fail-under-lines 36` (line coverage, 36.33% at this commit). Ratchet it up each PR until 100%. - Session note: 7,100 lines are uncovered. About 6,000 of them are gpui view code (`app.rs` 2,374, `views.rs` 2,552, `overlays.rs` 1,009, `main.rs` 100, `ui.rs` 391 of 558, `icons.rs` now covered). Pure-logic misses are now ~1,000 lines, mostly `http.rs` (`prepare`, `from_curl`, `json_filter`, `authorize_in_browser`), `io.rs` (insomnia/postman importers), `model.rs`, `grpc.rs`, `plugins.rs`. 100% needs the gpui test harness of Phase 3.2/3.4 first.
- [x] Coverage progress: line coverage is **99.27%** (CI floor `--fail-under-lines 99`), up from 79.39%. Remaining misses are about 141 lines (src/main.rs excluded from the report: it starts the GUI and blocks), mostly error arms that need failure injection, OS-glue calls (system opener, config and downloads folders, process spawn), and defensive branches in the send, grpc and realtime paths; each is listed by file in the session report rather than excluded.
- [x] Coverage progress (earlier): line coverage was **79.39%** (CI floor `--fail-under-lines 80`), up from 76.31%. Added pure-logic tests for the model (interpolation, body kinds), codegen (Ruby methods), script and plugin engine result handling (refactored into `outcome`/`from_output`/`finish`/`crashed`), websocket edge cases, gRPC error paths (metadata validated before connecting), and Postman/HAR/OpenAPI/Insomnia importer breadth. Fixed while testing: Postman folder-level auth was dropped for its requests, and Insomnia multipart bodies lost their kind and fields.
- [x] Boundary refactor for startup: `main.rs` is now a 4-line entry point. Key bindings, menus, titlebar, window start, font diagnostics, screenshot capture and the crash log moved to `src/bootstrap.rs` and are tested under the headless gpui context (99.5% line coverage). The one remaining exclusion candidate is `main()` itself, which only calls the platform entry point.
- Still open for 100%: GUI render and click-handler code in `app.rs`, `views.rs`, `overlays.rs`, `ui.rs`, `main.rs`, plus the remaining branches of `http.rs` (`prepare`, `json_filter`, `authorize_in_browser`, Digest and client-certificate paths).
- [ ] Use `#[cfg_attr(coverage_nightly, coverage(off))]` (nightly) or `// LCOV_EXCL_*` only for: `main()` bootstrap,
      pure `render()` bodies that cannot execute headless, and OS-prompt glue — each with a one-line justification.
- [ ] Fix test-macro shadowing: `use super::*` in modules that import `gpui::*` pulls gpui's `test` attribute into scope and breaks
      `#[test]` — import names explicitly in test modules (already done for `pill_tests`).

### 3.2 Refactor for testability (prerequisite to 100%)

- [~] Split `src/app.rs` (2.8k lines) into modules: `state`, `requests`, `send`, `workspace`, `settings`, `tools/{git,mock,runner,certs}`, — started: the pure helpers moved to `src/app/helpers.rs` (app.rs is now 3.2k lines). Still to split: state, requests, send, workspace, settings, tools.
  `autocomplete`; keep UI-free logic in functions that take plain data, not `Context<Self>`.
- [ ] Split `src/views.rs` (1.7k lines) by pane (sidebar, tabs, request, response, dashboard) so each can be mounted in a test.
- [ ] Move `git_run` command construction, `run_all` result aggregation, history/response bookkeeping, and `apply_env_diff` into
      pure functions with unit tests.
- [ ] Put process/OS boundaries behind small traits (`Clock`, `GitRunner`, `Browser`, `FilePicker`, `HttpClient`) so tests inject fakes
      (e.g. the OAuth browser opener is currently `true` under `cfg(test)` — make it injectable).

### 3.3 Unit tests per module (current → target 100%)

- [x] `model.rs`: tree ops, env merge, interpolate edge cases, tags, iso8601, and older files (no `proto`, `grpc_*`, `theme`, or missing sections) loading with defaults (`src/model/tests/migration.rs`). The migration tests found that `Workspace.description`/`items`/`base_env`/`environments`/`updated` and the top-level `settings`/`cookies`/`workspaces` had no serde defaults, so an older file was moved aside as corrupt; they now default.
- [x] `http.rs`: every auth kind, body kind, Digest with RFC 2617 and RFC 7616 known answers, gzip decoding, and timeouts are tested (`src/http/tests/matrix.rs`). Digest supports MD5, SHA-256 and SHA-512-256, each with its `-sess` variant. An unsupported algorithm or a qop other than `auth` is reported in the timeline instead of being answered with MD5. Vectors for the new cases were computed with Python's hashlib. Redirects, proxy matching, cookies and OAuth were already covered.
- [x] `io.rs`: every importer on valid, truncated and empty input (`src/io/tests/every_format.rs`), and the export→import round-trip as a property over generated requests, headers and body text.
- [x] `codegen.rs`: golden files for every language × body kind (none, JSON, form, multipart) × auth (none, bearer, basic), regenerated with `UPDATE_GOLDEN=1` (`src/codegen/golden.rs`). Found and fixed: form bodies were not percent-encoded in generated code, so `a=1&b=two words` was sent with a raw space.
- [x] `script.rs` / `plugins.rs`: loops, recursion, wall-clock timeout, `require`/`process`/`fetch`/timers absent, every `expect` matcher pass and fail, async code, and plugin loop/recursion/throw limits (`src/script/sandbox_tests.rs`, `src/plugins/sandbox_tests.rs`). Found and fixed: an unterminated `{%` duplicated the text before it, a failed plugin run dropped the request, and tags lacked `context.getEnvironmentVariable`.
- [x] `ws.rs`: binary frames, close with and without reason, server-initiated close, dropped sockets, `wss` against a real TLS server with a self-signed certificate (the client must refuse it), handshake headers, outbound order, Unicode and large frames, reconnect, and 12 simultaneous connections with no crossed messages.
- [x] `grpc.rs`: unary, server-streaming, error status and message, metadata both ways, TLS mismatch, invalid proto, missing method, a rich message round trip (oneof, maps, enums, 64-bit integers, bytes, nested messages), a stream cut off with an error after two messages (the two messages are kept), and well-known types (Timestamp, Duration, Any) in their JSON forms.
- [x] `mock.rs`: route precedence, disabled routes, `:param` and `*`, method case and `*`, query strings, OPTIONS preflight, CORS headers on every reply, content types, malformed input, busy port, port freed on drop, 40 concurrent connections, and a stalled client that does not block others (`src/mock/more_tests.rs`).
- [~] `ui.rs` (7 tests added: formatters, `time_ago`, colours, every theme builds; `Pal::from_theme` for every theme done): `hex`, formatters (`format_time/size/time_ago`), `method_color/pill` for every method.
- [~] `app` logic: autocomplete insert with multibyte text is tested. `pillify` (unterminated and nested openers, empty and blank braces, newlines, multibyte text, tags versus variables, a property over random text) and `env_paths` (arrays, prefixes, depth, dotted keys) are tested; a pillify bug was fixed: an unterminated `{%` hid every later pill. Tab validity per request kind is a single tested rule (`tab_shown_for` in `src/app/state/editor.rs`), matching the tab strip.
- [ ] Mount `Insomnia` headless; drive actions (`NewRequest`, `SendRequest`, `GoDashboard`, …) and assert model state.
- [ ] Snapshot tests: `render_to_image` for each scene in `debug_scene` compared against committed reference PNGs with a tolerance. Blocked: the test platform has no headless renderer (`render_to_image not available: no HeadlessRenderer configured`). The screenshot path works under `xvfb-run` with `scripts/screenshots-xvfb.sh`, but a capture can be taken before the scene has drawn (the `get` scene came out black), so pixel comparisons are flaky until capture waits for a frame.
- [x] Interaction tests (`src/view_tests/interactions.rs`): autocomplete insert, tab switching, menu open and dismiss, rename and empty-name dialogs, import (refusal and cURL), the environment manager (create, edit JSON valid and invalid, rename, return from the name dialog), sidebar drag and drop (state level and a real pointer drag), and the sidebar filter (narrowing, no matches, clearing).
- [~] End-to-end tests against local servers: app-level HTTP send (`view_tests/sending.rs`), WebSocket echo through the app (`view_tests/e2e.rs`), the mock server through the app's toggle and send path (`view_tests/e2e.rs`), and the gRPC echo at module level. Still open: gRPC through the app. Limit: the gpui test scheduler rejects cross-thread wake-ups, so the app's WebSocket connect action cannot run in a test; the test opens the socket directly and covers send, open and disconnect.
- [x] Property tests (`proptest`) in `src/property.rs`: `interpolate`, `json_filter`, `host_matches`, `path_matches`, cURL and importer no-panic, URL building, and the export→import round trip.
- [x] Fuzz targets in `fuzz/`: `import_any`, `from_curl`, `interpolate`. Each ran for 3 minutes with no crashes. Build with `cargo fuzz run -D <target>`: the default release profile fails to compile gpui's macro crate under the fuzzing flags.
- [x] Concurrency tests: 40 concurrent mock connections, a stalled mock client, 12 simultaneous WebSocket connections with no crossed messages, and a 200-message flood on one WebSocket.

## Phase 4 — CI/CD pipelines (GitHub Actions)

gpui needs macOS runners (Metal). Use `macos-15` (Apple Silicon) and `macos-15-intel` (Intel) where a matrix is needed. `macos-14` and `macos-13` were retired from the runner list and jobs on them are cancelled before a runner starts.

- [x] First cut of `.github/workflows/ci.yml` written (fmt, clippy, test on `macos-15`) — **untested on GitHub until the repo is pushed**; the
      remaining jobs below are still open.
- [x] `.github/workflows/ci.yml` on push/PR:
  - [x] `fmt` — `cargo fmt --all -- --check` (pinned nightly, Linux runner)
  - [x] `clippy` — `cargo clippy --all-targets --all-features -- -D warnings` (matrix: Linux, macOS, Windows; `--all-targets -- -D warnings`; `--all-features` still to add)
  - [x] `test` — `cargo test --all-features` (cache with `Swatinem/rust-cache`) (matrix: Linux, macOS, Windows; not yet run on GitHub)
  - [ ] `coverage` — `cargo llvm-cov` with the threshold from Phase 3; upload `lcov.info` to Codecov/Coveralls and comment on PRs
  - [x] `deny` — `cargo deny check` + `cargo audit` (`cargo deny check` and `cargo audit` jobs)
  - [ ] `docs` — `cargo doc --no-deps` with `RUSTDOCFLAGS=-D warnings`
  - [ ] `snapshots` — headless screenshot tests; upload diffs as artifacts on failure
  - [x] `typos` + markdown lint
- [~] `.github/workflows/release.yml` on tag `v*` — written (untested on GitHub): builds and tests on Linux, Apple Silicon macOS and Windows, publishes archives plus SHA256SUMS. Signing, notarization, .dmg/.msi, Intel macOS and SBOM still open:
  - [ ] build `--release` for `aarch64-apple-darwin` and `x86_64-apple-darwin`
  - [ ] bundle `.app`, create universal binary (`lipo`), build a `.dmg`
  - [ ] **code-sign and notarize** (Apple Developer ID cert + `notarytool`; secrets in GitHub Environments)
  - [ ] generate checksums + SBOM (`cargo cyclonedx`), publish a GitHub Release with notes from `CHANGELOG.md`
- [ ] `.github/dependabot.yml` for Cargo and GitHub Actions; pin Actions by SHA.
- [x] `.github/workflows/nightly.yml` — fuzz run (each `fuzz/` target for 300 s, crash inputs uploaded), `cargo update` + full test, and `cargo outdated` as a report that cannot fail the job. — written and passes `actionlint`; not yet run on GitHub.
- [ ] **Upstream tracking automation** (documented in README "Keeping up with upstream Insomnia"):
  - [ ] `upstream.lock` recording the aligned Insomnia tag/sha; show it in the About dialog at build time.
  - [ ] `scripts/sync-upstream` — regenerate `assets/themes.json`, re-extract design tokens, diff the export schema and the `insomnia.*` script API,
        and emit a drift report (Markdown) plus a checklist of upstream features with no counterpart here.
  - [ ] `.github/workflows/upstream-sync.yml` — weekly + manual; compares the latest `Kong/insomnia` release to `upstream.lock`, runs the script,
        opens/updates a single `chore(upstream): sync to <tag>` PR (never pushes to `main`), labels follow-up issues `upstream`.
  - [ ] Import golden tests built from upstream fixtures so a format change fails CI instead of silently breaking imports.
  - [ ] Licence guard: block the sync PR if upstream's licence file changed.
  - [ ] Optional: hand `upstream` issues to an AI agent for a first-draft PR; human review required, never auto-merged.
  - [ ] Conventional Commits + `release-please` (or `cargo-release`) to bump `Cargo.toml`, update `CHANGELOG.md` and tag releases automatically.
  - [ ] Reconcile with Phase 1: the tracker must only read upstream for compatibility data (formats/API surface), not copy branded assets.
- [ ] Branch protection: required checks = fmt, clippy, test, coverage, deny.
- [ ] PR template, issue templates, `CODEOWNERS`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`.
- [ ] Linux/Windows: gpui supports them, but this app is macOS-only today (macOS menus, `Menlo`, keychain paths). Decide scope; if
      cross-platform is wanted add a Linux/Windows job and fix platform assumptions (fonts, data dir via `dirs`, shortcuts ⌘→Ctrl).
- [ ] Reproducible local equivalent: `justfile` with `fmt`, `lint`, `test`, `cov`, `ci` targets mirroring the pipeline.

**Done when:** a PR cannot merge unless every job above is green, and tagging `vX.Y.Z` produces a signed, notarized `.dmg`.

---

## Phase 5 — Remaining product work

### 5.1 Parity gaps already known

- [~] gRPC: client-streaming and bidirectional streaming are done: a live call per request (`src/grpc/stream.rs`), Send queues a message into it, "End stream" closes the sending side, and the response pane shows the per-message log. Still open: per-message editing and replay, cancellation, per-call TLS/CA options, reflection (server reflection instead of a local `.proto`), multiple proto files/imports with include paths.
- [x] WebSocket: binary messages (hex input, refused when not hex), auto-scroll of the log (follows new rows until the reader scrolls up), message history/reuse (last 20, recall from the bar), subprotocols (logged), ping/pong controls, per-connection TLS options (a per-request verify switch for `wss://`). Tested in `ws.rs` and `view_tests/realtime.rs`.
- [ ] Client certificates: PKCS#12 (`.p12/.pfx`) and passphrase-protected PEM keys.
- [~] Mock server and Runner: moved out of the header bar into one Tools menu (Collection Runner, Mock Server, Certificates). Not done: mocks as their own collection type or dashboard card.
  collection-level action with a results view, iteration count, delay, data-file iterations, and per-request pass/fail details.
- [~] URL/variable UX: done — a click on a pill selects its text, hovering shows what it resolves to (an info line under the URL bar, not a floating tooltip), and typing `{%` offers the built-in tags (`uuid`, `now`, `timestamp`, `response`). Tested in `view_tests/url_pills.rs`. Not done: an inline edit popover, and autocomplete for header values and bodies.
  auth and environment editors; popup positioning/overlap with tabs; keyboard-test with real input.
- [x] Environments: colours (a dot in the list and six swatches in the manager), private environments (a switch that keeps them out of git sync), sub-environments nested under other environments ("Nested in…", loops refused), per-folder environments (a JSON object applied inside the collection's chain: base, then folder environments outer to inner, then the active environment chain), import/export of private flags and nesting, and secret masking (values under keys named like token, secret, password, key or credential are shown as •••• in the timeline and the sent body; the key-name rule is a heuristic). Tested in `model/tests/environments.rs`, `io/insomnia/mod.rs` and `view_tests/nested_envs.rs`.
- [~] Request features to audit against the importers' output: GraphQL schema introspection + autocomplete, binary/file body (done: a "Binary File" body kind whose path is chosen with "Choose file…"; the send streams the file from disk, a missing file is reported before sending, curl export uses `--data-binary @path`, and codegen embeds the text only when the file is UTF-8), per-request
  settings (done: send cookies, store cookies and follow redirects, in the request's sidebar menu under Settings, imported and exported as
  Insomnia's `settingSendCookies`/`settingStoreCookies`/`settingFollowRedirects`; timeout and SSL validation stay app-wide, as in Insomnia), per-request proxy, cookie editor per jar.
- [~] Response: done — Save Response As… and Copy Response Headers; the Console tab shows the request as sent and the response body (a full-bytes toggle; long bodies are cut short with a note). Partly done — a PDF response is not rendered (a save button instead); search-in-response is gpui-component's built-in ⌘F panel on the response editor, tested to step between matches (`find_in_the_response_steps_through_the_matches`); large bodies are still held in memory and only the display is cut at 3 MB (no streaming to disk); HTML/XML/image preview not re-checked in this batch.
- [~] Collection features: folder-level headers, auth and pre/post scripts are done (the folder's Settings menu entry; requests inherit them, with request headers overriding folder headers of the same name, Inherit auth taking the nearest folder that sets auth, and scripts running outermost first before the request and innermost first after; imported and exported as Insomnia's request_group fields). Done since: moving a folder or request to another collection (refused for a missing target), global search (⌘P, "Quick Open", finds by name or URL), open tabs kept per collection and restored, unsaved changes avoided because every edit saves at once. Partly done: keyboard shortcuts can be overridden in the data file (`settings.shortcuts`), with no settings UI yet. Still open: request ordering is kept in the item list but has no test of its own.
- [~] Plugins: a plugin manager is done in Preferences (one switch per file; a switched-off plugin is not run by requests or tags; Reload reports the count). Plugin files are read on every request, so there is no separate reload step. Not done: the plugin spec page and the `require` shim.
  (`path`, `crypto`, `fs` read-only) — decide whether to embed Node (large) or stay sandboxed.
- [ ] Git sync: real conflict handling, branches, diff view, credentials via system keychain; tested against a bare remote.
- [~] Settings: done — interface zoom (70–200 % stepper, applied as the window's rem size; the row sits above the theme grid, settings rows wrap so the control moves under its label at large zoom, covered by a test at 200 %), request timeout and redirect steppers, certificate validation switch, proxy with credentials in the URL (`http://user:pass@host`, tested against a local proxy that checks the Basic header; the password is stored in the data file in plain text). Still open: a separate font-size setting and editor options.
- [ ] Accessibility: keyboard-only operation of every control, VoiceOver labels, focus rings, reduced motion.
- [ ] Localization scaffolding (strings in one place).

### 5.2 Security hardening

- [ ] Secrets at rest: store OAuth tokens/passwords/API keys in the macOS Keychain, not plain `data.json`.
- [x] Atomic, versioned `data.json` with backup rotation and a migration framework; corruption recovery instead of silent reset. — done: corrupt files are kept as `data.json.corrupt-<time>`, writes are fsynced, the file carries `format_version` (legacy files are version 0 and migrated on load), files from a newer build are moved aside rather than loaded, and the last 3 backups are kept (`data.json.bak1..3`, refreshed at most hourly).
- [~] Plugin/script sandbox review (`boa_engine` limits, no filesystem/network), resource caps, timeouts. — done: loop and recursion limits are tested; a 10 s wall-clock limit (`script::SCRIPT_TIMEOUT`) returns an error and stops waiting. Not done: a formal review of the boa configuration. The abandoned thread still stops at the loop limit.
- [~] TLS: verify defaults, expose "disable verification" per request only with a visible warning. — done: verification is on by default and pinned by a test. Done: a per-request "Verify TLS certificate" switch for HTTP(S) and WebSocket requests (gRPC excluded). Off accepts any certificate for that request only, and the timeline logs "Server certificate is not verified for this request". Tested in `http/tests/send_edges.rs` and `view_tests/body_actions.rs`. Not done: a warning banner in the request itself; the switch only shows in request settings.
- [x] Threat-model note in `SECURITY.md` (imports of untrusted collections, plugin execution, mock server bound to loopback only). — written: assets, untrusted inputs, script sandbox, TLS, local services, out of scope, supply chain. Open gaps are marked in the document.

### 5.3 Performance and reliability

- [ ] Profile startup, large collections (10k requests), large responses (100 MB), long-running WebSocket logs (cap + virtualized list).
- [x] Replace the 150 ms polling repaint for WebSocket with channel-driven notifications. The connection thread signals a `futures` channel on every log entry; the view repaints only then (covered by a test).
- [~] Remove `unwrap()` panics on poisoned mutexes; add a panic hook that writes a crash log and offers to restore. — done: a panic hook writes `crash-<time>.log` (not yet exercised by a real panic).
- [x] Release profile: `lto`, `codegen-units = 1`, `strip`; measure binary size; drop unused features (`test-support`, `runtime_shaders` once the full Xcode toolchain is used in CI). — done: `lto = "thin"`, `codegen-units = 1`, stripped. The release build takes about 7 minutes here and gives a 55.7 MB binary.

### 5.3b Benchmarks against Insomnia

Goal: a reproducible, published comparison between the official Insomnia desktop app and this app's equivalent workflow, so
"faster and lighter than Electron" is a measured claim, not a marketing one. Linux is the first benchmark platform (Phase 5.4b);
macOS and Windows follow once their CI runners exist.

Method (applies to every benchmark):

- [ ] Pin both apps: the Insomnia release from `upstream.lock` and this app's tagged build. Record versions, OS, CPU, RAM, GPU, and
      display scale in every result file.
- [ ] Use the same workload on both sides: the same collection exported from Insomnia (v4) and imported into this app, pointing at
      the same local test server (fixed responses, no internet).
- [ ] Repeat every measurement at least 10 times after a warm-up run; report median, p95 and the run-to-run spread. Discard runs with
      obvious interference (checked by recording system load).
- [ ] Measure the installed release binaries, not debug builds. For Insomnia that means the packaged Electron app, including helper processes.
- [ ] Store raw results as CSV/JSON under `bench/results/<date>-<platform>-<version>.json`, and generate a Markdown summary from them.
- [ ] The benchmark harness is ours and open source; it drives the apps only through public interfaces (CLI launch, the UI
      via Xvfb + `xdotool` on Linux, and the local test server). No Insomnia code is copied into the harness.

Metrics and tooling:

- [ ] **Cold startup**: time from process launch to first window painted and to first interactive frame. Tool: `hyperfine` for
      the process, plus an in-app `--bench-startup` timer that prints when the first frame is presented.
- [ ] **Idle resources**: resident memory (RSS, summed across all child processes), CPU % over 60 s idle, and open file descriptors/threads.
      Tool: `/proc/<pid>` sampling on Linux, `psutil`-style sampler in the harness.
- [ ] **Binary and install size**: size of the release artifact, the installed size, and the size after first launch (cache).
- [ ] **Send latency**: time from "Send" to response rendered, for 1, 100 and 1,000 requests against the local server, both sequential
      and with a concurrency of 10. Tool: an external driver using the UI or the CLI where possible; in-app timing for our side.
- [ ] **Throughput**: requests/s sustained over 60 s at concurrency 1, 10 and 100.
- [ ] **Large response**: load time and peak memory for 10 MB, 100 MB and 1 GB JSON/text bodies, including JSONPath filter and
      response search. Insomnia is expected to be the weakest here; measure it honestly.
- [ ] **Large collection**: open time, memory and filter/search latency for 1k, 10k and 50k requests in a folder tree.
- [ ] **Input and rendering latency**: keypress-to-paint latency in the URL bar and body editor, and frame time while scrolling a
      10k-line response. Tool: `xdotool` timestamps + frame timing from the app; measured with the same screen recording
      method on both apps.
- [ ] **Import/export**: time to import each supported format (Insomnia v4, Postman v2.1, HAR, OpenAPI, cURL) at 1k and 10k entries,
      and to export back to Insomnia v4.
- [ ] **Code generation**: time to generate client code for every supported language for a 1,000-request collection.
- [ ] **WebSocket**: messages/s and log-view memory for a 60 s echo session at 100 and 10,000 messages/s.
- [ ] **gRPC**: unary calls/s and server-streaming messages/s against a local tonic server; compare against Insomnia's gRPC client
      where it supports the same proto.
- [ ] **Script execution**: time for a pre-request script that runs 10,000 simple operations (our `boa_engine` vs Insomnia's Node runtime).

Reporting and guardrails:

- [ ] Each metric gets a target (`faster`, `same`, `slower`, `not supported`) and a short explanation. Where Insomnia is faster, say so.
- [ ] A `bench/README.md` documents how to reproduce every number, including the exact commands and the local test server.
- [ ] Nightly CI job (`bench.yml`) runs a reduced subset on Linux and fails the job when startup, idle RSS or send latency regress
      by more than 10 % against the last published result. Full runs are manual and results are committed only from tagged releases.
- [ ] Benchmark results are published in the README and the docs, with the date, versions and hardware.
- [ ] Before publishing any comparison, check the Insomnia licence and terms for benchmarking and publication; if they restrict
      publishing results, publish only our own numbers with the method and let readers repeat the test themselves.

**Done when:** `bench/` contains a harness that reproduces every metric above on Linux, a committed results file for the current
tagged release, and the README comparison table is generated from that file, not written by hand.

### 5.4 Packaging and docs

- [ ] `.app` bundle with `Info.plist` (bundle id, version, URL scheme for `ws://`/`http://` open-with if wanted, UTIs for `.json` collections), icon, entitlements.
- [ ] Homebrew cask / tap once releases exist.
- [ ] Auto-update (Sparkle or a minimal GitHub-release check).
- [ ] (README itself is Phase 1b.) User docs (mdBook): quick start, environments & templating, scripting API, plugin spec, import/export formats, keyboard shortcuts.
- [ ] `CHANGELOG.md` (Keep a Changelog) and semantic versioning; bump from `0.1.0`.

### 5.4b Cross-platform packages and package-manager distribution

Target platforms: **macOS** (Apple Silicon + Intel), **Linux** (x86_64 + aarch64; Linux is the first platform we test on
in this environment), **Windows** (x86_64; aarch64 if the toolchain allows). Every package below is built and published
by the release workflow from the same tag, so each package manager gets the same version and checksums.

Prerequisites (must land first):

- [ ] Platform-neutral data/config directories via `dirs` (`~/Library/Application Support` on macOS, `~/.local/share` on Linux,
      `%APPDATA%` on Windows). Migrate the old macOS-only path with a one-time move (Phase 1.1).
- [ ] Replace macOS-only UI assumptions: the native menu bar (use an in-window menu on Linux/Windows), `Menlo` font
      (per-platform monospace fallback), ⌘ shortcuts → Ctrl on Linux/Windows, keychain (Phase 5.2 per-OS secret store).
- [ ] CI matrix for every platform: `ubuntu-latest` (x86_64) and `ubuntu-24.04-arm`, `windows-latest`, `macos-15`, `macos-15-intel`.
      Add the system packages gpui needs on Linux (Wayland/X11, xkbcommon, fontconfig, ALSA, vulkan) and run the test suite
      under Xvfb (`xvfb-run`) so the Linux job exercises the GUI tests.
- [ ] Release-profile build per target, with checksums (`SHA256SUMS`) and an SBOM for each artifact.

Per-platform packages:

- **macOS**
  - [ ] `.dmg` (signed + notarized, Phase 4) — direct download from GitHub Releases.
  - [ ] Homebrew cask in a tap (`homebrew-<name>` repo), then submit to `homebrew-cask` once it has users.
  - [ ] Homebrew formula for the CLI-only parts if they ever ship separately (optional).
  - [ ] MacPorts port (optional, after the cask).
- **Linux**
  - [ ] `.deb` (Debian/Ubuntu) via `cargo-deb`; host an apt repository (signed) on GitHub Pages or Cloudsmith.
  - [ ] `.rpm` (Fedora/openSUSE) via `cargo-generate-rpm`; host a yum/dnf repository.
  - [ ] AppImage — portable single file for any distro.
  - [ ] Flatpak (Flathub manifest, `org.<name>.App` id, desktop + metainfo file, screenshots for the store listing).
  - [ ] Snap (Snap Store, `strict` confinement, interfaces for network and the git sync directory).
  - [ ] AUR package (`<name>` and `<name>-bin`) for Arch.
  - [ ] Nix flake (`nix run github:…`) and nixpkgs submission once stable.
  - [ ] Homebrew on Linux (the same tap as macOS, Linux bottles).
- **Windows**
  - [ ] Signed MSI (WiX) and/or signed NSIS `.exe` installer; code-signing certificate stored in GitHub Environments.
  - [ ] `winget` manifest (`microsoft/winget-pkgs` PR, validated with `wingetcreate`), updated on every tag.
  - [ ] Scoop bucket (`scoop-<name>` repo, manifest with `autoupdate`).
  - [ ] Chocolatey package (`choco push`, with a verification script and the checksum in the package).
- **Cross-platform / language ecosystems**
  - [ ] `cargo install <name>` — publish the crate to crates.io (`cargo publish --dry-run` in CI).
  - [ ] Docker/OCI image is **not** planned (GUI app); say so in the README instead.
  - [ ] Publish a checksum-verified install script (`install.sh` for macOS/Linux) that picks the right artifact; no `curl | sh`
        without a checksum check.

Release process:

- [ ] One `release.yml` run per `v*` tag builds every artifact above, uploads them to the GitHub Release, and then opens
      the PR/update for each package-manager repo (winget, Scoop, Chocolatey, Homebrew tap, AUR, Flathub, Snap, Nix) with the new
      version and hashes. A package-manager publish step never runs for a tag that failed any earlier job.
- [ ] Credentials for each registry (Chocolatey API key, Snap store token, Flathub PR, AUR SSH key, Cloudsmith key, winget token)
      live in GitHub Environments, scoped to the release job only.
- [ ] Each package is smoke-tested on its own platform in CI after publish: install, launch headless (Xvfb on Linux),
      check the version string.

**Done when:** `brew install --cask <name>`, `winget install <name>`, `scoop install <name>`, `choco install <name>`,
`apt install <name>` (from our repo), `flatpak install flathub <id>` and `snap install <name>` each install the latest tagged release
on the matching platform, and `cargo install <name>` builds it from crates.io.

### 5.5 Explicitly out of scope

- Cloud sync, teams, organizations, sign-in, and anything needing a proprietary backend. Replace with the git-based sync above;
  remove the dead UI for them in Phase 1.3.

---

## Deferred — remaining code splits (later)

Not started. Pick up after the app-quality work.

- [ ] `views/workspace/sidebar.rs` `render_sidebar` (~157 lines): header bar, "…" workspace menu, empty state.
- [ ] `app/state/init.rs` `new` (~100 lines).
- [ ] `overlays/modals/mock.rs` (~133 lines).
- [ ] `views/request/tabs/query.rs` (~131 lines).
- [ ] `views/tabs.rs` tab strip (~129 lines) and a second ~112-line function.
- [ ] `app/actions/mock.rs` (~127), `app/actions/items.rs` (~116), `app/actions/request.rs` (~114).
- [ ] `views/request/mod.rs` `request_send` (~111), `overlays/settings/env.rs` (~110).
- [ ] Files still over ~350 lines: `views/request/tabs/mod.rs`, `views/request/mod.rs`, `model/types.rs`, `app.rs`, `script.rs`, `sidebar.rs`, `http/tests/send.rs`.

## Phase 6 — Rebrand and de-branding (LAST)

Deferred on purpose: the project keeps the name `insomnia-rs` until every feature in Phases 0–5 is done. Window title and menu
now read `insomnia-rs`. The new name, icon and copy are chosen at the end of the roadmap, and this phase is the last thing before release.

### Original Phase 1 — Remove Insomnia / Kong business and brand content

Goal: a clean-room, generically-named API client that can be published without trademark or licensing problems.
Compatibility with _Insomnia file formats and script API_ is a feature and is kept (see "Keep" below).

#### 1.1 Pick a product name

- [ ] Choose a new name and crate/binary name (placeholder: `restler`). Check it is free on crates.io, GitHub and as a trademark.
- [ ] Rename crate in `Cargo.toml`, binary, window title, macOS menu title (`src/main.rs`), About dialog, README.
- [ ] Rename data directory from `~/Library/Application Support/insomnia-rs/` to the new name **with a one-time
      migration** that moves the old directory (`data.json`, `plugins/`) so existing users lose nothing.
- [ ] Rename env vars `INSOMNIA_SHOT`, `INSOMNIA_SCENES`, `INSOMNIA_DEBUG_FONTS` to the new prefix (and update README).
- [ ] Rename git-sync file suffix `<name>.insomnia.json` (`src/app.rs`) to `<name>.collection.json`; keep reading the old suffix.
- [ ] Rename temp dir prefix `insomnia-grpc-*` in `src/grpc.rs` tests and the `User-Agent` string (`insomnia-rs/0.1.0`).

#### 1.2 Remove the logo and look-alike branding

- [ ] Replace the purple-disc/crescent mark (`logo()` in `src/views.rs`) with an original logo; replace the dashboard
      and empty-state artwork.
- [ ] Create an original app icon (`.icns`) for the bundle (Phase 5).
- [ ] Decide on the colour identity: the default theme's accent purple is Insomnia's brand colour. Either ship a distinct default
      palette or keep the neutral dark/light themes only.
- [ ] Review the 18 bundled themes (`assets/themes.json`, generated from Insomnia's `plugins/themes`). Keep only themes that are
      generic or clearly licensed (Solarized, Dracula-style palettes are fine with attribution); drop or rename anything
      that is Insomnia-specific (e.g. "Insomnia Default", "Designer", "Purple", "Pollen"…) or re-create originals.
- [ ] Remove the git-ignored Insomnia source dependency from tooling (`scratchpad/th/dump.mjs` was a one-off; do not commit it).

#### 1.3 Remove copied code/design that is Kong's

- [ ] Audit every file that was "ported from" Insomnia (`src/ui.rs` design tokens ported from `ui/css/main.css`,
      `src/views.rs` Tailwind class mapping from `routes/organization.tsx`, `src/icons.rs` layout) and either rewrite from
      scratch or keep with the Apache-2.0 notice (Insomnia core is Apache-2.0; confirm per file/commit and keep `NOTICE`).
- [x] `LICENSE-APACHE` + `LICENSE-MIT` added (dual `MIT OR Apache-2.0`, `license` set in `Cargo.toml`, README section). Copyright line is
      "insomnia-rs contributors" — update to the final project name/holder in Phase 1.
- [ ] Add a `NOTICE`/`THIRD_PARTY_LICENSES.md` covering: ported
      Apache-2.0 material, FontAwesome Free (`assets/fa-solid-900.ttf`: icons CC BY 4.0, font OFL 1.1 — attribution required),
      every crate licence (generate with `cargo about`/`cargo deny`).
- [ ] Remove "modelled on Insomnia" / "ported from Insomnia" wording from the UI strings, doc comments and README; describe
      compatibility factually ("imports Insomnia v4 exports") instead.
- [ ] Remove the product-specific UI that only makes sense for Kong's business: "Local Project" naming copied from Insomnia's
      org/project model, the (inert) cloud/team/sign-in affordances, "Preferences" sections for cloud features, and any
      Insomnia-specific upsell or documentation links.
- [ ] Remove Insomnia-specific copy in the Docs/About/Import dialogs (`src/overlays.rs`).

#### 1.4 Keep (deliberate compatibility, not business content)

- Import/export of the Insomnia v4 format, Postman, HAR, OpenAPI, cURL — keep; label by format name only.
- The `insomnia.*` / `pm.*` scripting object and `{% %}` / `{{ _.x }}` template syntax — keep as a compatibility layer,
  but expose a neutral primary alias (e.g. `api.*`) and document `insomnia`/`pm` as aliases.
- Plugin shape (`requestHooks`, `responseHooks`, `templateTags`) — keep; document it as our own spec.

**Done when:** `grep -ri "insomnia\|kong"` over `src/ assets/ README.md Cargo.toml .github/` only hits the
compat code paths listed above, and a first-time user cannot mistake the app for Insomnia.

---

### Original Phase 1b — Rewrite the README (do right after the rename)

The current README is a developer scratchpad. Replace it with a proper project README. It must contain:

- [ ] **Title, one-line description, status badge** (CI, coverage, licence) and a screenshot/GIF of the app (generated with the screenshot hook).
- [ ] **Motive / why this exists** — written honestly: an experiment to see how far an AI agent can take a from-scratch, native,
      GPU-rendered (gpui) API client in Rust that is compatible with the common Insomnia/Postman workflow, without Electron. State what it is
      for (fast native HTTP/WebSocket/gRPC client, local-first, git-based sync) and what it is _not_ (a drop-in replacement for the commercial product,
      no cloud/team features).
- [ ] **AI-built disclosure**, prominent and near the top (not buried):
  - [ ] State plainly that the code was written by an AI coding agent (Claude, via Claude Code) under human direction, and name the human maintainer's role
        (requirements, review, decisions).
  - [ ] Explain what that means for users: it has not had a security audit, may contain bugs the tests do not cover, should not yet be trusted with
        production secrets, and the test/coverage status is published in the CI badge rather than claimed in prose.
  - [ ] Explain what that means for contributors: AI-assisted PRs are welcome but must be reviewed, tested and disclosed; link `CONTRIBUTING.md`.
  - [ ] **AI resource disclosure** — a section in the README (and a `docs/ai-usage.md` it links to) stating what the build cost in AI
        resources, so readers can judge the work and reproduce the cost estimate:
    - [ ] Number of agent sessions, the model(s) used (exact model IDs, with the dates each was used), and whether any fallback or
          model switch happened during a session.
    - [ ] Total input, output and cached tokens per model, taken from the session logs or the usage dashboard, not estimated from memory.
    - [ ] Estimated cost in USD at the list price on the day of use (with the price source linked), and the subscription plan, if any.
    - [ ] Wall-clock time and number of agent-driven commits/PRs, plus the human hours spent on review, direction and testing.
    - [ ] What the agent did and did not do (e.g. agent wrote most code; a human ran the signing and store submissions), in one table.
    - [ ] A short "how to update this section" note: a script or checklist that regenerates the numbers at each release, so the figures
          stay current instead of frozen at the first release.
    - [ ] Mirror the same summary in the About dialog and `CONTRIBUTING.md` (linked, not repeated in full).
    - [ ] Keep the numbers honest: state when a figure is an estimate, and never omit the token totals because they look large.
  - [ ] Note that it is an independent project, **not affiliated with, endorsed by, or sponsored by Kong Inc. or the Insomnia project**, and that
        "Insomnia" is a trademark of its owner (only referenced for file-format compatibility).
- [ ] **Features** list, split into _Done_, _Partial_ and _Not planned_ (mirrors PLAN.md Phase 5), with no overclaiming.
- [ ] **Requirements** — macOS version, Rust toolchain (edition 2024, pinned via `rust-toolchain.toml`), Xcode Command Line Tools vs full Xcode
      (the `runtime_shaders` Metal fallback), network access for first build, disk space (a debug `target/` is ~18 GB — say so).
- [ ] **How to run** — `cargo run` (debug) and `cargo run --release`, where data is stored (`~/Library/Application Support/<name>/`), how to reset it,
      keyboard shortcuts table, how to add plugins, how to open an existing Insomnia/Postman/HAR/OpenAPI export.
- [ ] **How to build** — debug vs release, universal binary, building the `.app`/`.dmg` (links to the Phase 5.4 script), cross-checking with
      `cargo build --locked`, common build errors and fixes (Metal shader tooling, linker memory, `test-support` feature).
- [ ] **How to test** — `cargo test`, `cargo clippy`, `cargo fmt --check`, `cargo llvm-cov`, running the headless screenshot hook
      (`<PREFIX>_SHOT`/`<PREFIX>_SCENES` and the scene list, with the warning that it must never touch real user data).
- [ ] **Project layout** — one line per module (`model`, `http`, `io`, `codegen`, `script`, `plugins`, `ws`, `grpc`, `mock`, `ui`, `app`, `views`, `overlays`).
- [ ] **Compatibility** — which import/export formats and script-API aliases are supported, and the known differences from Insomnia.
- [ ] **Security & privacy** — data stays local, nothing is sent anywhere except the requests the user makes, link `SECURITY.md`.
- [ ] **Contributing, licence, third-party notices, acknowledgements** (gpui/Zed, gpui-component, FontAwesome, reqwest, tonic, boa, etc.).
- [ ] Keep README and PLAN.md in sync: PLAN.md is the roadmap, README is what exists today; CI fails if the README's "How to build/test"
      commands do not run (a `readme-commands` job executes the fenced commands marked `<!-- ci -->`).
- [ ] Add the AI-disclosure note to the **About dialog**, the **release notes template** and `CONTRIBUTING.md` so it is consistent everywhere.

**Done when:** a stranger can clone the repo, follow the README top to bottom on a clean Mac, run and build the app, understand why it exists,
and cannot miss that it was built by AI.

---

---

## Suggested order of work

1. Phase 0 (push) → 2. Phase 2 (fmt + clippy to zero; quick win, unblocks CI) → 3. Phase 4 CI skeleton (fmt/clippy/test only) →
2. Phase 2b static analysis → 5. Phase 3 refactor + tests, ratcheting coverage in CI → 6. Phase 5 features, hardening, benchmarks and packaging,
   each with tests at 100% from day one → 7. Phase 4 release/signing → 8. Phase 6 rebrand and README (last) → first tagged release.

## Definition of done for the project

- No Insomnia/Kong branding, art or business features remain; compatibility code is clearly labelled.
- `fmt`, `clippy -D warnings`, `deny`, `audit` clean.
- 100% line and function coverage with only justified, annotated exclusions, enforced in CI.
- Every PR gated by CI; tagged releases produce a signed, notarized `.dmg` automatically.
- README covers motive, run, build, test and the AI-built disclosure; User docs, `LICENSE`, `NOTICE`/third-party licences, `SECURITY.md`, `CHANGELOG.md` present.
