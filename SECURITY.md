# Security policy

Please report vulnerabilities privately through GitHub's private vulnerability reporting on this repository
(Security tab, "Report a vulnerability"), not in a public issue.

This project has not had a security audit. Do not store production secrets in it yet.

## Threat model

What the app does with data, and what it trusts. Items marked **open** are known gaps, tracked in `PLAN.md` Phase 5.2.

### Assets

- **Credentials in requests and collections:** basic, bearer, digest and API-key values, OAuth client secrets and
  passwords, proxy addresses that carry a password, client-certificate passphrases and private environments. They are
  kept in the operating system's secret store (macOS Keychain, Windows Credential Manager, the Secret Service on
  Linux) under the service name `insomnia-rs`, not in `data.json`. Files from older builds are moved on their first
  save, and the rotated backups are scrubbed. Where no secret store is available they stay in `data.json`, and when
  the store cannot be read at start-up the app says so and leaves the store untouched. Client-certificate and CA
  _paths_ stay in `data.json`. Collections you export, and Git Sync, include request credentials but not private
  environments or certificate passphrases.
- **Git logins** for Git Sync go to git's own credential helper (the system keychain when the repository names none);
  the app does not keep the token. Git runs with terminal prompts turned off, and exported collections leave out
  client-certificate passphrases.
- **Cookies** from responses, stored in `data.json`.
- **Response bodies** kept in memory while a tab is open. No response history is written to disk.

### Untrusted inputs

- **Imported files** (Insomnia, Postman, HAR, OpenAPI, cURL, gRPC proto definitions). Treated as data: parsers return errors
  on malformed input and do not execute anything. A non-Postman JSON document is rejected rather than imported as an empty
  workspace.
- **Responses from remote servers** (HTTP, WebSocket, gRPC). Displayed as text; not executed.
- **Plugin and pre/post-request scripts** that users install or write. See below.

### Plugin and script sandbox

Scripts and plugins run in `boa_engine`, a JavaScript interpreter, inside a worker process: the app starts its own
executable with `--script-worker` for each job. `docs/architecture/script-engine-review.md` is the written review of
this setup.

- No `fetch` and no process access. Pre- and post-request scripts have no `require`. Plugins get a `require` shim
  with `path`, `crypto` (hashes, HMAC, random bytes) and a read-only `fs` that only reads inside the plugins
  folder: paths are resolved and symlinks followed before the check, and every write throws. Any other module is
  refused.
- Scripts see a snapshot of the request and the environment; changes come back only through the returned values.
- Limits: a loop-iteration limit and a recursion limit (both tested), and a 10 s wall-clock limit after which the
  worker is killed, so a script that never ends stops at once (tested in `tests/worker.rs`). An engine crash or a
  runaway allocation ends the worker, not the app. Where no worker can be started the job runs on a thread of the
  app instead, and only the loop limit stops it.

### TLS

- Certificate and hostname verification is **on by default** (`Settings.validate_ssl`, tested).
- Turning it off is a global setting, not per request. **Open:** per-request disabling with a visible warning.

### Local services

- The mock server binds to `127.0.0.1` only (tested). It is not reachable from the network.
- The mock server is the only listening socket the app opens.

### Out of scope

- Cloud sync, accounts and teams (not implemented).
- Protection against a compromised machine or a user with access to the config directory.

### Supply chain

- `cargo deny` checks licences, advisories and sources (crates.io only). `cargo audit` runs in CI; known
  "unmaintained" notices are accepted by ID in `.github/workflows/ci.yml` until upstream replaces the crates.
- Release binaries are not yet signed or notarised.
