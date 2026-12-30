use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::Html,
    routing::{get, post, put},
};
use leptos::{prelude::*, tachys::view::RenderHtml};
use uuid::Uuid;

use crate::{
    runtime::{RuntimeManager, RuntimeStatus},
    storage::SqlitePool,
    storage::presets::{self, GpuLayers, Preset, PresetInput},
};

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
    runtime_manager: RuntimeManager,
}

impl AppState {
    fn new(pool: SqlitePool, runtime_manager: RuntimeManager) -> Self {
        Self {
            pool,
            runtime_manager,
        }
    }
}

pub fn router(pool: SqlitePool, runtime_manager: RuntimeManager) -> Router {
    let state = AppState::new(pool, runtime_manager);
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
        .with_state(state)
}

async fn index(State(state): State<AppState>) -> Result<Html<String>, StatusCode> {
    let presets = presets::list(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let page = view! { <Dashboard presets=presets/> };
    Ok(Html(page.to_html()))
}

async fn list_presets(State(state): State<AppState>) -> Result<Json<Vec<Preset>>, StatusCode> {
    presets::list(&state.pool)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn create_preset(
    State(state): State<AppState>,
    Json(input): Json<PresetInput>,
) -> Result<(StatusCode, Json<Preset>), StatusCode> {
    presets::create(&state.pool, input)
        .await
        .map(|preset| (StatusCode::CREATED, Json(preset)))
        .map_err(|_| StatusCode::BAD_REQUEST)
}

async fn update_preset(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<PresetInput>,
) -> Result<Json<Preset>, StatusCode> {
    presets::update(&state.pool, &id, input)
        .await
        .map(|preset| preset.map(Json).ok_or(StatusCode::NOT_FOUND))
        .map_err(|_| StatusCode::BAD_REQUEST)?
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

async fn start_preset(
    State(state): State<AppState>,
    Path(preset_id): Path<String>,
) -> Result<Json<RuntimeStatus>, (StatusCode, String)> {
    let preset = presets::get(&state.pool, &preset_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Preset not found".to_string()))?;

    let run_id = Uuid::new_v4().to_string();

    // Convert preset to PresetConfig for the command
    use crate::runtime::PresetConfig;
    let config: PresetConfig = (&preset).into();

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
    Path(_preset_id): Path<String>,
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
fn Dashboard(presets: Vec<Preset>) -> impl IntoView {
    let preset_rows = presets.iter().map(|preset| {
        let environment = &preset.environment_variables;
        let settings = &preset.server_settings;
        let defaults = &preset.api_defaults;
        let env_text = environment.iter().map(|entry| format!("{}={}", entry.name, entry.value)).collect::<Vec<_>>().join("\n");
        let id = preset.id.clone();
        let preset_json = serde_json::json!({
            "id": preset.id,
            "name": preset.name,
            "model": preset.model,
            "cache_dir": preset.cache_dir,
            "server_settings": settings,
            "environment_variables": environment,
            "api_defaults": defaults,
        }).to_string();
        let subtitle = if preset.cache_dir.is_empty() {
            preset.model.clone()
        } else {
            format!("{} · {}", preset.model, preset.cache_dir)
        };
        view! {
        <article class="preset-card">
            <div><h3>{preset.name.clone()}</h3><p class="muted">{subtitle}</p>
                <p class="detail">Server: {format!("{}:{} · context {} · parallel {} · threads {} · GPU layers {}", settings.host, settings.port, if settings.context_size == 0 { "model default".to_string() } else { settings.context_size.to_string() }, if settings.parallelism == -1 { "auto".to_string() } else { settings.parallelism.to_string() }, settings.threads.map_or("default".to_string(), |n| n.to_string()), match settings.gpu_layers { GpuLayers::Auto => "auto".to_string(), GpuLayers::All => "all".to_string(), GpuLayers::Count(n) => n.to_string() })}</p>
                <p class="detail">Environment: {env_text}</p>
                <p class="detail">Generation defaults: {format!("temperature {} · top-p {} · top-k {} · max tokens {} · repeat penalty {}", defaults.temperature, defaults.top_p, defaults.top_k, if defaults.max_tokens == -1 { "unlimited".to_string() } else { defaults.max_tokens.to_string() }, defaults.repeat_penalty)}</p>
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
                        <span class="status"><span class="status-dot"></span>Stopped</span>
                    </header>
                    <section class="panel">
                        <div class="section-heading">
                            <div>
                                <p class="eyebrow">RUNTIME</p>
                                <h2 id="runtime-status-text">No active run</h2>
                            </div>
                            <div style="display: flex; gap: 8px; align-items: center;">
                                <span id="runtime-status" class="status"><span class="status-dot"></span>Stopped</span>
                                <button id="stop-btn" style="display: none;" class="danger" onclick="stopPreset()">Stop</button>
                            </div>
                        </div>
                        <p class="muted">Create a preset to configure llama-server.</p>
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
                            <label>Cache directory<input name="cache_dir" placeholder="llama.cpp model cache directory"/><small>Set as LLAMA_CACHE for llama-server; leave blank to inherit the dashboard environment</small></label>
                            <fieldset><legend>llama-server settings</legend>
                                <label>Host<input name="host" value="0.0.0.0" required/></label>
                                <label>Port<input name="port" type="number" min="1" max="65535" value="11434" required/></label>
                                <label>Context size<input name="context_size" type="number" min="0" value="0" required/><small>0 uses the model default</small></label>
                                <label>Parallel slots<input name="parallelism" type="number" min="-1" value="-1" required/><small>-1 selects automatic</small></label>
                                <label>CPU threads<input name="threads" type="number" min="1" placeholder="Use llama.cpp default"/></label>
                                <label>GPU layers<select name="gpu_layers_mode"><option value="auto">Automatic</option><option value="all">All layers</option><option value="count">Number of layers</option></select></label>
                                <label id="gpu-layers-count-wrap" hidden>GPU layer count<input name="gpu_layers_count" type="number" min="0" value="0"/></label>
                            </fieldset>
                            <fieldset><legend>Environment variables</legend>
                                <div id="environment-rows"></div>
                                <button type="button" class="secondary" onclick="addEnvironmentRow()">Add environment variable</button>
                            </fieldset>
                            <fieldset><legend>{"API generation defaults (llama.cpp defaults)"}</legend>
                                <p class="muted" style="grid-column: 1 / -1; margin: 0;">{"Pre-filled with llama.cpp defaults and passed to llama-server as --temp, --top-k, --top-p, and --repeat-penalty. Edit to override; per-request API parameters still take precedence."}</p>
                                <label>Temperature<input name="temperature" type="number" min="0" step="0.01" value="0.8" required/></label>
                                <label>Top-p<input name="top_p" type="number" min="0" max="1" step="0.01" value="0.95" required/></label>
                                <label>Top-k<input name="top_k" type="number" min="0" value="40" required/></label>
                                <label>Maximum tokens<input name="max_tokens" type="number" min="-1" value="-1" required/><small>{"-1 means no limit (llama.cpp default)"}</small></label>
                                <label>Repeat penalty<input name="repeat_penalty" type="number" min="0" step="0.01" value="1" required/><small>{"1.0 disables it (llama.cpp default)"}</small></label>
                            </fieldset>
                            <button type="submit">Save preset</button>
                            <button type="button" class="secondary" onclick="closePresetForm()">Cancel</button>
                        </form>
                        <div class="preset-list">{preset_rows}</div>
                    </section>
                    <section class="panel">
                        <div class="section-heading">
                            <div>
                                <p class="eyebrow">RECENT RUNS</p>
                                <h2>Inference history</h2>
                            </div>
                        </div>
                        <div class="empty-state">Run a preset to see metrics and host activity here.</div>
                    </section>
                </main>
                <script>{r#"function editPreset(button) {
                    const preset = JSON.parse(button.dataset.preset);
                    const form = document.getElementById('preset-form');
                    form.hidden = false;
                    form.elements.id.value = preset.id;
                    form.elements.name.value = preset.name;
                    form.elements.model.value = preset.model;
                    form.elements.cache_dir.value = preset.cache_dir;
                    document.getElementById('environment-rows').replaceChildren();
                    preset.environment_variables.forEach(variable => addEnvironmentRow(variable.name, variable.value));
                    const settings = preset.server_settings;
                    form.elements.host.value = settings.host;
                    form.elements.port.value = settings.port;
                    form.elements.context_size.value = settings.context_size;
                    form.elements.parallelism.value = settings.parallelism;
                    form.elements.threads.value = settings.threads ?? '';
                    form.elements.gpu_layers_mode.value = settings.gpu_layers.mode;
                    form.elements.gpu_layers_count.value = settings.gpu_layers.mode === 'count' ? settings.gpu_layers.count : 0;
                    document.getElementById('gpu-layers-count-wrap').hidden = settings.gpu_layers.mode !== 'count';
                    form.elements.environment_variables.value = preset.environment_variables.map(v => `${v.name}=${v.value}`).join('\n');
                    form.elements.temperature.value = preset.api_defaults.temperature;
                    form.elements.top_p.value = preset.api_defaults.top_p;
                    form.elements.top_k.value = preset.api_defaults.top_k;
                    form.elements.max_tokens.value = preset.api_defaults.max_tokens;
                    form.elements.repeat_penalty.value = preset.api_defaults.repeat_penalty;
                    form.scrollIntoView({ behavior: 'smooth', block: 'center' });
                }
                function closePresetForm() { const form = document.getElementById('preset-form'); form.hidden = true; form.reset(); document.getElementById('environment-rows').replaceChildren(); document.getElementById('gpu-layers-count-wrap').hidden = true; }
                function addEnvironmentRow(name = '', value = '') {
                    const row = document.createElement('div');
                    row.className = 'environment-row';
                    row.innerHTML = '<label>Variable name<input class="env-name" required></label><label>Value<input class="env-value"></label><button type="button" class="danger" aria-label="Remove environment variable">Remove</button>';
                    row.querySelector('.env-name').value = name;
                    row.querySelector('.env-value').value = value;
                    row.querySelector('button').addEventListener('click', () => row.remove());
                    document.getElementById('environment-rows').append(row);
                }
                document.addEventListener('change', event => {
                    if (event.target.name === 'gpu_layers_mode') document.getElementById('gpu-layers-count-wrap').hidden = event.target.value !== 'count';
                });
                async function savePreset(event) {
                    event.preventDefault();
                    const form = event.currentTarget;
                    const data = new FormData(form);
                    const environment_variables = [...document.querySelectorAll('#environment-rows .environment-row')].map(row => ({ name: row.querySelector('.env-name').value, value: row.querySelector('.env-value').value }));
                    const id = data.get('id');
                    const gpuMode = data.get('gpu_layers_mode');
                    const gpu_layers = gpuMode === 'count' ? { mode: 'count', count: Number(data.get('gpu_layers_count')) } : { mode: gpuMode };
                    const payload = { name: data.get('name'), model: data.get('model'), cache_dir: data.get('cache_dir'), server_settings: { host: data.get('host'), port: Number(data.get('port')), context_size: Number(data.get('context_size')), parallelism: Number(data.get('parallelism')), threads: data.get('threads') ? Number(data.get('threads')) : null, gpu_layers }, environment_variables, api_defaults: { temperature: Number(data.get('temperature')), top_p: Number(data.get('top_p')), top_k: Number(data.get('top_k')), max_tokens: Number(data.get('max_tokens')), repeat_penalty: Number(data.get('repeat_penalty')) } };
                    const response = await fetch(id ? `/api/presets/${encodeURIComponent(id)}` : '/api/presets', { method: id ? 'PUT' : 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
                    if (response.ok) location.reload(); else alert('Could not save preset. Check that its name is unique and all values are valid.');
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
                            const statusEl = document.getElementById('runtime-status');
                            const statusTextEl = document.getElementById('runtime-status-text');
                            const stopBtn = document.getElementById('stop-btn');
                            if (statusEl && statusTextEl && stopBtn) {
                                const dot = statusEl.querySelector('.status-dot');
                                if (dot) {
                                    if (status.state === 'running') {
                                        dot.style.background = '#89d65b';
                                        statusTextEl.textContent = `Running: ${status.active_preset_id || 'unknown'}`;
                                        stopBtn.style.display = 'block';
                                    } else if (status.state === 'starting') {
                                        dot.style.background = '#f0b73e';
                                        statusTextEl.textContent = 'Starting...';
                                        stopBtn.style.display = 'block';
                                    } else if (status.state === 'stopping') {
                                        dot.style.background = '#f0b73e';
                                        statusTextEl.textContent = 'Stopping...';
                                        stopBtn.style.display = 'none';
                                        stopBtn.disabled = true;
                                    } else if (status.state === 'failed') {
                                        dot.style.background = '#e06c73';
                                        statusTextEl.textContent = `Failed: ${status.message || 'unknown error'}`;
                                        stopBtn.style.display = 'none';
                                    } else {
                                        dot.style.background = '#89948e';
                                        statusTextEl.textContent = 'No active run';
                                        stopBtn.style.display = 'none';
                                    }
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
                                if (status.state === 'running' || status.state === 'starting') {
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
                }"#}</script>
            </body>
        </html>
    }
}

const STYLES: &str = r#"
    :root { color-scheme: dark; font-family: Inter, ui-sans-serif, system-ui, sans-serif; background: #101315; color: #edf1ef; }
    * { box-sizing: border-box; }
    body { margin: 0; }
    .page { width: min(1080px, calc(100% - 40px)); margin: 0 auto; padding: 44px 0 72px; }
    .topbar, .section-heading { display: flex; align-items: center; justify-content: space-between; gap: 20px; }
    .topbar { margin-bottom: 32px; }
    .eyebrow { margin: 0 0 8px; color: #8fa39a; font-size: 11px; font-weight: 700; letter-spacing: .14em; }
    h1, h2, p { margin-top: 0; }
    h1 { margin-bottom: 0; font-size: 30px; letter-spacing: -.04em; }
    h2 { margin: 0; font-size: 18px; letter-spacing: -.02em; }
    .status { display: inline-flex; align-items: center; gap: 9px; color: #c0cbc5; font-size: 13px; }
    .status-dot { width: 8px; height: 8px; border-radius: 50%; background: #89948e; }
    .panel { margin-top: 16px; padding: 22px; border: 1px solid #2a3430; border-radius: 12px; background: #171c1a; }
    .muted { margin: 18px 0 0; color: #9eaaa4; font-size: 14px; }
    button { padding: 9px 13px; border: 0; border-radius: 7px; background: #c4f36a; color: #18200f; font: inherit; font-size: 13px; font-weight: 700; }
    button.secondary { border: 1px solid #39443f; background: #202724; color: #d6dfda; }
    button:disabled { opacity: .45; }
    .empty-state { margin-top: 20px; padding: 20px; border: 1px dashed #34413a; border-radius: 8px; color: #9eaaa4; font-size: 14px; }
    .preset-list { display: grid; gap: 12px; margin-top: 18px; }
    .preset-card { display: flex; justify-content: space-between; gap: 16px; padding: 16px; border: 1px solid #303b35; border-radius: 8px; }
    .preset-card h3 { margin: 0 0 8px; font-size: 16px; }
    .preset-actions { display: flex; align-items: flex-start; gap: 8px; }
    button.danger { padding: 9px 13px; border: 1px solid #68403b; border-radius: 7px; background: #392321; color: #ffc1b8; font: inherit; font-size: 13px; font-weight: 700; }
    .detail { margin: 7px 0 0; color: #9eaaa4; font-size: 12px; overflow-wrap: anywhere; }
    form { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 18px; }
    fieldset { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; grid-column: 1 / -1; min-width: 0; padding: 14px; border: 1px solid #303b35; border-radius: 8px; }
    #environment-rows { display: grid; gap: 8px; grid-column: 1 / -1; }
    .environment-row { display: grid; grid-template-columns: 1fr 1fr auto; align-items: end; gap: 8px; }
    legend { padding: 0 6px; color: #d6dfda; font-size: 13px; font-weight: 700; }
    label { display: grid; gap: 6px; color: #aebbb4; font-size: 12px; }
    input, textarea, select { width: 100%; padding: 9px; border: 1px solid #39443f; border-radius: 6px; background: #101513; color: #edf1ef; font: inherit; }
    small { color: #8fa39a; font-size: 11px; }
    textarea { min-height: 70px; }
    form button { align-self: end; }
    @media (max-width: 560px) { .page { width: min(100% - 24px, 1080px); padding-top: 28px; } .panel { padding: 16px; } h1 { font-size: 25px; } }
"#;
