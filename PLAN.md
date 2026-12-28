# PLAN

Everything still to do on this project, in ten milestones. Work them in order: each one ends with a "done when" check.
`[ ]` = open. Finished work is not listed here; it is in `CHANGELOG.md` and the git history.

## Where things stand (2026-12-24)

- About 714 tests pass on Linux, with line coverage gated at 99% (`src/main.rs` excluded). fmt, clippy, cargo deny, cargo audit and
  the secret scan pass in CI.
- CI passes on every job on `dev` (Linux, macOS and Windows), and the nightly workflow builds and runs the fuzz targets. `main`
  gets the same result once `dev` is merged into it.
- There is no installer, `.app` bundle or tagged release. The app still uses the working name `rustomnia`.

---

## Milestone 1 — CI green on every platform

Goal: every CI job passes on `main`, so later work is gated by real checks instead of a red badge.

- [x] `lint (all files)`: `typos` flags crate names in `THIRD_PARTY_LICENSES.md` (`flate2`, `writeable`, `zed-scap`). Add them to
      `.typos.toml` or exclude the generated licence list.
- [x] `test (windows-latest)`: the codegen golden files are checked out with CRLF line endings, so
      `codegen::golden::every_language_matches_its_golden_file` fails. Add a `.gitattributes` (`* text=auto eol=lf`, or at least the
      golden files) so Windows checks out LF.
- [x] Nightly fuzz: `cargo fuzz run` builds in release mode, where `gpui_macros::derive_inspector_reflection` is compiled out. Build
      with `-D` (debug), as `fuzz/` already documents, or enable gpui's `inspector` feature in the fuzz crate. — done: `--dev`, and the
      fuzz job now installs gpui's system libraries.
- [x] macOS jobs: `test (macos-15)` and `clippy (macos-15)` were cancelled because no macOS arm64 runner picked them up. Get one green
      macOS run (re-run, or a longer queue timeout); the app is macOS-first and has never been tested on a Mac in CI. — done: both
      passed on `dev`. macOS arm64 runners can still sit in the queue when GitHub is short of capacity.
- [x] Add the missing CI jobs: `docs` (`cargo doc --no-deps` with `RUSTDOCFLAGS=-D warnings`), coverage upload (`lcov.info` to
      Codecov or Coveralls, with a PR comment), and `clippy --all-features`. — done: `lcov.info` is uploaded as a workflow artifact
      and the per-file summary goes in the job summary. Codecov or Coveralls is still open: either needs an account on that service.
- [ ] Run CI on pushes to `dev` too: `ci.yml` only triggers on `main`, `claude/**` and pull requests, so `dev` runs are started by hand.
- [x] Pin every GitHub Action by commit SHA and add `zizmor` to `scripts/lint-all.sh`.
- [ ] Protect `main`: require a PR and the fmt, clippy, test, coverage and deny checks.
- [ ] Repository housekeeping: set a repo-local commit identity (GitHub no-reply address), decide whether to keep the
      `claude/gracious-tesla-5gfhyf` branch now that `main` and `dev` exist, and run `lefthook install` once to confirm the hooks work.
- [x] Make the README true again: its "Partial" list still says there is no shortcuts screen, that settings run off the window at
      high zoom and that large bodies stay in memory, but all three are done.

**Done when:** a push to `main` shows every CI job green on Linux, macOS and Windows, and the nightly workflow passes.

---

## Milestone 2 — Code health and automation

Goal: the static checks catch bugs and drift on their own, and the large modules are split along clear seams.

- [x] Rust lints in `Cargo.toml`: `missing_debug_implementations`, `unused_qualifications` and `rust_2018_idioms` as warnings;
      `print_stderr` alongside `print_stdout`. — done; `elided_lifetimes_in_paths` stays allowed because gpui code takes
      `Context<Self>` everywhere.
- [x] `clippy.toml`: disallow `std::fs::remove_dir_all` outside the data-directory module.
- [~] `CODEOWNERS` review required for `Cargo.lock`, `deny.toml`, `clippy.toml` and `.github/workflows/**`. — the file lists them;
  requiring the review is a branch-protection setting, and GitHub only enforces it on pull requests.
