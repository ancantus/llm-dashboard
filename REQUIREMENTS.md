# Local LLM dashboard requirements

## Goal

Build a cross platform HTTP dashboard for managing local `llama-server` configurations and measuring inference performance. Windows is the first development target.

## Users and access

Anyone on the user's Tailscale tailnet can control the dashboard. The recommended deployment binds the app to localhost and uses Tailscale Serve for HTTPS. Tailnet access controls determine who can reach it. The app does not need to configure Tailscale.

## Runtime and presets

- Manage models through the llama.cpp service: on start the dashboard (re)starts the single `llama service` router with the host-level host/port, attaches the preset model with `llama serve`, and reports the run started only once the llama `/health` endpoint responds. Stop tears the service down (`llama service stop`). If the serve process exits unexpectedly it is restarted up to three times before the run is marked failed.
- Allow multiple named presets. A preset is only a name (passed to llama.cpp as `--alias`, so API clients select the preset by name), a model spec (e.g. `-hf repo:quant`; llama.cpp downloads it into the cache if missing), optional additional CLI parameters, and optional environment variables. Nothing is pre-filled with llama.cpp defaults: parameters that are not listed are not passed, so llama.cpp's own defaults apply. Host/port/cache settings are dashboard host configuration, not per-preset settings: dashboard bind (`--interface`/`LLM_DASHBOARD_INTERFACE`, default `127.0.0.1`), dashboard port (`--port`/`LLM_DASHBOARD_PORT`), llama bind/port (`--llama-host`, `--llama-port`), and model cache directory (`--llama-cache`/`LLM_DASHBOARD_LLAMA_CACHE`); CLI values override env values. Parameter and environment names are validated on save against the llama.cpp catalog (enumerable in the UI autocomplete), with value types checked (e.g. `--ctx-size` must be an integer), so mistakes surface in the UI instead of at launch. The `llama` executable is expected to be on `PATH`; it is not part of a preset.
- Only one preset runs at a time. Starting another preset stops the current process before launching the selected preset.
- Report launch errors, process exit, and stop status in the UI and API.
- Provide a stop operation that shuts down the active configuration.
- Let users create and edit presets through the UI.

## Monitoring and performance history

- Show CPU, memory, GPU, VRAM, and disk activity when the operating system or supported tools expose them.
- Prioritize Windows support and NVIDIA GPU and VRAM telemetry.
- Enable and scrape `llama-server`'s Prometheus `/metrics` endpoint at a configurable interval (default five seconds). Store a selected set of metrics that helps compare inference configurations:
  - Prompt work: `prompt_tokens_total`, `prompt_tokens_cached_total`, and `prompt_seconds_total`.
  - Generation work: `tokens_predicted_total` and `tokens_predicted_seconds_total`.
  - Load and throughput: `prompt_tokens_seconds`, `predicted_tokens_seconds`, `requests_processing`, and `requests_deferred`.
  - Context and scheduling pressure: `n_tokens_max`, `n_decode_total`, `n_busy_slots_per_decode`, `kv_preemptions_total`, and `kv_preempted_tokens_total`.
  - Speculative decoding counters when speculative decoding is enabled.
  - Disk prompt cache activity and size when disk prompt caching is configured.
- Store counter samples and derive interval token rates, prompt and generation time per token, cached prompt share, queue pressure, and KV preemption rates. Store gauges as sampled values.
- Do not discover and store arbitrary metrics at runtime. If a selected metric is absent in a build, mark that measurement unavailable. `/metrics` does not provide request latency histograms, so do not present a latency measure as if this endpoint supplies one.
- Associate each sample and inference measurement with the active preset and run. Save an exact preset snapshot at run start so later preset edits do not change historical comparisons.
- Append samples to a daily binary log file beside the executable. Each day file carries a checkpoint index so reads can seek by time instead of scanning the whole day, stores values as deltas against the previous sample of the same run, and records the run and preset name once per run. Delete day files older than seven days. Append model stdout and stderr to a daily text log in the same directory.
- Mark metrics as unavailable when the host or runtime does not expose them. Missing telemetry must not appear as zero usage.
- Show a live operational dashboard with separate prompt and generation throughput, request load, CPU and memory pressure, host and model disk activity, disk latency, and stability events. Show only the latest run in the charts.
- Report OS-level disk I/O as workload activity. Do not present it as SSD wear or remaining life.

## HTTP API and UI

- The UI leads development.
- Provide a small API for preset, process, and monitoring controls, with the same control scope available in the UI.
- Provide current status and historical metrics through the API.
- Do not proxy inference requests through the dashboard in v1.

## Platform scope

- Keep the core server and preset format cross platform.
- Develop and validate Windows process management and telemetry first.
- Add platform-specific telemetry behind a common interface so missing platform support does not block runtime control.

## Language choice

Rust is the preferred implementation language for v1.

- The `nvml-wrapper` crate can load NVIDIA's Windows `nvml.dll` at runtime. Rust can call NVML directly without NVIDIA headers or a link step. The NVIDIA driver still supplies the DLL, and the app must search the documented standard and DCH driver locations because Windows does not add the DLL to `PATH`.
- Rust can build a Windows `.exe` with the MSVC target. A GitHub Actions Windows runner can compile it without an NVIDIA GPU. A normal MSVC release may depend on the Visual C++ runtime, so release packaging must either include that runtime requirement or use and verify static CRT linking.
- `std::process::Command` covers launching and tracking `llama-server`. Axum can provide the HTTP API. The SQLite crate must be chosen with its Windows native build and runtime dependencies in mind.
- Rust's compiler, `cargo fmt`, and Clippy provide repeatable checks for formatting, types, and common mistakes. This gives AI assisted changes fast, machine checked feedback and fits the project's agent assisted development workflow.

### Alternatives considered

**Go was rejected for v1.** Go is simpler to package as a single Windows executable, and its standard HTTP and process packages fit the service. NVIDIA's published Go NVML bindings target Linux's `libnvidia-ml.so`. On Windows, Go would need to call `nvidia-smi.exe` and parse its output, or the project would need to add and maintain a Windows NVML adapter. Rust already has an NVML wrapper for dynamic Windows DLL loading, which makes direct telemetry a better fit for this project.

**OCaml was rejected for v1.** OCaml and opam now support native Windows development, but the setup involves more toolchain pieces and the selected dependency tree needs Windows validation. I found no comparable established OCaml NVML wrapper, so the project would need to own a C binding or DLL loading layer as well as validate packaging.

The language choice favors direct NVIDIA telemetry and predictable code checks over Go's simpler standalone packaging. GPU readings still depend on the installed NVIDIA driver and the specific GPU. Unsupported measurements must appear as unavailable.

## Deployment assumption

Use Tailscale Serve in front of a localhost listener and rely on tailnet access controls. Add app-level authentication only if deployment needs extend beyond tailnet access.
