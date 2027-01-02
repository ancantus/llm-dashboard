# Local LLM dashboard

The project is an Axum server scaffold for managing local `llama-server` runs. It binds to `127.0.0.1:3000` by default.

## Run

```sh
cargo run
```

Run `llm-dashboard --help` for all options. Host-level settings can be passed as CLI flags (which take precedence) or environment variables:

- `--interface` / `LLM_DASHBOARD_INTERFACE` — dashboard bind address (default `127.0.0.1`).
- `--port` / `LLM_DASHBOARD_PORT` — dashboard listen port (default `3000`).
- `--llama-host` / `LLM_DASHBOARD_LLAMA_HOST` — host `llama serve` binds on (default `0.0.0.0`).
- `--llama-port` / `LLM_DASHBOARD_LLAMA_PORT` — port `llama serve` listens on (default `11434`).
- `--llama-cache` / `LLM_DASHBOARD_LLAMA_CACHE` — model cache directory passed to `llama serve` as `LLAMA_CACHE` (default: inherit the dashboard environment).
- `--metrics-interval` / `LLM_DASHBOARD_METRICS_INTERVAL` — seconds between scrapes of the llama.cpp `/metrics` endpoint while a preset runs (default `5`).
- `--verbose` / `-v` / `LLM_DASHBOARD_VERBOSE` — also echo model stdout and stderr to the dashboard terminal. Without it, model output goes only to the daily model log and the dashboard output panel (default false).

The app serves a starter Leptos dashboard at `/`. Its controls are placeholders. The current API routes are:

- `GET /` renders the dashboard shell.
- `GET /api/health` reports that the server is responding.
- `GET /api/status` reports the initial stopped process state.
- `GET /api/metrics?limit=100&run_id=<id>` returns the most recent samples from the daily metrics logs, oldest first. `limit` defaults to 100 and is capped at 1000. The dashboard shows live charts for generation and prompt speed, request load, CPU and memory pressure, disk activity and latency, and stability events. It polls for new samples every five seconds.
- `GET /api/metrics/export?from=<time>&to=<time>&format=csv|json&run_id=<id>` downloads every retained sample inside the inclusive UTC range. Bounds accept unix milliseconds, a date, or a date time such as `2026-12-30T10:44` or `2026-12-30T10:44:16Z`. A date only `to` bound covers that whole UTC day, and omitted bounds are open. The dashboard metrics panel has range pickers and a download button for this endpoint.
- `GET /api/logs?after=<seq>` returns buffered model stdout and stderr lines with sequence numbers above `after`, oldest first. The dashboard polls it every second for the live output panel. The buffer keeps the most recent 1000 lines in memory and does not survive a dashboard restart.

The database is created beside the executable as `llm-dashboard.sqlite3`. SQL migrations are embedded in the executable and applied at startup.

While a preset runs, the dashboard passes `--metrics` to `llama serve` if the preset does not already set it, scrapes `/metrics` at the configured interval, and appends samples to a daily binary log in the `logs` directory beside the executable. Samples include host CPU, memory, swap, disk capacity/activity/latency, network traffic/errors, pressure and thermal readings where supported. On NVIDIA hosts they also include first-device GPU telemetry through NVML loaded at runtime: GPU and memory utilization, VRAM used/total/free, model-process VRAM, temperature, power, SM and memory clocks, fan speed, throttle reasons, and compute-process count. Unsupported readings are recorded as unavailable, never zero. Model process metrics include the `llama serve` launcher tree and the service-managed server matching the active preset alias. The service worker may run as `llama-server` or as the unified `llama.exe serve` command. Metrics cover CPU, resident and peak resident memory, virtual memory, I/O, uptime, threads, open files, page faults, restarts, and scrape health. Linux `/proc` and cgroup metrics are unavailable on other operating systems and are recorded as empty fields. In router mode the model instance server binds a dynamic localhost port, so the collector learns that port from the serve log line `listening on http://localhost:<port>` and scrapes it. The service port only proxies inference requests and does not serve model metrics. While a run is starting and no instance port is known yet, the collector waits quietly instead of logging failed scrapes. Each day has a `metrics-<date>.mlog` data file, a `metrics-<date>.idx` checkpoint index used to seek by time instead of scanning the whole file, and a `metrics-<date>.runs` run dictionary. Values are stored as deltas against the previous sample of the same run. Day files older than seven days are deleted. Model stdout and stderr lines are appended to `model-<date>.log` in the same directory, tagged `[stdout]` or `[stderr]`. They are echoed to the dashboard terminal only with `--verbose`. Timestamps in the logs are UTC.

## Continuous integration

GitHub Actions runs formatting, tests, Clippy, and release builds on Linux and Windows for pull requests targeting `main` and pushes to `main`. Each executable is uploaded as a workflow artifact with one day of retention.

## Project layout

- `src/api` contains the Leptos page and HTTP routes.
- `src/config.rs` reads server configuration.
- `src/runtime` defines process status types.
- `src/metrics` contains the llama.cpp and host metric catalogs, the scrape loop, the daily binary log writer and reader, and the seven day retention.
- `src/telemetry` defines host measurement types with explicit availability.
- `src/storage` opens SQLite and applies migrations.
- `migrations` contains versioned SQLite migrations.

Host metrics are collected alongside llama.cpp metrics. The dashboard charts recent inference throughput, request load, host and process resources, disk activity, disk latency, and runtime stability.
