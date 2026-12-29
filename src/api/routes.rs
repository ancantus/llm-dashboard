use axum::{Json, Router, response::Html, routing::get};
use leptos::{prelude::*, tachys::view::RenderHtml};

use crate::runtime::RuntimeStatus;

pub fn router() -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/health", get(health))
        .route("/api/status", get(status))
}

async fn index() -> Html<String> {
    let page = view! { <Dashboard/> };
    Html(page.to_html())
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
fn Dashboard() -> impl IntoView {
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
                            <button class="secondary" disabled>New preset</button>
                        </div>
                        <div class="empty-state">No presets yet.</div>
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
    @media (max-width: 560px) { .page { width: min(100% - 24px, 1080px); padding-top: 28px; } .panel { padding: 16px; } h1 { font-size: 25px; } }
"#;
