# Benchmarks

How to reproduce every number in [`docs/benchmarks.md`](../docs/benchmarks.md). The results of each run are kept as
JSON in [`results/`](results/); the tables in `docs/benchmarks.md`, `README.md` and `results/SUMMARY.md` are
generated from `results/latest.json` by `summary.py` and are not edited by hand.

## What runs

| Script       | What it measures                                                                                      |
| ------------ | ----------------------------------------------------------------------------------------------------- |
| `engine.rs`  | The work behind the window, through the library's public API, against servers it starts on 127.0.0.1. |
| `gui.py`     | Each app as a user starts it: launch on a virtual display, window shown, idle memory and CPU.         |
| `run.py`     | Builds, runs both, writes `results/<date>-<os>-<arch>.json`, and with `--save` the tables.            |
| `summary.py` | Regenerates the tables from a results file.                                                           |
| `check.py`   | Compares two results files and fails on a regression of more than 10%.                                |

Every measurement runs once as a warm-up and then 10 times. The results record the median, the 95th percentile, the
smallest and largest value and the spread (largest minus smallest, as a share of the median).

### Engine cases (`cargo bench --bench engine -- <case>`)

Each case runs in a fresh process, so it starts cold and its peak memory is its own.

| Case                                                | What it does                                                                                    |
| --------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `send_1`, `send_100`, `send_1000`                   | Sends that many GET requests one after another to a local HTTP/1.1 server and times them.       |
| `throughput`                                        | 1,000 requests from 8 threads at once; requests per second.                                     |
| `response_10mb`, `response_100mb`, `response_1gb`   | Receives a body of that size; time, rate and the process's peak memory (`VmHWM`).               |
| `collection_1k`, `collection_10k`, `collection_50k` | Imports an Insomnia v4 export with that many requests, exports it, saves and loads `data.json`. |
| `codegen`                                           | Generates every client-code language for one request, 200 times; time per snippet.              |
| `script`                                            | Runs a typical pre-request script 20 times, each in its own worker process as the app does.     |
| `websocket`                                         | Sends 4,000 text messages to a local echo server and waits for the last echo.                   |
| `grpc`                                              | 200 unary calls to a local tonic echo server, each opening its own connection as the app does.  |

`cargo bench --bench engine -- make-data 10000 /path/data.json` writes a `data.json` with one collection of 10,000
requests, which `run.py` uses to start the window with a large collection.

### Window runs (`gui.py`)

Both apps are started the same way, only from outside: on an `Xvfb` display at 1920×1080, with an empty home folder
and no proxy, so the apps' own network calls (Insomnia's update check and telemetry) fail alike. The time is from
starting the process until `xdotool search --sync --onlyvisible` sees its window. Idle memory is the proportional set
size (PSS) of the whole process tree 10 s later, so shared libraries are counted once; idle CPU is the CPU time the
tree uses over the next 10 s. Size on disk is the binary for insomnia-rs and the unpacked folder for Insomnia.

## Running it

On Linux (x86_64 or ARM) with the system libraries from `.github/workflows/ci.yml`, plus `xvfb`, `xdotool` and
`mesa-vulkan-drivers` (both apps draw with a software renderer on a virtual display):

```sh
sudo apt-get install -y xvfb xdotool mesa-vulkan-drivers
bench/run.py --save                       # insomnia-rs only
```

To compare with Insomnia, download the same release used for the published numbers and pass its executable:

```sh
curl -fLO https://github.com/Kong/insomnia/releases/download/core%4013.5.0/Insomnia.Core-13.5.0.tar.gz
sha256sum Insomnia.Core-13.5.0.tar.gz     # c6817a17873673dc089d4489b61dde302c5ce660b9c8685826aa213545ca6395
mkdir insomnia && tar -xzf Insomnia.Core-13.5.0.tar.gz -C insomnia
bench/run.py --save --insomnia insomnia/Insomnia.Core-13.5.0/insomnia \
  --insomnia-sha256 c6817a17873673dc089d4489b61dde302c5ce660b9c8685826aa213545ca6395
```

A full run takes about 20 minutes. `--quick` runs the nightly subset (three engine cases and the insomnia-rs window)
and `--runs N` changes the number of measured runs.

To compare two runs: `bench/check.py results/<old>.json results/<new>.json`.

## Nightly

`.github/workflows/bench.yml` runs `run.py --quick` on `ubuntu-24.04` every night and compares it with the last
night's result kept in the Actions cache. It fails when insomnia-rs's start time, idle memory or per-request send time
is more than 10% worse. Shared runners are noisy, so a single failure is a prompt to rerun, and two in a row are a
regression. Numbers from different machines are never compared with each other.
