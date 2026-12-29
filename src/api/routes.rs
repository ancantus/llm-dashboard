use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::Html,
    routing::{get, put},
};
use leptos::{prelude::*, tachys::view::RenderHtml};

use crate::{
    runtime::RuntimeStatus,
    storage::SqlitePool,
    storage::presets::{self, Preset, PresetInput},
};

pub fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/health", get(health))
        .route("/api/status", get(status))
        .route("/api/presets", get(list_presets).post(create_preset))
        .route(
            "/api/presets/{id}",
            put(update_preset).delete(delete_preset),
        )
        .with_state(pool)
}

async fn index(State(pool): State<SqlitePool>) -> Result<Html<String>, StatusCode> {
    let presets = presets::list(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let page = view! { <Dashboard presets=presets/> };
    Ok(Html(page.to_html()))
}

async fn list_presets(State(pool): State<SqlitePool>) -> Result<Json<Vec<Preset>>, StatusCode> {
    presets::list(&pool)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn create_preset(
    State(pool): State<SqlitePool>,
    Json(input): Json<PresetInput>,
) -> Result<(StatusCode, Json<Preset>), StatusCode> {
    presets::create(&pool, input)
        .await
        .map(|preset| (StatusCode::CREATED, Json(preset)))
        .map_err(|_| StatusCode::BAD_REQUEST)
}

async fn update_preset(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
    Json(input): Json<PresetInput>,
) -> Result<Json<Preset>, StatusCode> {
    presets::update(&pool, &id, input)
        .await
        .map(|preset| preset.map(Json).ok_or(StatusCode::NOT_FOUND))
        .map_err(|_| StatusCode::BAD_REQUEST)?
}

async fn delete_preset(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    presets::delete(&pool, &id)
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

async fn status() -> Json<RuntimeStatus> {
    Json(RuntimeStatus::stopped())
}

#[derive(serde::Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[component]
fn Dashboard(presets: Vec<Preset>) -> impl IntoView {
    let preset_rows = presets.iter().map(|preset| {
        let arguments: Vec<String> = serde_json::from_str(&preset.launch_arguments).unwrap_or_default();
        let environment: Vec<crate::storage::presets::EnvironmentVariable> = serde_json::from_str(&preset.environment_variables).unwrap_or_default();
        let defaults: crate::storage::presets::ApiDefaults = serde_json::from_str(&preset.api_defaults).unwrap_or(crate::storage::presets::ApiDefaults { host: String::new(), port: 0, context_size: 0, parallelism: 0 });
        let args_text = arguments.join("\n");
        let env_text = environment.iter().map(|entry| format!("{}={}", entry.name, entry.value)).collect::<Vec<_>>().join("\n");
        let id = preset.id.clone();
        let preset_json = serde_json::json!({
            "id": preset.id,
            "name": preset.name,
            "server_executable": preset.server_executable,
            "model_path": preset.model_path,
            "launch_arguments": arguments,
            "environment_variables": environment,
            "api_defaults": defaults,
        }).to_string();
        view! {
        <article class="preset-card">
            <div><h3>{preset.name.clone()}</h3><p class="muted">{preset.server_executable.clone()}{" · "}{preset.model_path.clone()}</p>
                <p class="detail">Arguments: {args_text}</p>
                <p class="detail">Environment: {env_text}</p>
                <p class="detail">API defaults: {format!("{}:{} · context {} · parallel {}", defaults.host, defaults.port, defaults.context_size, defaults.parallelism)}</p>
            </div>
            <div class="preset-actions">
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
                                <h2>No active run</h2>
                            </div>
                            <button disabled>Start run</button>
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
                            <label>Name<input name="name" required/></label>
                            <label>llama-server executable<input name="server_executable" required/></label>
                            <label>Model path<input name="model_path" required/></label>
                            <label>Launch arguments, one per line<textarea name="launch_arguments"></textarea></label>
                            <label>Environment variables, KEY=VALUE per line<textarea name="environment_variables"></textarea></label>
                            <label>API host<input name="host" value="127.0.0.1"/></label>
                            <label>API port<input name="port" type="number" value="8080"/></label>
                            <label>Context size<input name="context_size" type="number" value="4096"/></label>
                            <label>Parallel requests<input name="parallelism" type="number" value="1"/></label>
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
                    form.elements.server_executable.value = preset.server_executable;
                    form.elements.model_path.value = preset.model_path;
                    form.elements.launch_arguments.value = preset.launch_arguments.join('\n');
                    form.elements.environment_variables.value = preset.environment_variables.map(v => `${v.name}=${v.value}`).join('\n');
                    form.elements.host.value = preset.api_defaults.host;
                    form.elements.port.value = preset.api_defaults.port;
                    form.elements.context_size.value = preset.api_defaults.context_size;
                    form.elements.parallelism.value = preset.api_defaults.parallelism;
                    form.scrollIntoView({ behavior: 'smooth', block: 'center' });
                }
                function closePresetForm() { const form = document.getElementById('preset-form'); form.hidden = true; form.reset(); }
                async function savePreset(event) {
                    event.preventDefault();
                    const form = event.currentTarget;
                    const data = new FormData(form);
                    const environment_variables = String(data.get('environment_variables')).split('\n').filter(Boolean).map(line => { const i = line.indexOf('='); return { name: line.slice(0, i), value: line.slice(i + 1) }; });
                    const id = data.get('id');
                    const response = await fetch(id ? `/api/presets/${encodeURIComponent(id)}` : '/api/presets', { method: id ? 'PUT' : 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: data.get('name'), server_executable: data.get('server_executable'), model_path: data.get('model_path'), launch_arguments: String(data.get('launch_arguments')).split('\n').filter(Boolean), environment_variables, api_defaults: { host: data.get('host'), port: Number(data.get('port')), context_size: Number(data.get('context_size')), parallelism: Number(data.get('parallelism')) } }) });
                    if (response.ok) location.reload(); else alert('Could not save preset. Check that its name is unique and all values are valid.');
                    return false;
                }
                async function deletePreset(button) {
                    if (!confirm('Delete this preset?')) return;
                    const response = await fetch(`/api/presets/${encodeURIComponent(button.dataset.id)}`, { method: 'DELETE' });
                    if (response.ok) location.reload(); else alert('Could not delete preset.');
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
    label { display: grid; gap: 6px; color: #aebbb4; font-size: 12px; }
    input, textarea { width: 100%; padding: 9px; border: 1px solid #39443f; border-radius: 6px; background: #101513; color: #edf1ef; font: inherit; }
    textarea { min-height: 70px; }
    form button { align-self: end; }
    @media (max-width: 560px) { .page { width: min(100% - 24px, 1080px); padding-top: 28px; } .panel { padding: 16px; } h1 { font-size: 25px; } }
"#;
