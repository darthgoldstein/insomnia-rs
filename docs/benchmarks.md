# Performance and benchmarks

What was measured, on what, the numbers, how insomnia-rs compares with Insomnia, and what changed after profiling.
[`bench/README.md`](../bench/README.md) says how to rerun every number. The tables between the `bench:` markers
are generated from [`bench/results/latest.json`](../bench/results/latest.json) by `bench/summary.py`; every earlier
run is kept beside it in `bench/results/`.

## The machine

<!-- bench:machine:start -->

Measured 2026-12-25 at commit `6bc8003` on Intel(R) Xeon(R) Processor @ 2.10GHz (4 cores, 15.7 GB), Ubuntu 24.04.5 LTS, Linux 6.18.44-fc-v5705, rustc 1.102.0-nightly (2c3183f9c 2026-12-15). Each number is the median of 10 runs after a warm-up.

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

## The same jobs in both windows

Measured 2026-12-25 on the same machine with [`bench/compare.py`](../bench/compare.py), which drives each app only
through its window: key presses and clicks go in through the X server, and a job's time ends when the X server
reports that the app has stopped drawing. Each number is the median of 5 runs, except the 10,000-request import and
the 500-send session, which ran once per app. The collection is an Insomnia v4 export of 10,000 requests in 100
folders plus two requests to a local server, the same file for both apps. "Before the fixes" is commit `38946b6`;
"What changed after profiling" below says what changed. The raw results are in
[`bench/results/compare-2026-12-25-linux-x86_64.json`](../bench/results/compare-2026-12-25-linux-x86_64.json) and the
table is printed by `bench/compare_summary.py`.

<!-- bench:jobs:start -->

| Job                                                        | insomnia-rs before the fixes | insomnia-rs | Insomnia 13.5.0 |
| ---------------------------------------------------------- | ---------------------------: | ----------: | --------------: |
| Import 1,000 requests                                      |                       217 ms |      513 ms |          2.50 s |
| Import 10,000 requests (one run)                           |                       4.33 s |      324 ms |        21.7 min |
| Memory just after importing 10,000                         |                    1,127 MiB |     226 MiB |       3,187 MiB |
| Start with 10,000 requests, launch to requests shown       |                       2.11 s |      584 ms |          19.1 s |
| Memory with the 10,000 requests shown                      |                      725 MiB |     200 MiB |       3,115 MiB |
| Search the 10,000 by name, last key to first screen update |                 not measured |     24.1 ms |         40.3 ms |
| Search, last key to screen still                           |                       8.55 s |      413 ms |          638 ms |
| Receive a 50 MB JSON response, Ctrl+Enter to screen still  |                       9.50 s |      2.97 s |          609 ms |
| Memory after that response                                 |                      905 MiB |     378 MiB |       2,974 MiB |
| Typing in the URL bar, key to screen (median)              |                       782 ms |     17.2 ms |          570 ms |
| Typing in the URL bar, slowest key                         |                       2.99 s |     22.5 ms |          1.58 s |
| Send a small request, key to response shown                |                      27.0 ms |     26.9 ms |          349 ms |
| Memory before 500 sends                                    |                      179 MiB |     173 MiB |         779 MiB |
| Memory after 500 sends                                     |                      182 MiB |     177 MiB |       1,400 MiB |

<!-- bench:jobs:end -->

What each row means, and where the two apps differ in what they do:

- **Import:** insomnia-rs takes the export pasted into its import dialog; Insomnia takes it from a local URL in its
  "Import URL" form. For insomnia-rs the time covers both the paste and the import. In the build before the fixes it
  covers only the Import button: pasting 2.7 MB into the dialog first took another 4 s. Insomnia adds requests one at
  a time and the time is read from its database file, which it writes about every 2.5 s, so its 1,000-request time
  is only good to about 2.5 s (the five runs gave 2.5 to 5 s). Its 10,000-request import slowed down as it went: about 13 requests a second over the first 5 minutes, about 4 over the last 8.
- **Start:** Insomnia reopens the last collection by itself. insomnia-rs opens on its collection list, so its time
  includes one click to open the collection (66 ms of the 584 ms).
- **Search:** Quick Open (Ctrl+P), "Request 9999" typed, and the time after the last key. insomnia-rs draws the
  matches in the same frame as the letter, so the first update is the result; in three of its five runs a second
  update came about 0.4 s later, which the harness could not tell apart from the text cursor starting to blink again.
  Insomnia's screen kept changing until about 0.64 s after the key in every run. In the build before the fixes each
  frame took about 0.7 s, so the blinking cursor kept the screen busy and the "screen still" times (0.7 to 9.4 s)
  are not reliable.
