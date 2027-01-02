use std::path::PathBuf;

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{Html, Response},
    routing::{get, post, put},
};
use leptos::{prelude::*, tachys::view::RenderHtml};
use uuid::Uuid;

use crate::{
    config::AppConfig,
    logging::OutputLine,
    metrics::MetricsResponse,
    runtime::{RuntimeManager, RuntimeStatus},
    storage::SqlitePool,
    storage::presets::{self, Preset, PresetInput},
};

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
    runtime_manager: RuntimeManager,
    llama_host: String,
    llama_port: u16,
    llama_cache_dir: String,
    log_dir: PathBuf,
}

impl AppState {
    fn new(
        pool: SqlitePool,
        runtime_manager: RuntimeManager,
        config: &AppConfig,
        log_dir: PathBuf,
    ) -> Self {
        Self {
            pool,
            runtime_manager,
            llama_host: config.llama_host().to_string(),
            llama_port: config.llama_port(),
            llama_cache_dir: config.llama_cache_dir().to_string(),
            log_dir,
        }
    }
}

pub fn router(
    pool: SqlitePool,
    runtime_manager: RuntimeManager,
    config: &AppConfig,
    log_dir: PathBuf,
) -> Router {
    let state = AppState::new(pool, runtime_manager, config, log_dir);
    Router::new()
        .route("/api/health", get(health))
        .route("/", get(index))
        .route("/api/presets", get(list_presets).post(create_preset))
        .route(
            "/api/presets/{id}",
            put(update_preset).delete(delete_preset),
        )
        .route("/api/presets/{id}/start", post(start_preset))
        .route("/api/presets/stop", post(stop_preset))
        .route("/api/presets/{id}/status", get(preset_status))
        .route("/api/status", get(status))
        .route("/api/metrics", get(metrics))
        .route("/api/metrics/export", get(export_metrics))
        .route("/api/logs", get(logs))
        .route("/api/logs/download", get(download_run_logs))
        .with_state(state)
}

