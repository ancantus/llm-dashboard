# Architecture draft

## Purpose

The dashboard manages one local `llama-server` process, records its selected Prometheus metrics, and shows current and historical host data. The server listens on localhost. Tailscale Serve provides remote HTTPS access for the tailnet.

## Proposed structure

```text
src/
  main.rs                 Startup and configurable HTTP listener
  api/                    HTTP routes and request types
  presets/                Preset validation and persistence
  runtime/                Child process lifecycle and run snapshots
  metrics/                llama-server scrape and derived values
  telemetry/              Host and GPU telemetry adapters
  storage/                SQLite schema and queries
  config.rs                Listener and runtime configuration
migrations/                Versioned SQLite migrations
web/                      Leptos dashboard source
```

The application has an HTTP listener, a Leptos dashboard, health and process status routes, runtime management, metric and telemetry types, and SQLite startup with embedded migrations. The metric collector appends samples to daily binary logs, and the dashboard charts recent operational metrics.

## Runtime flow

1. The user creates or edits a named preset in the dashboard.
2. The API validates and saves its executable path, model path, arguments, environment variables, and API defaults.
3. On start, the runtime stops the active child process, creates a run record with an exact preset snapshot, and launches `llama-server`.
4. A background task scrapes the selected `/metrics` values at the configured interval (default five seconds) while a run is starting or running, and appends each sample to the daily binary log. A run start record in the log ties samples to the run and preset name.
5. Telemetry adapters collect supported host and GPU readings every five seconds. Each measurement includes an availability state so missing data is distinct from zero.
6. The dashboard reads process status, telemetry, and metric history through the API. The dashboard does not proxy inference requests.

## Main components

### HTTP API

Axum exposes preset management, process controls, current status, and history. The UI and API use the same control operations. Routes should return explicit process states and errors for launch failure, process exit, and stop completion.

### Presets and runs

A preset is editable configuration. A run is one launch of a preset and contains an immutable configuration snapshot. Samples and derived inference measurements point to the run, so later preset edits do not rewrite history.

### Runtime manager

The runtime manager owns the active child process. It permits one active run, stops that run before starting another, keeps the most recent 1000 stdout and stderr lines in a memory buffer for the live output panel in the UI, appends them to the daily model log, and records exit status. On Windows, it tries a graceful shutdown first, then force stops the process if needed.

### Metrics collector

The collector scrapes only the metric names listed in `REQUIREMENTS.md` at the configured interval (default five seconds). In router mode it scrapes the model instance port learned from the serve log line `listening on http://localhost:<port>`, because the service port proxies inference requests without serving model metrics. Process measurements include the tracked `llama serve` process tree and the service-managed worker whose command line carries the active preset alias. The worker can run as `llama-server` or as the unified `llama.exe serve` command. This captures model work when the service starts the server outside the tracked launcher tree. The collector falls back to the service port while running with no known instance port and waits quietly while starting with none known. It appends raw counter samples and sampled gauge values to a framed binary log, one file per UTC day, with values stored as XOR deltas against the previous sample of the same run. A checkpoint index file beside each day log lets readers seek to a time range and decode from there. Absent metrics are recorded as unavailable through a validity bitmap. The dashboard derives host and model disk throughput from the per-sample byte counts. The API must not report request latency because the described endpoint does not expose latency histograms.

### Host telemetry

A common telemetry interface returns supported readings and availability every five seconds. The first implementation targets Windows CPU, memory, and disk data, and NVIDIA GPU and VRAM data through NVML loaded at runtime (first NVIDIA device only; unsupported readings stay unavailable). Other platforms can add adapters without changing process control.

### Storage

SQLx manages SQLite through async queries and versioned migrations. The database file lives next to the executable by default. Startup applies the migrations embedded in the executable. Metric samples are not stored in SQLite. They live in append only daily binary log files in a `logs` directory beside the executable, and day files dating seven days or more are deleted. Model stdout and stderr go to a daily text log in the same directory. The initial schema stores presets and runtime state. The runs, metric sample, derived measurement, and telemetry tables from the first migration remain unused placeholders.

### Dashboard

The UI is the primary workflow. It uses Leptos and the Rust executable serves the built dashboard assets. It edits presets, starts and stops runs, reports process state, displays recent process output, and shows supported live and historical measurements as simple time series charts for one run at a time.

## Initial API shape

These route names are a starting point for discussion:

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/health` | Confirm that the dashboard is responding |
| `GET`, `POST` | `/api/presets` | List or create presets |
| `GET`, `PUT`, `DELETE` | `/api/presets/{id}` | Read, update, or remove a preset |
| `GET` | `/api/status` | Read active process and current telemetry status |
| `POST` | `/api/runs` | Start a preset |
| `POST` | `/api/runs/stop` | Stop the active run |
| `GET` | `/api/runs` | List recent runs |
| `GET` | `/api/runs/{id}/metrics` | Read samples and derived values for a run |

The route design is provisional. The API binds to `127.0.0.1:3000` by default, and the port is configurable. Anyone who can reach the HTTP server can control runs and edit presets. The recommended deployment uses Tailscale Serve, with tailnet access controls determining who can reach it.

## Decisions so far

- Use Rust with Axum for the HTTP server and Leptos for the dashboard. Serve the built dashboard from the Rust executable.
- Bind to localhost on port 3000 by default. Make the port configurable.
- Allow anyone who can reach the HTTP server to control runs and edit presets. The recommended remote access path is Tailscale Serve.
- Manage one `llama-server` child process at a time. Starting another run stops the active process first.
- On Windows, try graceful shutdown before force stopping the process.
- Keep an exact preset snapshot for each run. Edit presets in the UI. Do not add preset import or export in v1.
- Scrape selected `llama-server` metrics and sample host telemetry at a configurable interval (default five seconds).
- Retain daily metric logs for seven days, then delete the day files. Store the SQLite database next to the executable by default.
- Use SQLx async queries with compile-time checked query macros. Commit the generated `.sqlx` metadata so normal builds and CI do not need a development database. Refresh and check the metadata when queries or migrations change.
- Search the documented standard and DCH driver locations for `nvml.dll`. If NVML cannot load, show GPU readings as unavailable. Do not use `nvidia-smi` as a fallback.
- Do not add app-level authentication in v1. Network access controls determine who can reach the server, and anyone who can reach it can control runs and edit presets.
- Show one run at a time in simple time series charts. Let users choose metrics and inspect values on hover. Do not add zoom or pan in v1.
- Show the most recent 1000 buffered lines of `llama-server` stdout and stderr in the UI, polled by sequence number every second.
- Prefer a single Windows executable with dashboard assets embedded. A ZIP package is an acceptable fallback if embedding is impractical.
- Statically link the Visual C++ runtime for the Windows executable. Check the built executable to confirm the CRT is linked as intended.
- Report unavailable measurements as unavailable. Never treat missing telemetry as zero or report request latency without a latency source.
- Do not proxy inference requests through the dashboard.

## First implementation slices

1. Add preset API types and CRUD backed by SQLite. Presets are edited in the UI; v1 has no import or export.
2. Connect the Leptos dashboard to preset, process, and metrics APIs and serve its assets from the Rust executable.
3. Add run control, child process start and stop, and status reporting.
4. Add the fixed metric catalog, scrape loop, and sample storage.
5. Add host telemetry adapters with explicit availability.
6. Validate Windows builds and package the first release.
