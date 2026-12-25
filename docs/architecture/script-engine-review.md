# Script engine review

A review of how pre-request scripts, after-response scripts and plugins run, written for milestone 6 of `PLAN.md`.
It covers `boa_engine` 0.22 as configured in `src/script.rs`, `src/plugins/` and `src/sandbox.rs`. It is a review by
the project, not an outside audit; see the outside review item in `PLAN.md`.

## How a script runs

1. The app starts its own executable as a worker (`--script-worker`), writes one job (the script and a JSON snapshot
   of the request and environment) to the worker's input, and reads the result from its output.
2. The worker builds a fresh `boa_engine::Context`, evaluates a prelude that defines the `insomnia` object, then the
   script, and writes back the changed request, environment, logs and test results as JSON.
3. The app waits at most 10 s for scripts and 10 s for plugin hooks or a template tag. When the time is up it kills the
   worker. This is what stops a script that never ends (tested in `tests/worker.rs`).
4. Where no worker can be started, the job runs on a thread of the app with a 256 MiB stack, as before. A script that
   never ends then keeps that thread busy, so this path is a fallback, not the design.

Each job gets a new context: nothing a script defines survives into the next run, and two scripts never share globals.

## Engine configuration

| Setting              | Value                  | Why                                                                                                                                                            |
| -------------------- | ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Loop iteration limit | 2,000,000 per frame    | Ends a tight loop quickly with an error. It counts per function call, so it does not bound a loop that calls a looping function; the worker's time limit does. |
| Recursion limit      | 256                    | Lower than boa's default of 512, so runaway recursion errors out well before the 256 MiB stack is used.                                                        |
| Stack size limit     | boa's default (10,240) | Bounds the engine's value stack.                                                                                                                               |
| Host hooks           | boa's defaults         | `eval` and `Function` are allowed: the prelude needs `Function`, and both only reach what the script could reach directly.                                     |
| Job queue            | run once for plugins   | Plugin promises (async hooks, `store`) settle before the result is read. Script promises are not awaited.                                                      |

## What a script can reach

Tested in `src/script/sandbox_tests.rs` (`the_reachable_globals_match_the_review`):

- **Available:** the ECMAScript built-ins boa provides (including `eval`, `Function`, `Date`, `Math.random`,
  `SharedArrayBuffer` and `Atomics`), the `insomnia` object (`pm` and `api` are the same object), `console` and `expect`.
- **Not available:** `require`, `fetch`, `XMLHttpRequest`, `setTimeout`, `process`, `Intl` and `WebAssembly`. There
  is no file, network or process access, and no way to call into the app beyond the values handed back.
- **Plugins** additionally get the `require` shim described in `docs/book/src/plugins.md`: `path`, `crypto`, a `Buffer`, and a
  read-only `fs` whose native half resolves every path (following symlinks) and refuses anything outside the plugins
  folder.

## Findings

1. **Runaway scripts.** Before this review, a script that called a looping function in a loop ran until the loop limit
   of every frame was spent, which is effectively forever, on a thread the app could not stop. Fixed: scripts and
   plugins run in a worker process that is killed at the time limit.
2. **Crashes and memory.** A bug in the engine, or a script that allocates without end, used to take the whole app
   with it. In the worker it ends the worker only; the request is reported with "script engine crashed". boa has no
   heap limit, so the thread fallback still has this risk.
3. **`eval` and `Function`.** Allowed on purpose (see above). They give no capability beyond the sandbox.
4. **Timing and randomness.** `Date.now()` and `Math.random()` are available. They are not a cryptographic source;
   plugins that need random bytes should use the shim's `crypto.randomBytes`, which uses the operating system's
   generator.
5. **Input size.** The request and environment are passed as JSON text. Very large bodies make the prelude slower but
   do not escape the sandbox.

## Open

- An outside review of the engine choice and this configuration, as part of the review before the first release.
- A heap limit for the thread fallback, if boa gains one.