- **Big response:** a 50 MB JSON array. insomnia-rs receives it in about 40 ms and spends the rest formatting and
  showing the whole body. Insomnia hides any body over 5 MB "for performance reasons" and shows a notice with a
  "Show Anyway" button, so its 0.6 s is the time to that notice. After "Show Anyway", its body took 5 s and 13 s to
  appear in two tries, and its memory reached about 4.9 GiB. Insomnia's memory moves by hundreds of megabytes at a time as
  its JavaScript engine frees memory, so the memory a response adds is not given for it.
- **Typing:** 20 letters and 20 backspaces at the end of a request's URL. In two of Insomnia's five runs, all but one
  key drew nothing within 3 s; the medians of its other three runs were 497 to 570 ms.
- **Long session:** one small request sent 500 times with Ctrl+Enter. insomnia-rs stayed within 4 MiB; Insomnia grew by 120 to 200 MiB per 100 sends for the first 400, then held at about 1.4 GiB.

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

The window runs above found more, all with 10,000 requests open. These numbers are the medians from "The same jobs
in both windows".

| Area                                 | Before                                                   | After               | Change                                                                                                                                                                                                                              |
| ------------------------------------ | -------------------------------------------------------- | ------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Each typed key                       | 782 ms                                                   | 17 ms               | Every key saved the whole data file (a 3 MB rewrite with 10,000 requests) on the UI thread. Typing is now saved once it pauses for 0.4 s, and when the app quits or the window closes.                                              |
| Opening the collection               | 1.6 s                                                    | 66 ms               | The sidebar built every row of the tree on every frame. It now builds only the rows in view.                                                                                                                                        |
| Memory with the collection open      | 725 MiB                                                  | 200 MiB             | Same change.                                                                                                                                                                                                                        |
| Every frame                          | The collection copied, the tree walked in quadratic time | Neither             | The whole collection was copied on every frame so that three views could read it, and the tree was walked in a way that grew with the square of its size. The views now borrow it, and the walk looks up each item's children once. |
| Pasting a large export               | 4 s, 850 MiB                                             | 0.3 s, 226 MiB      | The import dialog laid out and highlighted the pasted text. Text over 512 KiB is now imported as soon as it is pasted, and the dialog's editor is emptied after an import instead of keeping the document.                          |
| Shortcuts after opening a collection | Did nothing until something was clicked                  | Work at once        | Keys reach the app's actions only while something has focus; the window now takes focus whenever nothing has it.                                                                                                                    |
| Quick Open                           | The search box did not have the cursor                   | Typing goes into it | Opening Quick Open now puts the cursor in its box.                                                                                                                                                                                  |

The milestone also asked to remove the last `unwrap()` on a poisoned mutex: there were none left. Every lock either
recovers the data (`PoisonError::into_inner`) or reports an error, and clippy's `unwrap_used` and `expect_used`
lints, which CI runs with warnings as errors, keep it that way outside tests.

### Profiled and left as they are

- **Start:** about half a second from launch to window on this machine with a software renderer. The window opens
  on the collection list, so a 10,000-request collection does not make it slower; opening that collection takes
  66 ms more.
- **Showing a 50 MB response:** about 3 s, nearly all of it formatting and laying out the whole body. Insomnia
  avoids this by hiding large bodies; insomnia-rs shows them, and the time is left as it is for now.
- **Memory with a large collection:** a 10,000-request collection adds about 37 MiB to the idle window (see "Window
  runs in detail"), which is the requests as the app keeps them in memory, with every field.
- **Large responses:** a body above the in-memory limit is written to a temporary file as it arrives, so receiving
  1 GB keeps the process under 20 MiB and runs at over 2 GB/s locally.
- **Scripts:** each pre-request script runs in a fresh worker process (milestone 6), which costs about 7 ms per script.
  That is the price of being able to stop a runaway script, and is small next to a network round trip.

## Not measured

- **Insomnia's other engine numbers:** throughput, code generation, WebSocket, gRPC and scripts. "The same jobs in
  both windows" times imports, sends and a large response through each app's window; the rest would time the clicks
  and the drawing as much as the work. Insomnia's command-line runner (`inso`) is a different program from the
  desktop app, so its numbers would not describe the app either.
- **Keypress-to-paint on a real screen.** The typing times end when the X server has the new frame, not when a
  monitor shows it, and both apps draw with a software renderer here. A desktop with a GPU will give lower numbers
  for both, and adds the monitor's own delay.
- **Typing in a request body or a script.** Only the URL bar was timed.
- **macOS and Windows.** The harness drives apps on Linux. CI runs the tests on macOS and Windows but not these
  benchmarks.
- **A cold disk cache.** The container could not drop the system's file cache, so each window run follows a warm-up
  run and starts with the app's files already cached, for both apps alike.
