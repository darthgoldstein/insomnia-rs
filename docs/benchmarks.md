# Performance and benchmarks

What was measured, on what, the numbers, how insomnia-rs compares with Insomnia, and what changed after profiling.
[`bench/README.md`](../bench/README.md) says how to rerun every number. The tables between the `bench:` markers
are generated from [`bench/results/latest.json`](../bench/results/latest.json) by `bench/summary.py`; every earlier
run is kept beside it in `bench/results/`.

## The machine

<!-- bench:machine:start -->

Measured 2026-12-25 at commit `3950fb6` on Intel(R) Xeon(R) Processor @ 2.10GHz (4 cores, 15.7 GB), Ubuntu 24.04.5 LTS, Linux 6.18.44-fc-v5705, rustc 1.102.0-nightly (2c3183f9c 2026-12-15). Each number is the median of 10 runs after a warm-up.

<!-- bench:machine:end -->

Both apps ran on a virtual X display (`Xvfb`) and drew with a software renderer, because the machine has no GPU:
insomnia-rs through Mesa's lavapipe, Insomnia through Chromium's SwiftShader, which it ships. Start times and idle
CPU on a desktop with a GPU will be lower for both.

## insomnia-rs and Insomnia

The same measurement, made the same way from outside each app (see bench/README.md): an empty profile, launch to
window shown, then memory and CPU while idle.

<!-- bench:comparison:start -->

|                                  | insomnia-rs 0.1.0 | Insomnia 13.5.0 |
| -------------------------------- | ----------------: | --------------: |
| Start, launch to window shown    |            567 ms |        1,524 ms |
| Idle memory (PSS, all processes) |           161 MiB |         773 MiB |
| Idle CPU (share of one core)     |            0.50 % |          66.6 % |
| Processes                        |                 1 |               7 |
| Size on disk                     |          62.9 MiB |       1,652 MiB |

<!-- bench:comparison:end -->

Insomnia is version 13.5.0 for Linux, the release this project tracks in `upstream.lock`, downloaded from its GitHub
release (`Insomnia.Core-13.5.0.tar.gz`, SHA-256 `c6817a17…ca6395`). Its update check and telemetry could not reach the
network during the runs, as with insomnia-rs. Insomnia's idle CPU may include retries of those calls and redraws in
SwiftShader; the benchmark does not tell the two apart.

## Window runs in detail

<!-- bench:window:start -->

| Run                          | Metric                           |   Median |      p95 | Spread |
| ---------------------------- | -------------------------------- | -------: | -------: | -----: |
| insomnia-rs, empty           | Start, launch to window shown    |   567 ms |   568 ms |     9% |
| insomnia-rs, empty           | Idle memory (PSS, all processes) |  161 MiB |  162 MiB |     0% |
| insomnia-rs, empty           | Idle CPU (share of one core)     |   0.50 % |   0.70 % |    40% |
| insomnia-rs, empty           | Processes                        |        1 |        1 |     0% |
| insomnia-rs, 10,000 requests | Start, launch to window shown    |   518 ms |   568 ms |    10% |
| insomnia-rs, 10,000 requests | Idle memory (PSS, all processes) |  198 MiB |  199 MiB |     1% |
| insomnia-rs, 10,000 requests | Idle CPU (share of one core)     |   0.60 % |   0.70 % |    50% |
| insomnia-rs, 10,000 requests | Processes                        |        1 |        1 |     0% |
| Insomnia, empty              | Start, launch to window shown    | 1,524 ms | 1,526 ms |     0% |
| Insomnia, empty              | Idle memory (PSS, all processes) |  773 MiB |  778 MiB |     1% |
| Insomnia, empty              | Idle CPU (share of one core)     |   66.6 % |    102 % |    67% |
| Insomnia, empty              | Processes                        |        7 |        7 |     0% |

<!-- bench:window:end -->

## Engine

The work behind the window, measured in insomnia-rs only (see "Not measured" for why Insomnia is not in this table).
All servers run on the same machine, so network time is close to zero and the numbers show the app's own cost.

<!-- bench:engine:start -->