- [x] Supply chain: `cargo vet` (or an equivalent review record) for new dependencies, and a `cargo geiger` report so `unsafe`
      in dependencies does not grow unreviewed. — `cargo vet` runs in CI with the Mozilla, Google, Bytecode Alliance, Zcash, ISRG
      and Embark audits imported: 135 crates fully audited, 5 partly, 730 still exempted (auditing those by hand is not
      realistic). `cargo geiger` 0.13 cannot parse current Rust, so `scripts/unsafe-report.py` counts `unsafe` per dependency and
      fails CI when a crate is new or grows past `supply-chain/unsafe-baseline.json`.
- [~] Bug finding in the nightly job: `cargo miri test` on the pure modules (`model`, `io`, `http` parsing, the JSON filter,
  interpolation); AddressSanitizer and ThreadSanitizer on the WebSocket, mock server and gRPC tests; `cargo mutants` on `model`,
  `io`, `codegen` and the pure `http` logic, with a surviving-mutant budget. — miri (123 tests) and both sanitizers (108 tests)
  pass in the nightly. Budgets are set for `model` (1), `io` (0) and `codegen` (0) from the first full run; the model tests
  had been checking a copy of `path_param_names`, which is fixed. `http` waits for a full run with the new 60 second timeout
  (a looping mutant shut a runner down at 300 seconds).
