# Contributing

Thanks for looking at this. Before you start:

- The toolchain is pinned in `rust-toolchain.toml` (a dated nightly, because gpui needs it). `rustup` installs it automatically.
- Run `just ci` (or the steps in `justfile`) before you open a pull request. CI runs the same checks on Linux, macOS and Windows.
- Keep lint exceptions local and explain them with a `reason = "..."` on the `allow` attribute.
- Before pushing, run `just lint-all` (or `scripts/lint-all.sh`). It runs rustfmt, clippy, prettier (JSON, YAML, Markdown), taplo (TOML), shfmt and shellcheck, actionlint, typos, markdownlint, `just --fmt` and a check for trailing whitespace and final newlines in every tracked file. CI runs the same script.
- Node tools are pinned in `package.json`; install them with `npm ci`.

## AI-assisted contributions

This project was built with an AI coding agent under human direction. AI-assisted pull requests are welcome, but:

- Say so in the pull request (the template has a checkbox).
- A human must review and test the change. The agent does not merge its own work.
- Run the same checks as everyone else. A change that only passes because a test was disabled will be rejected.

See `PLAN.md` for the roadmap and what is intentionally out of scope.

## Versions and releases

Work happens on `dev`. Releases are tagged from `main`.

- Versions are `vMAJOR.MINOR.PATCH`, starting at `v0.1.0`. Fixes raise the last number and new features the middle one.
  Every release before `1.0` is marked as a pre-release.
- To raise the version, run `scripts/bump-version.sh patch` or `minor` on `dev`; it updates `Cargo.toml`, `Cargo.lock`
  and `CHANGELOG.md`. The status bar shows the version, so update the reference pictures in `tests/snapshots` if the
  snapshot job reports them.
- To release, bring `main` up to `dev`, then tag that commit (`git tag v0.2.0 && git push origin v0.2.0`). The release
  workflow builds, installs and starts every download and puts them on a draft pre-release. Read it through and press
  **Publish**. A published release is never changed; a mistake gets a new version.
- The app asks GitHub at startup whether a newer version has been published, so publishing is what tells users about it.
