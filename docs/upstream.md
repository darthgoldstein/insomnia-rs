# Keeping up with upstream Insomnia (automation — planned, not built yet)

This app only mirrors Insomnia as of the version it was last synced against. The goal is to make "what changed upstream?" a
machine-answered question, and to automate everything that can be automated. **Not everything can:** Insomnia is a TypeScript/React app and this
is Rust, so new _features_ cannot be ported by a script. What can be automated is detection, regeneration of derived assets, compatibility
checks and the release plumbing. Anything beyond that arrives as a PR or issue for a human (or an AI agent plus human review) to act on.

## 1. Track the upstream version

- `upstream.lock` (committed) records the Insomnia release and commit this app is aligned with:

      repo = "Kong/insomnia"
      tag  = "core@<version>"
      sha  = "<commit>"
      synced = "<date>"

- A scheduled GitHub Action (`.github/workflows/upstream-sync.yml`, weekly + manual `workflow_dispatch`) asks the GitHub API for the latest
  upstream release. If it is newer than `upstream.lock`, it checks that release out into a temp directory and runs `scripts/sync-upstream`.

## 2. What `scripts/sync-upstream` regenerates or checks

| Area                                         | Automated action                                                                                                                                                              |
| -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Themes                                       | Re-run the theme extraction (the script that produced `assets/themes.json`) against the new tag; commit the regenerated file.                                                 |
| Design tokens (colours, spacing, font sizes) | Re-extract the CSS variables and diff against `src/ui/`; fail with a readable diff if values drifted.                                                                         |
| Export/import format                         | Diff upstream's model definitions (`__export_format`, `_type` values, request/auth/body fields) against `src/io/`; add golden-file import tests from upstream's own fixtures. |
| Scripting API                                | Diff the exported `insomnia.*` surface against `src/script.rs`; list added/removed members.                                                                                   |
| Auth, body and request settings              | List new fields or enum values so they show up as a checklist instead of being missed.                                                                                        |
| Release notes                                | Pull the upstream changelog between the old and new tag into the PR description.                                                                                              |

## 3. Open a pull request, never push to `main`

The workflow opens (or updates) one PR named `chore(upstream): sync to <tag>` containing the regenerated assets, the drift report and an
auto-generated checklist of upstream features with no counterpart here. CI (fmt, clippy, tests, coverage) runs on it like any other change; the
sync cannot merge if the importer round-trip tests fail.

For the checklist items that need real code, the workflow can optionally label the issues `upstream` and hand them to an AI coding agent
(for example Claude Code's GitHub Action) to attempt a first implementation. Those PRs are reviewed and tested like any other; they are never merged
automatically.

## 4. Version this app automatically

- Commits follow [Conventional Commits](https://www.conventionalcommits.org/); `release-please` (or `cargo-release`) turns them into a
  release PR that bumps `Cargo.toml`, updates `CHANGELOG.md` and, when merged, tags `vX.Y.Z`.
- The tag triggers the release workflow (build, sign, notarize, `.dmg`, GitHub Release).
- The "synced with Insomnia <tag>" line shown in the About dialog is read from `upstream.lock` at build time, so users can see exactly which upstream
  behaviour the build matches.

## 5. Limits (please read)

- Detection and asset regeneration are automatic; feature parity is not.
- Upstream changes that need a backend (cloud sync, teams, accounts) are intentionally ignored.
- If upstream changes licence terms, a sync PR must be blocked until a human has re-checked what may be reused (see `NOTICE`).