async fn index(State(state): State<AppState>) -> Result<Html<String>, StatusCode> {
    let presets = presets::list(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let page = view! { <Dashboard presets=presets llama_host=state.llama_host.clone() llama_port=state.llama_port llama_cache_dir=state.llama_cache_dir.clone()/> };
    Ok(Html(page.to_html()))
}

async fn list_presets(State(state): State<AppState>) -> Result<Json<Vec<Preset>>, StatusCode> {
    presets::list(&state.pool)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn normalize_preset_input(input: &mut PresetInput) {
    input.name = input.name.trim().to_string();
    input.model = input.model.trim().to_string();
    for param in &mut input.cli_params {
        param.flag = param.flag.trim().to_string();
        if let Some(value) = &mut param.value {
            *value = value.trim().to_string();
        }
    }
    for var in &mut input.environment_variables {
        var.name = var.name.trim().to_string();
    }
}

async fn create_preset(
    State(state): State<AppState>,
    Json(mut input): Json<PresetInput>,
) -> Result<(StatusCode, Json<Preset>), (StatusCode, String)> {
    normalize_preset_input(&mut input);
    crate::catalog::validate_preset_input(&input).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    presets::create(&state.pool, input)
        .await
        .map(|preset| (StatusCode::CREATED, Json(preset)))
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
}

async fn update_preset(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut input): Json<PresetInput>,
) -> Result<Json<Preset>, (StatusCode, String)> {
    normalize_preset_input(&mut input);
    crate::catalog::validate_preset_input(&input).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    match presets::update(&state.pool, &id, input).await {
        Ok(Some(preset)) => Ok(Json(preset)),
        Ok(None) => Err((StatusCode::NOT_FOUND, "Preset not found".to_string())),
        Err(e) => Err((StatusCode::BAD_REQUEST, e.to_string())),
    }
}

async fn delete_preset(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    presets::delete(&state.pool, &id)
        .await
        .map(|deleted| {
            if deleted {
                StatusCode::NO_CONTENT
            } else {
                StatusCode::NOT_FOUND
            }
        })
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn status(State(state): State<AppState>) -> Json<RuntimeStatus> {
    Json(state.runtime_manager.get_status().await)
}

#[derive(serde::Deserialize)]
struct MetricsQuery {
    limit: Option<usize>,
    run_id: Option<String>,
}

/// Returns the most recent metric samples from the daily binary logs,
/// oldest first. `limit` defaults to 100 and is capped at 1000.
/// An empty `run_id` is ignored.
async fn metrics(
    State(state): State<AppState>,
    Query(query): Query<MetricsQuery>,
) -> Json<MetricsResponse> {
    let limit = query.limit.unwrap_or(100).clamp(1, 1000);
    let run_id = query.run_id.as_deref().filter(|id| !id.is_empty());
    Json(crate::metrics::read_recent_samples(
        &state.log_dir,
        limit,
        run_id,
    ))
}

#[derive(serde::Deserialize)]
struct LogsQuery {
    after: Option<u64>,
}

/// Returns model stdout and stderr lines newer than the `after`
/// sequence number, oldest first. Sequence numbers start at one and
/// increase per line. The retained buffer holds the most recent 1000
/// lines, so a client that falls behind receives every retained line
/// rather than an error.
async fn logs(
    State(state): State<AppState>,
    Query(query): Query<LogsQuery>,
) -> Json<Vec<OutputLine>> {
    Json(
        state
            .runtime_manager
            .output_after(query.after.unwrap_or(0))
            .await,
    )
}

#[derive(serde::Deserialize)]
struct LogDownloadQuery {
    run_id: Option<String>,
}

async fn download_run_logs(
    State(state): State<AppState>,
    Query(query): Query<LogDownloadQuery>,
) -> Result<Response<Body>, (StatusCode, String)> {
    let requested_run_id = query
        .run_id
        .as_deref()
        .map(|raw| {
            Uuid::parse_str(raw)
                .map(|id| id.to_string())
                .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid run_id".to_string()))
        })
        .transpose()?;
    let mut entries = tokio::fs::read_dir(&state.log_dir).await.map_err(|error| {
        let status = if error.kind() == std::io::ErrorKind::NotFound {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        (status, error.to_string())
    })?;
    let mut run_files = Vec::new();
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    {
        let filename = entry.file_name().to_string_lossy().into_owned();
        let Some((date, raw_run_id)) = filename
            .strip_prefix("model-")
            .and_then(|name| name.strip_suffix(".log"))
            .and_then(|name| name.split_once("-run-"))
        else {
            continue;
        };
        let Ok(run_id) = Uuid::parse_str(raw_run_id) else {
            continue;
        };
        if date.len() != 10
            || requested_run_id
                .as_deref()
                .is_some_and(|requested| requested != run_id.to_string())
        {
            continue;
        }
        let modified = entry
            .metadata()
            .await
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
            .modified()
            .unwrap_or(std::time::UNIX_EPOCH);
        run_files.push((filename, entry.path(), run_id.to_string(), modified));
    }

    let run_id = if let Some(run_id) = requested_run_id {
        run_id
    } else {
        run_files
            .iter()
            .max_by_key(|(_, _, _, modified)| *modified)
            .map(|(_, _, run_id, _)| run_id.clone())
            .ok_or_else(|| {
                (
                    StatusCode::NOT_FOUND,
                    "No run logs are available".to_string(),
                )
            })?
    };
    run_files.retain(|(_, _, file_run_id, _)| *file_run_id == run_id);
    if run_files.is_empty() {
        return Err((
            StatusCode::NOT_FOUND,
            "Run logs are not available".to_string(),
        ));
    }
    run_files.sort_by(|left, right| left.0.cmp(&right.0));

    let mut content = String::new();
    for (_, path, _, _) in run_files {
        content.push_str(
            &tokio::fs::read_to_string(path)
                .await
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?,
        );
    }
    let mut response = Response::new(Body::from(content));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    let disposition =
        HeaderValue::from_str(&format!("attachment; filename=\"llama-run-{run_id}.log\""))
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    response
        .headers_mut()
        .insert(header::CONTENT_DISPOSITION, disposition);
    Ok(response)
}

#[derive(serde::Deserialize)]
struct ExportQuery {
    from: Option<String>,
    to: Option<String>,
    format: Option<String>,
    run_id: Option<String>,
}

fn parse_export_bound(
    raw: Option<&str>,
    end_of_day_if_date_only: bool,
    label: &str,
) -> Result<Option<i64>, (StatusCode, String)> {
    let Some(raw) = raw.filter(|value| !value.trim().is_empty()) else {
        return Ok(None);
    };
    let Some(bound_ms) = crate::metrics::parse_timestamp_param(raw) else {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("invalid {label} timestamp: {raw:?}"),
        ));
    };
    let adjustment = if end_of_day_if_date_only && crate::metrics::is_date_only_param(raw) {
        86_399_999
    } else {
        0
    };
    Ok(Some(bound_ms + adjustment))
}

/// Downloads every retained sample in an inclusive UTC time range as
/// CSV or JSON. Bounds accept unix milliseconds, a date, or a date
/// time such as `2026-12-30T10:44` or `2026-12-30T10:44:16Z`. A date
/// only `to` bound covers that whole UTC day. Omitted bounds are open.
async fn export_metrics(
    State(state): State<AppState>,
    Query(query): Query<ExportQuery>,
) -> Result<Response<Body>, (StatusCode, String)> {
    let format = query
        .format
        .as_deref()
        .unwrap_or("csv")
        .trim()
        .to_ascii_lowercase();
    if format != "csv" && format != "json" {
        return Err((
            StatusCode::BAD_REQUEST,
            "format must be csv or json".to_string(),
        ));
    }
    let from_ms = parse_export_bound(query.from.as_deref(), false, "from")?;
    let to_ms = parse_export_bound(query.to.as_deref(), true, "to")?;
    if let (Some(from), Some(to)) = (from_ms, to_ms)
        && to < from
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "to must not be before from".to_string(),
        ));
    }
    let run_id = query.run_id.as_deref().filter(|id| !id.is_empty());
    let samples = crate::metrics::read_range_samples(&state.log_dir, from_ms, to_ms, run_id);

    let (content, extension) = if format == "json" {
        let response = MetricsResponse {
            metrics: crate::metrics::SELECTED_METRICS.to_vec(),
            samples,
        };
        let content = serde_json::to_string(&response)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        (content, "json")
    } else {
        (crate::metrics::export_samples_csv(&samples), "csv")
    };
    let from_label = from_ms.map_or_else(|| "all".to_string(), crate::metrics::date_string_ms);
    let to_label = to_ms.map_or_else(|| "all".to_string(), crate::metrics::date_string_ms);
    let filename = format!("llama-metrics-{from_label}-{to_label}.{extension}");
    let mut response = Response::new(Body::from(content));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(if extension == "json" {
            "application/json"
        } else {
            "text/csv; charset=utf-8"
        }),
    );
    if let Ok(value) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn start_preset(
    State(state): State<AppState>,
    Path(preset_id): Path<String>,
) -> Result<Json<RuntimeStatus>, (StatusCode, String)> {
    let preset = presets::get(&state.pool, &preset_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Preset not found".to_string()))?;

    let run_id = Uuid::new_v4().to_string();

    // Convert preset to PresetConfig for the command, filling in the
    // host-level settings from dashboard configuration.
    use crate::runtime::PresetConfig;
    let mut config: PresetConfig = (&preset).into();
    config.host = state.llama_host.clone();
    config.port = state.llama_port;
    config.cache_dir = state.llama_cache_dir.clone();

    state
        .runtime_manager
        .send_start(preset_id.clone(), run_id.clone(), config)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    // Return current status (will be updated by background worker)
    let status = state.runtime_manager.get_status().await;
    Ok(Json(status))
}

async fn stop_preset(
    State(state): State<AppState>,
) -> Result<Json<RuntimeStatus>, (StatusCode, String)> {
    state
        .runtime_manager
        .send_stop()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    // Return current status (will be updated by background worker)
    let status = state.runtime_manager.get_status().await;
    Ok(Json(status))
}

async fn preset_status(
    State(state): State<AppState>,
    Path(preset_id): Path<String>,
) -> Result<Json<RuntimeStatus>, (StatusCode, String)> {
    // Check if this preset is currently running
    let runtime_status = state.runtime_manager.get_status().await;

    if runtime_status.active_preset_id == Some(preset_id.clone()) {
        // Preset is running - return detailed status
        Ok(Json(runtime_status))
    } else {
        // Preset is not running - return stopped status
        Ok(Json(RuntimeStatus::stopped()))
    }
}

#[derive(serde::Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[component]
fn Dashboard(
    presets: Vec<Preset>,
    llama_host: String,
    llama_port: u16,
    llama_cache_dir: String,
) -> impl IntoView {
    let host_line = if llama_cache_dir.is_empty() {
        format!(
            "llama serve on {}:{} (dashboard host configuration)",
            llama_host, llama_port
        )
    } else {
        format!(
            "llama serve on {}:{} · cache {} (dashboard host configuration)",
            llama_host, llama_port, llama_cache_dir
        )
    };
    let param_options = crate::catalog::CLI_PARAMS
        .iter()
        .map(|spec| view! { <option value=spec.flag></option> })
        .collect_view();
    let env_options = crate::catalog::ENV_VARS
        .iter()
        .map(|spec| view! { <option value=spec.name></option> })
        .collect_view();
    let param_descriptions: std::collections::BTreeMap<&str, String> = crate::catalog::CLI_PARAMS
        .iter()
        .map(|spec| {
            let expects = match spec.kind {
                crate::catalog::ParamKind::NoValue => "no value".to_string(),
                crate::catalog::ParamKind::Integer => "an integer".to_string(),
                crate::catalog::ParamKind::Float => "a number".to_string(),
                crate::catalog::ParamKind::Text => "a value".to_string(),
                crate::catalog::ParamKind::Choice(choices) => {
                    format!("one of: {}", choices.join(", "))
                }
            };
            (
                spec.flag,
                format!("{} (expects {})", spec.description, expects),
            )
        })
        .collect();
    let env_descriptions: std::collections::BTreeMap<&str, &str> = crate::catalog::ENV_VARS
        .iter()
        .map(|spec| (spec.name, spec.description))
        .collect();
    let param_kinds: std::collections::BTreeMap<&str, &str> = crate::catalog::CLI_PARAMS
        .iter()
        .map(|spec| {
            let kind = match spec.kind {
                crate::catalog::ParamKind::NoValue => "none",
                crate::catalog::ParamKind::Integer => "integer",
                crate::catalog::ParamKind::Float => "float",
                crate::catalog::ParamKind::Text => "text",
                crate::catalog::ParamKind::Choice(_) => "choice",
            };
            (spec.flag, kind)
        })
        .collect();
    let param_choices: std::collections::BTreeMap<&str, &[&str]> = crate::catalog::CLI_PARAMS
        .iter()
        .filter_map(|spec| match spec.kind {
            crate::catalog::ParamKind::Choice(choices) => Some((spec.flag, choices)),
            _ => None,
        })
        .collect();
    let catalogs_js = format!(
        "const PARAM_DESCRIPTIONS = {}; const PARAM_KINDS = {}; const PARAM_CHOICES = {}; const ENV_DESCRIPTIONS = {};",
        serde_json::to_string(&param_descriptions).unwrap_or_else(|_| "{}".to_string()),
        serde_json::to_string(&param_kinds).unwrap_or_else(|_| "{}".to_string()),
        serde_json::to_string(&param_choices).unwrap_or_else(|_| "{}".to_string()),
        serde_json::to_string(&env_descriptions).unwrap_or_else(|_| "{}".to_string()),
    );
    let preset_rows = presets.iter().map(|preset| {
        let environment = &preset.environment_variables;
        let env_text = if environment.is_empty() {
            "none".to_string()
        } else {
            environment.iter().map(|entry| format!("{}={}", entry.name, entry.value)).collect::<Vec<_>>().join("\n")
        };
        let params_text = if preset.cli_params.is_empty() {
            "none (llama.cpp defaults)".to_string()
        } else {
            preset.cli_params.iter().map(|param| {
                match &param.value {
                    Some(value) if !value.is_empty() => format!("{} {}", param.flag, value),
                    _ => param.flag.clone(),
                }
            }).collect::<Vec<_>>().join(" · ")
        };
        let id = preset.id.clone();
        let preset_json = serde_json::json!({
            "id": preset.id,
            "name": preset.name,
            "model": preset.model,
            "cli_params": preset.cli_params,
            "environment_variables": environment,
        }).to_string();
        view! {
        <article class="preset-card">
            <div><h3>{preset.name.clone()}</h3><p class="muted">{preset.model.clone()}</p>
                <p class="detail">Parameters: {params_text}</p>
                <p class="detail">Environment: {env_text}</p>
            </div>
            <div class="preset-actions">
                <button class="primary" type="button" onclick="startPreset(this)" data-id=id.clone() data-name={preset.name.clone()}>Start</button>
                <button class="secondary" type="button" onclick="editPreset(this)" data-preset=preset_json>Edit</button>
                <button class="danger" type="button" onclick="deletePreset(this)" data-id=id>Delete</button>
            </div>
        </article>
    }}).collect_view();
    view! {
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>Local LLM Dashboard</title>
                <style>{STYLES}</style>
            </head>
            <body>
                <main class="page">
                    <header class="topbar">
                        <div>
                            <p class="eyebrow">LOCAL INFERENCE</p>
                            <h1>LLM Dashboard</h1>
                        </div>
                        <span id="overall-status" class="status"><span class="status-dot"></span><span id="overall-status-label">Service stopped</span></span>
                    </header>
                    <section class="panel">
                        <div class="section-heading">
                            <div>
                                <p class="eyebrow">RUNTIME</p>
                                <h2 id="runtime-status-text">No active run</h2>
                            </div>
                            <div style="display: flex; gap: 8px; align-items: center;">
                                <span id="runtime-status" class="status"><span class="status-dot"></span><span id="runtime-status-label">Service stopped</span></span>
                                <button id="stop-btn" style="display: none;" class="danger" onclick="stopPreset()">Stop</button>
                            </div>
                        </div>
                        <p class="muted">{host_line}</p>
                    </section>
                    <section class="panel">
                        <div class="section-heading">
                            <div>
                                <p class="eyebrow">MODEL OUTPUT</p>
                                <h2>stdout and stderr</h2>
                            </div>
                            <div class="log-actions">
                                <span class="muted log-hint">Live tail, last 1000 lines</span>
                                <button id="live-tail-btn" class="secondary" type="button" onclick="returnToLiveTail()" disabled>Back to live</button>
                                <button class="secondary" type="button" onclick="downloadRunLogs()">Download full log</button>
                            </div>
                        </div>
                        <div class="log-view" id="output-log">
                            <div class="empty-state" id="output-empty" style="margin: 0;">No model output yet. Start a preset.</div>
                        </div>
                    </section>
                    <section class="panel">
                        <div class="section-heading">
                            <div>
                                <p class="eyebrow">PRESETS</p>
                                <h2>Saved configurations</h2>
                            </div>
                            <button class="secondary" onclick="document.getElementById('preset-form').hidden = false">New preset</button>
                        </div>
                        <form id="preset-form" hidden onsubmit="return savePreset(event)">
                            <input name="id" type="hidden"/>
                            <label>{"Name (llama.cpp alias)"}<input name="name" required/><small>{"Sent to llama-server as --alias; API clients use this as the model name"}</small></label>
                            <label>Model<input name="model" placeholder="bartowski/Qwen_Qwen3.5-35B-A3B-GGUF:Q4_K_M" required/><small>Passed to llama.cpp as -hf; downloaded into the cache if missing</small></label>
                            <fieldset><legend>{"Additional llama.cpp parameters"}</legend>
                                <p class="muted" style="grid-column: 1 / -1; margin: 0;">{"Only parameters listed here are passed to llama-server; anything omitted uses llama.cpp's own default. Leave the value blank for flags that take none, such as --metrics."}</p>
                                <div id="cli-rows"></div>
                                <button type="button" class="secondary" onclick="addCliRow()">+ Add parameter</button>
                            </fieldset>
                            <fieldset><legend>Environment variables</legend>
                                <div id="environment-rows"></div>
                                <button type="button" class="secondary" onclick="addEnvironmentRow()">+ Add environment variable</button>
                            </fieldset>
                            <datalist id="llama-arg-options">{param_options}</datalist>
                            <datalist id="llama-env-options">{env_options}</datalist>
                            <button type="submit">Save preset</button>
                            <button type="button" class="secondary" onclick="closePresetForm()">Cancel</button>
                        </form>
                        <div class="preset-list">{preset_rows}</div>
                    </section>
                    <section class="panel">
                        <div class="section-heading">
                            <div>
                                <p class="eyebrow">METRICS</p>
                                <h2>Live metrics</h2>
                            </div>
                            <span id="metrics-updated" class="muted metrics-updated" style="margin: 0;">Waiting for samples</span>
                        </div>
                        <p class="muted" style="margin-top: 10px;">Charts show up to 100 samples from the latest run. New samples are collected every five seconds by default. GPU utilization and VRAM are not collected yet. Disk activity is OS-reported workload I/O, not SSD wear or remaining life. Windows process I/O may include non-disk activity.</p>
                        <div class="metrics-grid" id="metrics-grid" hidden></div>
                        <div class="empty-state" id="metrics-empty">No metrics samples yet. Start a preset to record samples here.</div>
                        <form method="GET" action="/api/metrics/export" class="export-form">
                            <label>From (UTC)<input type="datetime-local" name="from" required/></label>
                            <label>To (UTC)<input type="datetime-local" name="to" required/></label>
                            <label>Format
                                <select name="format">
                                    <option value="csv" selected>CSV for Excel</option>
                                    <option value="json">JSON</option>
                                </select>
                            </label>
                            <button type="submit" class="secondary">Download samples</button>
                        </form>
                        <p class="muted">Export downloads every retained sample inside the range. Missing metrics export as empty CSV fields or JSON null values.</p>
                    </section>
                </main>
                <script>{catalogs_js}</script>
                <script>{r#"function editPreset(button) {
                    const preset = JSON.parse(button.dataset.preset);
                    const form = document.getElementById('preset-form');
                    form.hidden = false;
                    form.elements.id.value = preset.id;
                    form.elements.name.value = preset.name;
                    form.elements.model.value = preset.model;
                    document.getElementById('cli-rows').replaceChildren();
                    (preset.cli_params ?? []).forEach(param => addCliRow(param.flag, param.value ?? ''));
                    document.getElementById('environment-rows').replaceChildren();
                    preset.environment_variables.forEach(variable => addEnvironmentRow(variable.name, variable.value));
                    form.scrollIntoView({ behavior: 'smooth', block: 'center' });
                }
                function closePresetForm() { const form = document.getElementById('preset-form'); form.hidden = true; form.reset(); document.getElementById('cli-rows').replaceChildren(); document.getElementById('environment-rows').replaceChildren(); }
                function addEnvironmentRow(name = '', value = '') {
                    const row = document.createElement('div');
                    row.className = 'environment-row';
                    row.innerHTML = '<label>Variable name<input class="env-name" list="llama-env-options" required></label><label>Value<input class="env-value"></label><button type="button" class="danger" aria-label="Remove environment variable">Remove</button><small class="env-help"></small>';
                    row.querySelector('.env-name').value = name;
                    refreshEnvHelp(row);
                    row.querySelector('.env-value').value = value;
                    row.querySelector('button').addEventListener('click', () => row.remove());
                    document.getElementById('environment-rows').append(row);
                }
                function addCliRow(flag = '', value = '') {
                    const row = document.createElement('div');
                    row.className = 'cli-row';
                    row.innerHTML = '<label>Parameter<input class="cli-flag" list="llama-arg-options" required placeholder="--ctx-size"></label><label>Value<input class="cli-value" placeholder="Blank for flags without a value"></label><button type="button" class="danger" aria-label="Remove parameter">Remove</button><small class="cli-help"></small>';
                    row.querySelector('.cli-flag').value = flag;
                    refreshParamHelp(row);
                    row.querySelector('.cli-value').value = value;
                    row.querySelector('button').addEventListener('click', () => row.remove());
                    document.getElementById('cli-rows').append(row);
                }
                function refreshParamHelp(row) {
                    const flagInput = row.querySelector('.cli-flag');
                    const valueInput = row.querySelector('.cli-value');
                    const help = row.querySelector('.cli-help');
                    const flag = flagInput.value.trim();
                    const kind = PARAM_KINDS[flag];
                    valueInput.disabled = kind === 'none';
                    if (kind === 'none') valueInput.value = '';
                    flagInput.classList.toggle('invalid', flag !== '' && kind === undefined);
                    let invalidMessage = '';
                    if (kind && kind !== 'none') {
                        const value = valueInput.value.trim();
                        if (value !== '') {
                            if (kind === 'integer' && !/^-?\d+$/.test(value)) invalidMessage = `${flag} expects an integer value`;
                            else if (kind === 'float' && !/^-?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(value)) invalidMessage = `${flag} expects a numeric value`;
                            else if (kind === 'choice' && !(PARAM_CHOICES[flag] ?? []).includes(value)) invalidMessage = `${flag} must be one of: ${(PARAM_CHOICES[flag] ?? []).join(', ')}`;
                        }
                    }
                    valueInput.classList.toggle('invalid', invalidMessage !== '');
                    help.classList.toggle('error', invalidMessage !== '');
                    help.textContent = invalidMessage || PARAM_DESCRIPTIONS[flag] || (flag ? 'Unknown parameter' : '');
                }
                function refreshEnvHelp(row) {
                    const nameInput = row.querySelector('.env-name');
                    const help = row.querySelector('.env-help');
                    const name = nameInput.value.trim();
                    const description = ENV_DESCRIPTIONS[name];
                    nameInput.classList.toggle('invalid', name !== '' && description === undefined);
                    help.textContent = description ?? (name ? 'Unknown variable' : '');
                }
                document.addEventListener('input', event => {
                    if (event.target.classList.contains('cli-flag') || event.target.classList.contains('cli-value')) refreshParamHelp(event.target.closest('.cli-row'));
                    if (event.target.classList.contains('env-name')) refreshEnvHelp(event.target.closest('.environment-row'));
                });
                function validateRows() {
                    for (const row of document.querySelectorAll('#cli-rows .cli-row')) {
                        refreshParamHelp(row);
                        const flag = row.querySelector('.cli-flag').value.trim();
                        if (!flag) return 'Parameter name must not be empty';
                        if (row.querySelector('.cli-flag').classList.contains('invalid')) return `Unknown parameter: ${flag}`;
                        if (row.querySelector('.cli-value').classList.contains('invalid')) return row.querySelector('.cli-help').textContent;
                        if (PARAM_KINDS[flag] !== 'none' && !row.querySelector('.cli-value').value.trim()) return `${flag} requires a value`;
                    }
                    for (const row of document.querySelectorAll('#environment-rows .environment-row')) {
                        refreshEnvHelp(row);
                        const name = row.querySelector('.env-name').value.trim();
                        if (!name) return 'Environment variable name must not be empty';
                        if (row.querySelector('.env-name').classList.contains('invalid')) return `Unknown variable: ${name}`;
                    }
                    return null;
                }
                async function savePreset(event) {
                    event.preventDefault();
                    const rowError = validateRows();
                    if (rowError) { alert(`Could not save preset: ${rowError}`); return false; }
                    const form = event.currentTarget;
                    const data = new FormData(form);
                    const environment_variables = [...document.querySelectorAll('#environment-rows .environment-row')].map(row => ({ name: row.querySelector('.env-name').value, value: row.querySelector('.env-value').value }));
                    const cli_params = [...document.querySelectorAll('#cli-rows .cli-row')].map(row => { const value = row.querySelector('.cli-value').value.trim(); return { flag: row.querySelector('.cli-flag').value.trim(), value: value ? value : null }; });
                    const id = data.get('id');
                    const payload = { name: data.get('name'), model: data.get('model'), cli_params, environment_variables };
                    const response = await fetch(id ? `/api/presets/${encodeURIComponent(id)}` : '/api/presets', { method: id ? 'PUT' : 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
                    if (response.ok) location.reload(); else { const text = await response.text(); alert(text ? `Could not save preset: ${text}` : 'Could not save preset.'); }
                    return false;
                }
                async function deletePreset(button) {
                    if (!confirm('Delete this preset?')) return;
                    const response = await fetch(`/api/presets/${encodeURIComponent(button.dataset.id)}`, { method: 'DELETE' });
                    if (response.ok) location.reload(); else alert('Could not delete preset.');
                }
                async function updateRuntimeStatus() {
                    try {
                        const response = await fetch('/api/status');
                        if (response.ok) {
                            const status = await response.json();
                            if (status.active_run_id) {
                                if (displayedRunId && displayedRunId !== status.active_run_id) clearOutput();
                                lastRunId = status.active_run_id;
                            }
                            const statusEl = document.getElementById('runtime-status');
                            const statusTextEl = document.getElementById('runtime-status-text');
                            const runtimeLabelEl = document.getElementById('runtime-status-label');
                            const overallStatusEl = document.getElementById('overall-status');
                            const overallLabelEl = document.getElementById('overall-status-label');
                            const stopBtn = document.getElementById('stop-btn');
                            if (statusEl && statusTextEl && runtimeLabelEl && overallStatusEl && overallLabelEl && stopBtn) {
                                const labels = {
                                    running: ['#89d65b', 'Llama service running'],
                                    starting: ['#f0b73e', 'Llama service starting'],
                                    stopping: ['#f0b73e', 'Llama service stopping'],
                                    failed: ['#e06c73', 'Llama service failed'],
                                    stopped: ['#89948e', 'Llama service stopped'],
                                };
                                const [color, label] = labels[status.state] || labels.stopped;
                                for (const badge of [statusEl, overallStatusEl]) {
                                    const dot = badge.querySelector('.status-dot');
                                    if (dot) dot.style.background = color;
                                }
                                runtimeLabelEl.textContent = label;
                                overallLabelEl.textContent = label;
                                if (status.state === 'running') {
                                    const presetButton = [...document.querySelectorAll('.preset-list button[data-id][data-name]')].find(button => button.dataset.id === status.active_preset_id);
                                    const presetName = presetButton?.dataset.name || 'selected preset';
                                    statusTextEl.textContent = `Active preset: ${presetName}`;
                                    stopBtn.style.display = 'block';
                                    stopBtn.disabled = false;
                                } else if (status.state === 'starting') {
                                    statusTextEl.textContent = 'Starting model...';
                                    stopBtn.style.display = 'block';
                                    stopBtn.disabled = false;
                                } else if (status.state === 'stopping') {
                                    statusTextEl.textContent = 'Stopping model...';
                                    stopBtn.style.display = 'none';
                                    stopBtn.disabled = true;
                                } else if (status.state === 'failed') {
                                    statusTextEl.textContent = `Failed: ${status.message || 'unknown error'}`;
                                    stopBtn.style.display = 'none';
                                    stopBtn.disabled = false;
                                } else {
                                    statusTextEl.textContent = 'No active model';
                                    stopBtn.style.display = 'none';
                                    stopBtn.disabled = false;
                                }
                            }
                        }
                    } catch (e) {
                        console.error('Failed to fetch runtime status:', e);
                    }
                }
                async function startPreset(button) {
                    const presetId = button.dataset.id;
                    const presetName = button.dataset.name;
                    try {
                        const response = await fetch(`/api/presets/${encodeURIComponent(presetId)}/start`, { method: 'POST' });
                        if (response.ok) {
                            button.disabled = true;
                            button.textContent = 'Starting...';
                            updateRuntimeStatus();
                            const poll = async () => {
                                const status = await (await fetch('/api/status')).json();
                                if (status.state === 'starting') {
                                    setTimeout(poll, 1000);
                                } else {
                                    button.disabled = false;
                                    button.textContent = 'Start';
                                    location.reload();
                                }
                            };
                            poll();
                        } else {
                            alert('Could not start preset. Check that it exists and is valid.');
                        }
                    } catch (e) {
                        alert('Failed to start preset: ' + e);
                        button.disabled = false;
                    }
                }
                async function stopPreset() {
                    try {
                        const response = await fetch('/api/presets/stop', { method: 'POST' });
                        if (response.ok) {
                            updateRuntimeStatus();
                            const poll = async () => {
                                const status = await (await fetch('/api/status')).json();
                                if (status.state === 'stopping') {
                                    setTimeout(poll, 500);
                                } else {
                                    location.reload();
                                }
                            };
                            poll();
                        } else {
                            alert('Could not stop runtime.');
                        }
                    } catch (e) {
                        alert('Failed to stop runtime: ' + e);
                    }
                }
                let lastMetricsSignature = '';
                const metricCharts = [
                    { title: 'Generation speed', unit: 'tokens/s', series: [
                        { metric: 'predicted_tokens_seconds', label: 'Generated', color: '#c4f36a' },
                    ] },
                    { title: 'Prompt processing speed', unit: 'tokens/s', series: [
                        { metric: 'prompt_tokens_seconds', label: 'Prompt', color: '#67c8b6' },
                    ] },
                    { title: 'Request queue', unit: 'requests', series: [
                        { metric: 'requests_processing', label: 'Processing', color: '#c4f36a' },
                        { metric: 'requests_deferred', label: 'Deferred', color: '#f0a663' },
                    ] },
                    { title: 'CPU usage', unit: '%', series: [
                        { metric: 'system_cpu_usage_percent', label: 'System', color: '#c4f36a' },
                        { metric: 'process_cpu_usage_percent', label: 'Model processes', color: '#67c8b6' },
                    ] },
                    { title: 'GPU usage', unit: '%', series: [
                        { metric: 'gpu_utilization_percent', label: 'GPU', color: '#c4f36a' },
                        { metric: 'gpu_memory_utilization_percent', label: 'GPU memory', color: '#f0a663' },
                    ] },
                    { title: 'VRAM', unit: 'GiB', series: [
                        { metric: 'gpu_memory_used_bytes', label: 'Used', color: '#c4f36a', scale: 1 / 1073741824 },
                        { metric: 'gpu_process_memory_used_bytes', label: 'Model processes', color: '#f0a663', scale: 1 / 1073741824 },
                        { metric: 'gpu_memory_total_bytes', label: 'Total', color: '#67c8b6', scale: 1 / 1073741824 },
                    ] },
                    { title: 'GPU temperature', unit: '°C', series: [
                        { metric: 'gpu_temperature_celsius', label: 'GPU', color: '#c4f36a' },
                    ] },
                    { title: 'GPU clocks', unit: 'MHz', series: [
                        { metric: 'gpu_clock_sm_mhz', label: 'SM', color: '#c4f36a' },
                        { metric: 'gpu_clock_memory_mhz', label: 'Memory', color: '#f0a663' },
                    ] },
                    { title: 'GPU power', unit: 'W', series: [
                        { metric: 'gpu_power_watts', label: 'Draw', color: '#c4f36a' },
                    ] },
                    { title: 'GPU fan', unit: '%', series: [
                        { metric: 'gpu_fan_speed_percent', label: 'Fan', color: '#c4f36a' },
                    ] },
                    { title: 'GPU throttle reasons', unit: 'flags', series: [
                        { metric: 'gpu_throttle_reasons', label: 'Reasons', color: '#e06c73' },
                    ] },
                    { title: 'Model memory', unit: 'GiB', series: [
                        { metric: 'process_memory_rss_bytes', label: 'Resident', color: '#c4f36a', scale: 1 / 1073741824 },
                        { metric: 'process_peak_rss_bytes', label: 'Peak resident', color: '#67c8b6', scale: 1 / 1073741824 },
                    ] },
                    { title: 'Host memory', unit: 'GiB', series: [
                        { metric: 'system_memory_used_bytes', label: 'Used', color: '#c4f36a', scale: 1 / 1073741824 },
                        { metric: 'system_memory_available_bytes', label: 'Available', color: '#67c8b6', scale: 1 / 1073741824 },
                    ] },
                    { title: 'Memory pressure', unit: '%', series: [
                        { derived: 'swap_used_percent', label: 'Swap used', color: '#f0a663' },
                        { metric: 'system_memory_pressure_avg10_percent', label: 'Pressure average', color: '#c4f36a' },
                    ] },
                    { title: 'Host disk activity', unit: 'MiB/s', series: [
                        { metric: 'system_disk_read_bytes', label: 'Read', color: '#c4f36a', rate: 'interval' },
                        { metric: 'system_disk_written_bytes', label: 'Written', color: '#f0a663', rate: 'interval' },
                    ] },
                    { title: 'Model disk activity', unit: 'MiB/s', series: [
                        { metric: 'process_disk_read_bytes', label: 'Read', color: '#c4f36a', rate: 'interval' },
                        { metric: 'process_disk_written_bytes', label: 'Written', color: '#f0a663', rate: 'interval' },
                    ] },
                    { title: 'Disk latency', unit: 'ms', series: [
                        { metric: 'system_disk_read_latency_ms', label: 'Read', color: '#c4f36a' },
                        { metric: 'system_disk_write_latency_ms', label: 'Write', color: '#f0a663' },
                    ], statusMetric: 'system_disk_io_queue_depth', statusLabel: 'I/O queue depth' },
                    { title: 'Stability events per sample', unit: 'events', series: [
                        { metric: 'kv_preemptions_total', label: 'KV preemptions', color: '#f0a663', rate: 'counter' },
                        { metric: 'process_restart_count', label: 'Restarts', color: '#ffc1b8', rate: 'counter' },
                        { metric: 'process_cgroup_oom_kills_total', label: 'Model OOM kills', color: '#e06c73', rate: 'counter' },
                        { metric: 'llama_metrics_scrape_failures_total', label: 'Scrape failures', color: '#67c8b6', rate: 'counter' },
                    ], scrapeHealth: true },
                ];
                const svgNamespace = 'http://www.w3.org/2000/svg';
                function formatMetric(value) {
                    if (value === null || !Number.isFinite(value)) return 'No data';
                    return Intl.NumberFormat(undefined, { maximumFractionDigits: value < 10 ? 2 : 1 }).format(value);
                }
                function makeSvgElement(name, attributes = {}) {
                    const element = document.createElementNS(svgNamespace, name);
                    for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
                    return element;
                }
                function latestFiniteIndex(values) {
                    for (let i = values.length - 1; i >= 0; i--) {
                        if (Number.isFinite(values[i])) return i;
                    }
                    return -1;
                }
                function metricSeriesValues(data, series) {
                    if (series.derived === 'swap_used_percent') {
                        const usedIndex = data.metrics.indexOf('system_swap_used_bytes');
                        const totalIndex = data.metrics.indexOf('system_swap_total_bytes');
                        return data.samples.map(sample => {
                            const used = sample.values[usedIndex];
                            const total = sample.values[totalIndex];
                            return Number.isFinite(used) && Number.isFinite(total) && total > 0 ? used / total * 100 : null;
                        });
                    }
                    const index = data.metrics.indexOf(series.metric);
                    if (index < 0) return data.samples.map(() => null);
                    const raw = data.samples.map(sample => {
                        const value = sample.values[index];
                        return value === null || value === undefined || !Number.isFinite(value) ? null : value;
                    });
                    if (series.rate) {
                        return raw.map((value, i) => {
                            if (i === 0 || value === null || raw[i - 1] === null) return null;
                            const seconds = (Date.parse(data.samples[i].timestamp) - Date.parse(data.samples[i - 1].timestamp)) / 1000;
                            if (!Number.isFinite(seconds) || seconds <= 0) return null;
                            const amount = series.rate === 'counter' ? Math.max(0, value - raw[i - 1]) : Math.max(0, value);
                            return series.rate === 'interval' ? amount / seconds / 1048576 : amount;
                        });
                    }
                    return raw.map(value => value === null ? null : value * (series.scale ?? 1));
                }
                function drawMetricChart(svg, seriesData, samples) {
                    const width = 480, height = 150, left = 42, right = 8, top = 8, bottom = 24;
                    const plotWidth = width - left - right, plotHeight = height - top - bottom;
                    const values = seriesData.flatMap(series => series.values.filter(Number.isFinite));
                    if (!values.length) {
                        const label = makeSvgElement('text', { x: left, y: height / 2, class: 'chart-empty' });
                        label.textContent = 'No samples available for these metrics';
                        svg.append(label);
                        return;
                    }
                    const max = Math.max(...values, 0);
                    const min = Math.min(...values, 0);
                    const range = max - min || 1;
                    for (let i = 0; i <= 2; i++) {
                        const y = top + plotHeight * i / 2;
                        svg.append(makeSvgElement('line', { x1: left, x2: width - right, y1: y, y2: y, class: 'chart-gridline' }));
                        const axis = makeSvgElement('text', { x: left - 7, y: y + 4, 'text-anchor': 'end', class: 'chart-axis' });
                        axis.textContent = formatMetric(max - range * i / 2);
                        svg.append(axis);
                    }
                    for (const series of seriesData) {
                        let path = '';
                        let active = false;
                        series.values.forEach((value, i) => {
                            if (!Number.isFinite(value)) {
                                active = false;
                                return;
                            }
                            const x = left + (series.values.length > 1 ? plotWidth * i / (series.values.length - 1) : plotWidth);
                            const y = top + (max - value) / range * plotHeight;
                            path += `${active ? 'L' : 'M'}${x.toFixed(1)},${y.toFixed(1)} `;
                            active = true;
                        });
                        svg.append(makeSvgElement('path', { d: path.trim(), fill: 'none', stroke: series.color, 'stroke-width': 2, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }));
                        const lastIndex = latestFiniteIndex(series.values);
                        if (lastIndex >= 0) {
                            const value = series.values[lastIndex];
                            const x = left + (series.values.length > 1 ? plotWidth * lastIndex / (series.values.length - 1) : plotWidth);
                            const y = top + (max - value) / range * plotHeight;
                            svg.append(makeSvgElement('circle', { cx: x, cy: y, r: 3, fill: series.color }));
                        }
                    }
                    const first = dataTimestamp(samples, 0);
                    const last = dataTimestamp(samples, samples.length - 1);
                    const firstLabel = makeSvgElement('text', { x: left, y: height - 4, class: 'chart-axis' });
                    firstLabel.textContent = first;
                    const lastLabel = makeSvgElement('text', { x: width - right, y: height - 4, 'text-anchor': 'end', class: 'chart-axis' });
                    lastLabel.textContent = last;
                    svg.append(firstLabel, lastLabel);
                }
                function dataTimestamp(samples, index) {
                    if (!samples?.length) return '';
                    const timestamp = samples[Math.max(0, Math.min(index, samples.length - 1))]?.timestamp;
                    return timestamp ? new Date(timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }) : '';
                }
                function renderMetricCharts(data) {
                    const grid = document.getElementById('metrics-grid');
                    if (!grid) return;
                    grid.replaceChildren();
                    for (const definition of metricCharts) {
                        const card = document.createElement('article');
                        card.className = 'chart-card';
                        const heading = document.createElement('div');
                        heading.className = 'chart-heading';
                        const title = document.createElement('h3');
                        title.textContent = definition.title;
                        const unit = document.createElement('span');
                        unit.className = 'chart-unit';
                        unit.textContent = definition.unit;
                        heading.append(title, unit);
                        const seriesData = definition.series.map(series => ({
                            ...series,
                            values: metricSeriesValues(data, series),
                        }));
                        const legend = document.createElement('div');
                        legend.className = 'chart-legend';
                        for (const series of seriesData) {
                            const item = document.createElement('span');
                            const swatch = document.createElement('i');
                            swatch.style.backgroundColor = series.color;
                            const latestIndex = latestFiniteIndex(series.values);
                            const latest = latestIndex < 0 ? null : series.values[latestIndex];
                            item.append(swatch, document.createTextNode(`${series.label} ${formatMetric(latest)}`));
                            legend.append(item);
                        }
                        const svg = makeSvgElement('svg', { viewBox: '0 0 480 150', role: 'img', 'aria-label': `${definition.title} over recent samples` });
                        drawMetricChart(svg, seriesData, data.samples);
                        card.append(heading, svg, legend);
                        if (definition.statusMetric) {
                            const statusIndex = data.metrics.indexOf(definition.statusMetric);
                            const statusValue = statusIndex < 0 ? null : data.samples.at(-1).values[statusIndex];
                            const status = document.createElement('p');
                            status.className = 'chart-status';
                            status.textContent = `${definition.statusLabel}: ${formatMetric(statusValue)}`;
                            card.append(status);
                        }
                        if (definition.scrapeHealth && data.samples.length) {
                            const successIndex = data.metrics.indexOf('llama_metrics_scrape_success');
                            const success = successIndex < 0 ? null : data.samples.at(-1).values[successIndex];
                            const health = document.createElement('p');
                            health.className = `scrape-health ${success === 1 ? 'healthy' : success === 0 ? 'unhealthy' : ''}`;
                            health.textContent = success === 1 ? 'Last scrape succeeded' : success === 0 ? 'Last scrape failed' : 'Scrape status unavailable';
                            card.append(health);
                        }
                        grid.append(card);
                    }
                }
                async function loadMetrics() {
                    try {
                        const response = await fetch('/api/metrics?limit=100');
                        if (!response.ok) return;
                        const data = await response.json();
                        const signature = JSON.stringify(data);
                        if (signature === lastMetricsSignature) return;
                        lastMetricsSignature = signature;
                        const grid = document.getElementById('metrics-grid');
                        const empty = document.getElementById('metrics-empty');
                        const updated = document.getElementById('metrics-updated');
                        if (!grid || !empty) return;
                        const latestRunId = data.samples.at(-1)?.run_id;
                        const runSamples = latestRunId ? data.samples.filter(sample => sample.run_id === latestRunId) : [];
                        const hasSamples = runSamples.length > 0;
                        grid.hidden = !hasSamples;
                        empty.hidden = hasSamples;
                        if (hasSamples) renderMetricCharts({ ...data, samples: runSamples });
                        if (updated) updated.textContent = hasSamples ? `Latest sample ${new Date(runSamples.at(-1).timestamp).toLocaleTimeString()} · refreshes every 5 seconds` : 'Waiting for samples';
                    } catch (e) {
                        console.error('Failed to fetch metrics:', e);
                    }
                }
                let lastOutputSeq = 0;
                let outputStarted = false;
                let stickToBottom = true;
                let displayedRunId = null;
                let lastRunId = null;
                const outputLogEl = document.getElementById('output-log');
                if (outputLogEl) {
                    outputLogEl.addEventListener('scroll', () => {
                        stickToBottom = outputLogEl.scrollHeight - outputLogEl.scrollTop - outputLogEl.clientHeight < 48;
                        const liveTailButton = document.getElementById('live-tail-btn');
                        if (liveTailButton) liveTailButton.disabled = stickToBottom;
                    });
                }
                function clearOutput() {
                    if (!outputLogEl) return;
                    outputLogEl.replaceChildren();
                    const empty = document.createElement('div');
                    empty.id = 'output-empty';
                    empty.className = 'empty-state';
                    empty.textContent = 'Waiting for model output...';
                    outputLogEl.append(empty);
                    lastOutputSeq = 0;
                    outputStarted = false;
                    displayedRunId = null;
                    stickToBottom = true;
                    outputLogEl.scrollTop = outputLogEl.scrollHeight;
                    const liveTailButton = document.getElementById('live-tail-btn');
                    if (liveTailButton) liveTailButton.disabled = true;
                }
                function returnToLiveTail() {
                    stickToBottom = true;
                    if (outputLogEl) outputLogEl.scrollTop = outputLogEl.scrollHeight;
                    const liveTailButton = document.getElementById('live-tail-btn');
                    if (liveTailButton) liveTailButton.disabled = true;
                }
                function downloadRunLogs() {
                    const url = lastRunId
                        ? `/api/logs/download?run_id=${encodeURIComponent(lastRunId)}`
                        : '/api/logs/download';
                    window.location.href = url;
                }
                async function loadOutput() {
                    const view = document.getElementById('output-log');
                    if (!view) return;
                    try {
                        const response = await fetch(`/api/logs?after=${lastOutputSeq}`);
                        if (!response.ok) return;
                        const lines = await response.json();
                        if (!lines.length) return;
                        if (!outputStarted) {
                            outputStarted = true;
                            document.getElementById('output-empty')?.remove();
                        }
                        for (const line of lines) {
                            if (displayedRunId === null) displayedRunId = line.run_id;
                            const row = document.createElement('div');
                            row.className = line.stream === 'stderr' ? 'log-line stderr' : 'log-line';
                            const stamp = document.createElement('span');
                            stamp.className = 'log-ts';
                            stamp.textContent = line.timestamp;
                            row.append(stamp, document.createTextNode(` ${line.text}`));
                            view.append(row);
                            lastOutputSeq = line.seq;
                        }
                        while (view.children.length > 1000) view.firstChild?.remove();
                        if (stickToBottom) view.scrollTop = view.scrollHeight;
                    } catch (e) {
                        console.error('Failed to fetch model output:', e);
                    }
                }
                const exportFrom = document.querySelector('input[name="from"]');
                const exportTo = document.querySelector('input[name="to"]');
                if (exportFrom && exportTo && !exportFrom.value && !exportTo.value) {
                    const now = Date.now();
                    exportTo.value = new Date(now).toISOString().slice(0, 16);
                    exportFrom.value = new Date(now - 86400000).toISOString().slice(0, 16);
                }
                updateRuntimeStatus();
                setInterval(updateRuntimeStatus, 1000);
                loadMetrics();
                setInterval(loadMetrics, 5000);
                loadOutput();
                setInterval(loadOutput, 1000);"#}</script>
            </body>
        </html>
    }
}

const STYLES: &str = r#"
    :root { color-scheme: dark; font-family: Inter, ui-sans-serif, system-ui, sans-serif; background: #09090b; color: #fafafa; font-synthesis: none; --bg: #09090b; --panel: #111113; --panel-raised: #18181b; --border: #27272a; --muted: #a1a1aa; --accent: #a78bfa; --accent-strong: #7c3aed; }
    * { box-sizing: border-box; }
    body { margin: 0; min-height: 100vh; background: radial-gradient(ellipse at 50% -18%, #1d1630 0, transparent 48%), var(--bg); }
    .page { width: min(1120px, calc(100% - 40px)); margin: 0 auto; padding: 48px 0 80px; }
    .topbar, .section-heading { display: flex; align-items: center; justify-content: space-between; gap: 20px; }
    .topbar { margin-bottom: 30px; }
    .eyebrow { margin: 0 0 8px; color: var(--accent); font-size: 11px; font-weight: 750; letter-spacing: .15em; }
    h1, h2, p { margin-top: 0; }
    h1 { margin-bottom: 0; font-size: 32px; letter-spacing: -.045em; }
    h2 { margin: 0; font-size: 18px; letter-spacing: -.025em; }
    .status { display: inline-flex; align-items: center; gap: 9px; padding: 8px 11px; border: 1px solid var(--border); border-radius: 999px; background: #111113; color: #d4d4d8; font-size: 12px; }
    .status-dot { width: 8px; height: 8px; border-radius: 50%; background: #71717a; box-shadow: 0 0 12px currentColor; }
    .panel { margin-top: 14px; padding: 22px; border: 1px solid var(--border); border-radius: 12px; background: linear-gradient(145deg, #141416, #101012 75%); box-shadow: 0 10px 32px #00000020; }
    .muted { margin: 16px 0 0; color: var(--muted); font-size: 13px; line-height: 1.6; }
    button { padding: 9px 13px; border: 1px solid transparent; border-radius: 7px; background: var(--accent-strong); color: #fff; font: inherit; font-size: 13px; font-weight: 650; cursor: pointer; transition: background .15s, border-color .15s, transform .15s; }
    button:hover:not(:disabled) { background: #6d28d9; transform: translateY(-1px); }
    button.secondary { border-color: #3f3f46; background: #1c1c20; color: #e4e4e7; }
    button.secondary:hover:not(:disabled) { border-color: #71717a; background: #27272a; }
    button:focus-visible, input:focus-visible, select:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
    button:disabled { opacity: .48; cursor: not-allowed; }
    .empty-state { margin-top: 20px; padding: 20px; border: 1px dashed #3f3f46; border-radius: 8px; color: var(--muted); font-size: 13px; }
    .metrics-updated { text-align: right; font-size: 12px; }
    .metrics-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr)); gap: 12px; margin-top: 18px; }
    .chart-card { min-width: 0; padding: 14px; border: 1px solid var(--border); border-radius: 9px; background: #0e0e10; }
    .chart-heading { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; }
    .chart-heading h3 { margin: 0; font-size: 14px; }
    .chart-unit { color: var(--muted); font-size: 11px; }
    .chart-card svg { display: block; width: 100%; height: auto; margin-top: 10px; overflow: visible; }
    .chart-gridline { stroke: #27272a; stroke-width: 1; }
    .chart-axis, .chart-empty { fill: #a1a1aa; font: 10px ui-sans-serif, system-ui, sans-serif; }
    .chart-empty { font-size: 12px; }
    .chart-legend { display: flex; flex-wrap: wrap; gap: 8px 14px; color: #d4d4d8; font-size: 11px; }
    .chart-legend span { display: inline-flex; align-items: center; gap: 5px; }
    .chart-legend i { width: 7px; height: 7px; border-radius: 50%; }
    .chart-status { margin: 10px 0 0; color: #d4d4d8; font-size: 11px; }
    .scrape-health { margin: 10px 0 0; color: var(--muted); font-size: 11px; }
    .scrape-health.healthy { color: #a3e635; }
    .scrape-health.unhealthy { color: #fda4af; }
    .log-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; }
    .log-hint { margin: 0 4px 0 0; font-size: 11px; }
    .log-view { margin-top: 16px; height: 340px; overflow-y: auto; padding: 14px; border: 1px solid #29292e; border-radius: 8px; background: #09090b; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 12px; line-height: 1.6; scrollbar-color: #3f3f46 #09090b; }
    .log-line { white-space: pre-wrap; overflow-wrap: anywhere; color: #d4d4d8; }
    .log-line.stderr { color: #fda4af; }
    .log-ts { color: #71717a; }
    .export-form { grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); align-items: end; }
    .preset-list { display: grid; gap: 12px; margin-top: 18px; }
    .preset-card { display: flex; justify-content: space-between; gap: 16px; padding: 16px; border: 1px solid #2e2e33; border-radius: 8px; background: #111113; }
    .preset-card h3 { margin: 0 0 8px; font-size: 16px; }
    .preset-actions { display: flex; align-items: flex-start; gap: 8px; }
    button.danger { padding: 9px 13px; border: 1px solid #7f1d36; border-radius: 7px; background: #2a1019; color: #fda4af; font: inherit; font-size: 13px; font-weight: 650; }
    button.danger:hover:not(:disabled) { border-color: #be123c; background: #3f1022; }
    .detail { margin: 7px 0 0; color: var(--muted); font-size: 12px; overflow-wrap: anywhere; }
    form { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 18px; }
    fieldset { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; grid-column: 1 / -1; min-width: 0; padding: 14px; border: 1px solid #303036; border-radius: 8px; }
    #environment-rows, #cli-rows { display: grid; gap: 8px; grid-column: 1 / -1; }
    .environment-row, .cli-row { display: grid; grid-template-columns: 1fr 1fr auto; align-items: end; gap: 8px; }
    .cli-help, .env-help { grid-column: 1 / -1; }
    .cli-help.error, .env-help.error { color: #fb7185; }
    input.invalid { border-color: #fb7185; }
    input:disabled { opacity: .45; }
    legend { padding: 0 6px; color: #e4e4e7; font-size: 13px; font-weight: 650; }
    label { display: grid; gap: 6px; color: #d4d4d8; font-size: 12px; }
    input, textarea, select { width: 100%; padding: 9px; border: 1px solid #3f3f46; border-radius: 6px; background: #0d0d0f; color: #fafafa; font: inherit; }
    input::placeholder { color: #71717a; }
    small { color: var(--muted); font-size: 11px; }
    textarea { min-height: 70px; }
    form button { align-self: end; }
    @media (max-width: 720px) { .section-heading { align-items: flex-start; flex-direction: column; } .log-actions { width: 100%; justify-content: flex-start; flex-wrap: wrap; } .log-hint { width: 100%; } .preset-card { flex-direction: column; } .preset-actions { flex-wrap: wrap; } }
    @media (max-width: 560px) { .page { width: min(100% - 24px, 1120px); padding-top: 28px; } .panel { padding: 16px; } h1 { font-size: 26px; } .topbar { align-items: flex-start; flex-direction: column; gap: 14px; } form, fieldset { grid-template-columns: 1fr; } .environment-row, .cli-row { grid-template-columns: 1fr; } .cli-help, .env-help { grid-column: auto; } }
"#;
