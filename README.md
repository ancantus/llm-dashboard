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

The app serves a starter Leptos dashboard at `/`. Its controls are placeholders. The current API routes are:

- `GET /` renders the dashboard shell.
- `GET /api/health` reports that the server is responding.
- `GET /api/status` reports the initial stopped process state.

The database is created beside the executable as `llm-dashboard.sqlite3`. SQL migrations are embedded in the executable and applied at startup.

## Continuous integration

GitHub Actions runs formatting, tests, Clippy, and release builds on Linux and Windows for pull requests targeting `main` and pushes to `main`. Each executable is uploaded as a workflow artifact with one day of retention.

## Project layout

- `src/api` contains the Leptos page and HTTP routes.
- `src/config.rs` reads server configuration.
- `src/runtime` defines process status types.
- `src/metrics` contains the fixed metric catalog and retention settings.
- `src/telemetry` defines host measurement types with explicit availability.
- `src/storage` opens SQLite and applies migrations.
- `migrations` contains versioned SQLite migrations.

The process manager, metrics scraper, telemetry providers, preset routes, and dashboard controls are not implemented yet.