| Measurement                                 |           Median |              p95 | Spread |
| ------------------------------------------- | ---------------: | ---------------: | -----: |
| Send 1 request (new process)                |          2.06 ms |          2.81 ms |    53% |
| Send 100 requests in a row, per request     |          0.67 ms |          0.75 ms |    21% |
| Send 1,000 requests in a row, per request   |          0.69 ms |          0.75 ms |    14% |
| Throughput, 8 requests at a time            | 4,057 requests/s | 4,316 requests/s |    20% |
| Receive a 10 MB response                    |          12.1 ms |          13.0 ms |    23% |
| Receive a 100 MB response                   |          54.3 ms |          60.1 ms |    22% |
| Peak memory while receiving 100 MB          |         18.7 MiB |         18.9 MiB |     4% |
| Receive a 1 GB response                     |           434 ms |           472 ms |    18% |
| Peak memory while receiving 1 GB            |         18.6 MiB |         19.0 MiB |     3% |
| Import 1,000 requests (Insomnia export)     |          7.05 ms |          12.6 ms |    99% |
| Import 10,000 requests                      |           168 ms |           184 ms |    31% |
| Import 50,000 requests                      |           860 ms |           949 ms |    32% |
| Export 10,000 requests                      |           205 ms |           254 ms |    43% |
| Load a data file with 10,000 requests       |          49.4 ms |          68.4 ms |    46% |
| Load a data file with 50,000 requests       |           246 ms |           326 ms |    38% |
| Peak memory, 50,000 requests                |          639 MiB |          639 MiB |     0% |
| Generate one code snippet                   |          2.39 µs |          2.80 µs |    45% |
| Run one pre-request script (worker process) |          7.75 ms |          8.04 ms |    14% |
| WebSocket echo round trips                  |     22,256 per s |     22,673 per s |     9% |
| gRPC unary calls, one connection each       |      1,553 per s |      1,728 per s |    22% |

<!-- bench:engine:end -->

## What changed after profiling

Each "before" and "after" is a single run of the same engine case on the machine above, just before and just after
the change. The tables above are the full 10-run measurements of the code after the changes.

| Area                            | Before                                   | After                                              | Change                                                                                                                                                                                                                                                            |
| ------------------------------- | ---------------------------------------- | -------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Import 50,000 requests          | 1,626 ms                                 | 625 ms                                             | The importer looked up each item's parent by scanning the whole export, which grows with the square of its size. It now builds an id lookup once.                                                                                                                 |
| Import 10,000 / 1,000 requests  | 247 ms / 14 ms                           | 122 ms / 5.3 ms                                    | Also, the text was parsed three times (format detection, the Postman check, the importer); it is now parsed once.                                                                                                                                                 |
| Load a 50,000-request data file | 813 ms                                   | 259 ms                                             | `data.json` was parsed into a JSON tree and then converted. A file in the current format is now read straight into the app's types; older formats still take the migration path.                                                                                  |
| Load a 10,000-request data file | 142 ms                                   | 53 ms                                              | Same change.                                                                                                                                                                                                                                                      |
| Peak memory, 50,000 requests    | 700 MiB                                  | 639 MiB                                            | Same two changes; the rest is the collection itself and its export held at once by the benchmark.                                                                                                                                                                 |
| WebSocket and gRPC message log  | Every line kept and drawn on every frame | The last 10,000 lines; only the visible ones drawn | A long-running connection's log grew without limit and each frame built one element per line. The log now drops its oldest tenth past 10,000 lines (with a note at the top), and the pane is a virtualized list that follows new lines while scrolled to the end. |
| gRPC calls in the benchmark     | 39 calls/s                               | 1,455 calls/s                                      | Not an app change: the benchmark's own echo server left Nagle's algorithm on, so each reply waited for a delayed ACK. The server now sets `TCP_NODELAY`, as real gRPC servers do.                                                                                 |

The milestone also asked to remove the last `unwrap()` on a poisoned mutex: there were none left. Every lock either
recovers the data (`PoisonError::into_inner`) or reports an error, and clippy's `unwrap_used` and `expect_used`
lints, which CI runs with warnings as errors, keep it that way outside tests.

### Profiled and left as they are

- **Start:** about half a second from launch to window on this machine with a software renderer. The window opens
  before the collection is drawn, so a 10,000-request collection does not make it slower.
- **Memory with a large collection:** a 10,000-request collection adds about 37 MiB to the idle window (see "Window
  runs in detail"), which is the requests as the app keeps them in memory, with every field.
- **Large responses:** a body above the in-memory limit is written to a temporary file as it arrives, so receiving
  1 GB keeps the process under 20 MiB and runs at over 2 GB/s locally.
- **Scripts:** each pre-request script runs in a fresh worker process (milestone 6), which costs about 7 ms per script.
  That is the price of being able to stop a runaway script, and is small next to a network round trip.

## Not measured

- **Insomnia's engine numbers** (sends, large responses, imports, code generation, WebSocket, gRPC and scripts).
  Insomnia does these only through its window, and driving its UI with `xdotool` would time the clicks and the drawing
  as much as the work. Its command-line runner (`inso`) is a different program from the desktop app, so its numbers
  would not describe the app either.
- **Keypress-to-paint latency.** Measuring it needs the time a frame reaches the screen, which a virtual display with
  software rendering does not give in a way that reflects a real screen. It needs a desktop with a GPU and a capture
  of the display.
- **macOS and Windows.** The harness drives apps on Linux. CI runs the tests on macOS and Windows but not these
  benchmarks.
- **A cold disk cache.** The container could not drop the system's file cache, so each window run follows a warm-up
  run and starts with the app's files already cached, for both apps alike.