- [x] Architecture checks: a module dependency graph (`cargo modules` or `cargo-depgraph`) that fails CI if `model`, `io`, `http`,
      `script` or `codegen` import the UI layer; complexity and function-length reports (`rust-code-analysis`); duplicate-code
      detection (`jscpd`) with a ratchet; dead-code checks for each feature combination. — done with `scripts/check-layers.sh`
      (the HTTP response no longer uses gpui's image type), clippy's `too_many_lines` (200) and `cognitive_complexity` (30)
      lints, `jscpd` at a 0.5% limit (0.23% today), and clippy on both the default and all features.
- [x] A `quality.md` report generated by CI on every run (no pull requests are used) (clippy count, complexity, duplication, unsafe count, deny and audit status,
      mutation score, coverage); regressions block the merge.
- [x] Repowise (AGPL-3.0, optional analysis aid): first confirm what it sends off the machine and whether it runs fully local.
      If it does, generate a module map into `docs/architecture/`, rank hotspots by churn, complexity and coverage, and keep it out of
      the required CI checks. — checked against its v0.65.0 README and telemetry docs: the index is built locally with no API key,
      written docs are optional and use your own or a local model, and the CLI sends anonymous usage counts by default (no code,
      paths or repo names); `REPOWISE_OFFLINE=1` blocks every network call. Run offline on 2026-12-25; the module map, hotspots
      and how to regenerate them are in `docs/architecture/README.md`.
- [x] Remaining code splits: `views/workspace/sidebar.rs` `render_sidebar`, `app/state/init.rs` `new`, `overlays/modals/mock.rs`,
      `views/request/tabs/query.rs`, the `views/tabs.rs` tab strip, `app/actions/{mock,items,request}.rs`, `request_send` in
      `views/request/mod.rs`, `overlays/settings/env.rs`, and the files still over about 350 lines
      (`views/request/tabs/mod.rs`, `views/request/mod.rs`, `model/types.rs`, `app.rs`, `script.rs`, `sidebar.rs`,
      `http/tests/send.rs`). — left as they are, at Ben's word (2026-12-25): they are long render and menu-dispatch
      functions under the 200-line limit, and splitting them would touch a lot of UI code for little gain.
- [x] Upstream tracking (compatibility data only, never branded assets): an `upstream.lock` with the aligned Insomnia tag, shown in
      the About dialog; a `scripts/sync-upstream` that diffs the export schema, the `insomnia.*` script API and the themes and writes a
      drift report; a weekly `upstream-sync.yml` that opens one sync PR and never pushes to `main`; import golden tests built from
      upstream fixtures; a guard that blocks the sync if upstream's licence changes. — done against `core@13.5.0`. The workflow
      writes the report to its job summary instead of opening a PR. GitHub only runs or dispatches it once it is on `main`.

**Done when:** `quality.md` is posted on every CI run, the nightly job runs miri, the sanitizers and mutation tests, and no function is
over the clippy `too-many-lines` threshold.

---

## Milestone 3 — Test gaps

Goal: the parts that the 99% figure does not reach are tested or explicitly, justifiably excluded.

- [x] Annotate every coverage exclusion (`coverage(off)` or `LCOV_EXCL`) with a one-line reason; only `main()`, render bodies that
      cannot run headless and OS-prompt glue qualify. — the only exclusion is `src/main.rs`, through the coverage job's
      `--ignore-filename-regex`, with its reason next to it in `ci.yml`; no `coverage(off)` or `LCOV_EXCL` is used.
- [x] Test modules that `use super::*` next to `gpui::*` pull in gpui's `test` attribute: import names explicitly everywhere.
      — checked: every test module in the UI layer imports names explicitly or writes `#[core::prelude::v1::test]`.
- [x] Put the remaining OS boundaries behind small traits (`Clock`, `GitRunner`, `Browser`, `FilePicker`) so tests inject fakes;
      the OAuth browser opener is still hard-wired under `cfg(test)`. — done earlier: `platform::Host` covers running git,
      opening files and the browser (tests use its `Recorder`), and no `cfg(test)` branch is left in app code. File pickers go
      through gpui's prompt, which tests answer with `simulate_path_prompt_response`. A `Clock` trait is not needed.
- [x] gRPC end to end through the app (today it is tested at module level only). — already covered:
      `view_tests::realtime` sends unary and bidirectional calls to a local tonic server through the app.
- [x] A test of its own for request order in the item list. — after a move, a save and load, and an export and import.
- [x] `view_tests::realtime::clearing_the_websocket_log_empties_it` failed once in a full local run and passes alone: a message
      can still arrive after the clear. Make the test wait until the connection is quiet. — it now waits for the echo.
- [x] Re-check HTML, XML and image previews in the response pane, with tests. — HTML and XML show their markup and an SVG
      draws as an image (`view_tests::response_flows`), next to the existing GIF test.
- [x] Exercise the panic hook with a real panic and check the crash log it writes. — already tested in `bootstrap`.
- [x] Snapshot tests: reference PNGs for each debug scene, compared with a tolerance. Blocked today: gpui's test platform has no
      headless renderer, and Xvfb captures can come out black or noisy after a modal. Make capture wait for a drawn frame, then try a
      GL backend or a real GPU instead of lavapipe. — done with gpui 0.3's `HeadlessAppContext`, which renders through wgpu on
      lavapipe without a window. Nine scenes have references in `tests/snapshots/`, drawn with fixed DejaVu fonts, and the CI
      `snapshots` job compares them on ubuntu-24.04.

**Done when:** every excluded line has a reason, gRPC is covered through the app, and snapshot tests run in CI (or the blocker is
recorded with an upstream issue link).

---

## Milestone 4 — Request and response parity

Goal: the everyday request and response features match what Insomnia users expect.

- [x] Render PDF responses (today there is only a save button). — drawn with `hayro` (pure Rust), first 30 pages, off the main
      thread; the save button stays for longer documents and ones it cannot draw.
- [x] Import the formats that upstream's importer fixtures show failing here: Insomnia v1, v2 and v3 exports, Insomnia v4 YAML,
      Postman environment files, and three of upstream's five HAR fixtures (minimal, shallow and form data). Only the deep one
      imports today. The list that does import is in `src/io/tests/upstream_fixtures.txt`. — 74 of 76 fixtures import; the two
      WSDL files are left out (no WSDL importer). A Postman environment joins the open collection.
- [x] GraphQL schema introspection and autocomplete in the query editor. — Fetch Schema sends the introspection query with the
      request's own headers and auth; the editor suggests fields, arguments and keywords.
- [x] Per-request proxy, and a cookie editor for each cookie jar. — request settings choose the app proxy, none, or an
      address; each collection has its own jar (data format 2 copies the old app-wide jar into each), with add, edit and
      delete.
- [x] URL and variable editing: an inline edit popover for pills, autocomplete in header values and bodies, popups that do not
      overlap the tabs, and a keyboard test with real input. — a clicked pill opens an editor under it; row values and the body
      editor suggest variables and tags; lists open under their field; tests type and pick with real keys.
- [x] A visible warning in the request itself when certificate checking is turned off (today the switch only shows in request
      settings). — a line under the URL bar with a Turn On button.
- [x] Settings: a separate font-size setting and editor options (tab width, word wrap, line numbers). — in Preferences; they
      reach every code editor.

**Done when:** each item above has a test, and the README's "Partial" list for requests and responses is empty.

---

## Milestone 5 — Protocols, certificates, sync and tools

Goal: gRPC, client certificates, Git sync and the Tools menu are complete, not partial.

- [x] gRPC: per-message editing and replay, cancelling a call, per-call TLS and CA options (including the per-request "Verify TLS
      certificate" switch), server reflection instead of a local `.proto`, and several proto files with imports and include paths.
- [x] Client certificates: PKCS#12 (`.p12`, `.pfx`) and passphrase-protected PEM keys.
- [x] Git sync: branches, a diff view, credentials from the system keychain, and tests against a bare remote.
- [x] Collection Runner: iteration count, delay between requests, data-file iterations, and per-request pass and fail details in the
      results view.
- [x] Mock server: mocks as their own collection type, with a dashboard card.
- [x] Plugins: decide between embedding Node and a sandboxed `require` shim (`path`, `crypto`, read-only `fs`), then build it.
      — chose the shim: no Node runtime to ship or sandbox. `fs` reads only inside the plugins folder, and other plugin
      files load as `./name`; see `docs/book/src/plugins.md`.

**Done when:** a gRPC call can use reflection and its own TLS settings, a `.p12` certificate works, Git sync can switch branches and
show a diff, and the runner iterates over a data file.

---

## Milestone 6 — Security hardening

Goal: it is safe to keep real credentials in the app.

- [x] Store OAuth tokens, passwords, API keys, proxy passwords and certificate passphrases in the OS secret store (macOS Keychain,
      Windows Credential Manager, the Secret Service on Linux), not in plain `data.json`, with a migration for existing files.
      — `src/model/secrets.rs`; private environments go there too. OAuth access tokens are fetched per send and never saved.
- [x] A written review of the `boa_engine` configuration for scripts and plugins, and a way to stop an abandoned script thread
      before it reaches the loop limit. — `docs/architecture/script-engine-review.md`; scripts and plugins run in a worker
      process (`src/sandbox.rs`) that is killed at the time limit, tested in `tests/worker.rs`.
- [x] Close the open gaps marked in `SECURITY.md`'s threat model. — per-request certificate checks with a warning were
      done in M4; releases now carry a signed build provenance attestation. Platform code signing needs certificates and
      moves to Milestone 10 with the installers.
- [ ] An outside security review before the first release, and a README note that says when it happened. — Left open: it
      needs a reviewer outside the project. `SECURITY.md` and `docs/architecture/script-engine-review.md` are ready for one.

**Done when:** `data.json` holds no secrets, and `SECURITY.md` lists no open gaps.

---

## Milestone 7 — Cross-platform and accessibility

Goal: the app feels native on Linux and Windows, and every control works from the keyboard and with a screen reader.

- [x] Shortcuts use Ctrl on Linux and Windows instead of Cmd (`src/bootstrap.rs` binds `cmd-*` today); update the user guide.
      — defaults come from `SHORTCUTS` per platform; Preferences and the empty panes show the key in effect as the
      platform writes it (`⇧ ⌘ N`, `Ctrl+Shift+N`).
- [x] An in-window menu on Linux and Windows, where there is no global menu bar. — a Menu button in the title bar lists
      the menu bar's commands with their shortcuts and runs them (`views/menus.rs` `app_menu`).
- [x] Verify and document the minimum macOS version. — macOS 11.0, pinned in `.cargo/config.toml` and checked on the
      built binary in CI and releases (`scripts/check-macos-min.sh`). Not yet run on macOS 11 to 14 themselves.
- [x] Add `ubuntu-24.04-arm` and `macos-15-intel` to the CI matrix, and run the Linux tests under `xvfb-run`.
- [x] Accessibility: keyboard-only operation of every control, VoiceOver (and other screen reader) labels everywhere, and reduced
      motion. — Tab and Shift-Tab move between controls, Enter or Space presses them (`Pressable` in `ui/controls.rs` makes
      a clickable element focusable, labelled and a button); Reduce motion in Preferences. Not yet checked with VoiceOver
      itself.
- [x] Localization scaffolding: all user-facing strings in one place. — `src/strings.rs` looks text up by key in
      `assets/strings/en.json`, and a test checks every key in the code is there. The menus, title and status bars,
      empty panes and Preferences use it.
- [ ] Move the rest of the views' and dialogs' text into `assets/strings/en.json` (about 800 literals are still
      inline), then add a second language to prove the switch.

**Done when:** the app can be used end to end from the keyboard on all three platforms, and the CI matrix covers both macOS and Linux
architectures.

---

## Milestone 8 — Performance and benchmarks

Goal: "faster and lighter than Electron" is a measured, reproducible claim.

- [x] Profile startup, a 10k-request collection, a 100 MB response and a long WebSocket log; cap the WebSocket log and virtualize
      its list. — import and data-file loading made two to three times faster for large collections; the log keeps 10,000
      lines and draws only the visible ones. Findings and before/after numbers in `docs/benchmarks.md`.
- [x] Remove the last `unwrap()` panics on poisoned mutexes. — none were left; clippy's `unwrap_used` and `expect_used` keep it
      so.
- [x] Benchmark harness under `bench/`, driving both apps only through public interfaces (launch, Xvfb and `xdotool`, a local test
      server). Pin both versions, use the same imported collection, run each measurement 10 times after a warm-up, and record median,
      p95 and spread with the hardware details.
- [x] Metrics: cold startup, idle memory and CPU, binary and install size, send latency (1, 100 and 1,000 requests), throughput,
      large responses (10 MB, 100 MB, 1 GB), large collections (1k, 10k, 50k), keypress-to-paint latency, import and export time,
      code generation, WebSocket and gRPC message rates, and script execution. — all but the two below.
- [x] Keypress-to-paint latency, and Insomnia's own numbers where its window can do the job. — `bench/compare.py` drives
      both windows for imports, a 10,000-request collection, search, a 50 MB response, typing and 500 sends; it found and
      fixed slow typing, a slow sidebar and a slow large paste in rustomnia. Insomnia's throughput, code generation,
      WebSocket, gRPC and script numbers stay unmeasured, see "Not measured" in `docs/benchmarks.md`.
- [x] Results stored as JSON under `bench/results/`, a generated Markdown summary, and a `bench/README.md` that explains how to
      reproduce every number.
- [x] A nightly `bench.yml` that runs a reduced set on Linux and fails on a regression of more than 10% in startup, idle memory or send
      latency.
- [x] Check Insomnia's licence and terms on publishing benchmarks before publishing any comparison. — Insomnia is Apache-2.0,
      and its terms of service (insomnia.rest/terms) say nothing about benchmarks or comparisons.

**Done when:** `bench/` reproduces every metric on Linux, and the README's comparison table is generated from a committed results file.

---

## Milestone 9 — Rebrand and README rewrite

Goal: a generically named app that nobody can mistake for Insomnia, with a README a stranger can follow. This comes last before the
release on purpose.

- [x] Pick a name that is free on crates.io, GitHub and as a trademark; rename the crate, binary, window title, menus, About dialog
      and README. — rustomnia (Ben's choice, 2026-12-25): no crate or GitHub repository by that name. A trademark search was not
      done. The GitHub repository keeps its name until Ben decides.
- [x] Rename the data directory with a one-time migration of `data.json` and `plugins/`, the `INSOMNIA_*` environment variables,
      the `.insomnia.json` git-sync suffix (still reading the old one), the gRPC temp-dir prefix and the `User-Agent`. — the
      `insomnia-rs` folder moves to `rustomnia` on first start, secrets stored under the old name are still read, and a repository
      that already has `<name>.insomnia.json` keeps using it.
- [x] An original logo, app icon and dashboard artwork; a default palette that is not Insomnia's purple; keep only bundled themes that
      are generic or clearly licensed. — the logo is a white cog around an eye on a purple rounded square (Ben's choice,
      2026-12-26). The master is `assets/icon/rustomnia.svg`; the PNG, `.icns` and `.ico` icons beside it are rendered from it, and
      the title bar, empty response pane and About dialog show it. The default accent comes from the logo (`#8a56fb` dark,
      `#521acb` light, set in `assets/themes.json`). Insomnia's own themes (Designer Dark and Light, Hyper, Legacy, Purple) were
      dropped; a saved choice of one opens the default of the same brightness. The Dock and taskbar icon appears once the app is
      packaged (Milestone 10).
- [x] Audit every file ported from Insomnia (`src/ui` tokens, view layout, icons): rewrite it, or keep it with the Apache-2.0 notice.
      Add a `NOTICE` file and update the licence copyright holder. — the size tokens and the theme file are kept and listed in
      `NOTICE`; the views and widgets are this project's own Rust code; the icons are Font Awesome Free (OFL). The copyright
      holder is "rustomnia contributors".
- [x] Remove "ported from Insomnia" wording, Kong-specific UI ("Local Project", inert cloud, team and sign-in affordances) and
      Insomnia-specific copy in dialogs. Describe compatibility factually. — the dashboard has no Projects list, the script hints
      show `api.*`, and the only Insomnia names left in the interface describe file formats (Import, About).
- [x] Keep the compatibility layer (Insomnia v4, Postman, HAR, OpenAPI and cURL formats, the `insomnia.*` and `pm.*` script objects,
      the plugin shape), and add a neutral `api.*` alias. — scripts get the same object as `insomnia`, `pm` and `api`.
- [x] Rewrite the README: badges and a screenshot, the motive, the AI-built disclosure near the top, Done, Partial and Not planned
      features, requirements (including disk space), run, build and test instructions, layout, compatibility, security, contributing
      and acknowledgements. A `readme-commands` CI job runs the fenced commands marked `<!-- ci -->`. — done, with a screenshot in
      `docs/images/screenshot.png`; `scripts/readme-commands.sh` runs the marked block (release build, fmt, clippy).
- [ ] AI resource disclosure in `docs/ai-usage.md`: sessions, model IDs and dates, token totals, estimated cost, wall-clock and human
      hours, and a script or checklist to refresh the numbers each release. Mirror a summary in the About dialog, the release notes
      template and `CONTRIBUTING.md`. — `docs/ai-usage.md` and `scripts/ai-usage.sh` fill in commit counts and dates; the About
      dialog and `CONTRIBUTING.md` carry the summary. Token totals, cost and hours stay TBD until Ben collects them from the usage
      dashboard, and the release notes template comes with Milestone 10.
- [x] User docs as an mdBook: quick start, environments and templating, the scripting API, the plugin spec, import and export
      formats, keyboard shortcuts. — `docs/book/` (`mdbook build docs/book`); it replaces `docs/user-guide.md` and
      `docs/plugins.md`. CI does not build it yet.

**Done when:** `grep -ri "insomnia\|kong"` over `src/ assets/ README.md Cargo.toml .github/` only finds the compatibility code, and a
stranger can clone, run and build the app from the README on a clean Mac.

---

## Milestone 10 — Packaging, first release and distribution

Goal: a releases page on GitHub with a download for every system; package managers come after those downloads are tested.

The order is fixed: each stage starts when the one before it is done.

### Stage 1 — A releases page on GitHub

- [ ] Downloads for every system, x86-64 and ARM64, built by `.github/workflows/release.yml`: a universal macOS `.dmg`; one Windows
      installer for both processors and a portable `.zip` for each; Linux `.deb`, `.rpm` and AppImage. Each is installed and
      started on its own system before it reaches the release, with `SHA256SUMS` and a build provenance attestation.
- [ ] Versioning: work happens on `dev`, releases are tagged from `main`, the first is `v0.1.0` (a pre-release). Fixes raise the
      last number, new features the middle one.
- [ ] The app checks GitHub for a newer release and says so.
- [ ] Publish `v0.1.0`.

### Stage 2 — Testing

- [ ] Install and use each download on real machines.
- [ ] Code signing: a Developer ID and notarization for macOS, a code-signing certificate for Windows, with secrets in GitHub
      Environments. Until then the downloads show a warning on first start.
- [ ] An SBOM (`cargo cyclonedx`) with each release.

### Stage 3 — Package managers

- [ ] Homebrew cask in a tap (macOS and Linux), then `homebrew-cask` once it has users.
- [ ] Windows: manifests for `winget`, Scoop and Chocolatey.
- [ ] Linux: signed `apt` and `rpm` repositories, Flatpak (Flathub), Snap, AUR packages and a Nix flake.
- [ ] `cargo install` from crates.io (`cargo publish --dry-run` in CI) and a checksum-verified `install.sh`.
- [ ] Updates installed by the app itself (Sparkle on macOS), where no package manager does it.
- [ ] Registry credentials live in GitHub Environments scoped to the release job, and no publish step runs for a tag with a failed
      job.

**Done when:** the releases page serves a tested download for every system, and `brew`, `winget`, `scoop`, `choco`, `apt`,
`flatpak`, `snap` and `cargo install` each install it.

---

## Out of scope

- Cloud sync, teams, organizations and sign-in (they need a proprietary backend); Git sync is the replacement.
- A Docker image: this is a GUI app.
