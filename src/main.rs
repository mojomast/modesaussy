use axum::{
    extract::Json,
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::{get, post},
    Router,
};
use modesa::{analyze_trip, sample_request, FmeaReport, TripAnalysisRequest};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let app = app();
    let port = std::env::var("PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(3000);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind Modesa web server");
    println!("Modesa listening on http://{addr}");
    axum::serve(listener, app).await.expect("serve Modesa");
}

pub fn app() -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/sample", get(sample))
        .route("/api/analyze", post(analyze))
}

async fn index() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn sample() -> Json<TripAnalysisRequest> {
    Json(sample_request())
}

async fn analyze(Json(payload): Json<TripAnalysisRequest>) -> impl IntoResponse {
    match validate_request(&payload) {
        Ok(()) => (StatusCode::OK, Json(analyze_trip(payload))).into_response(),
        Err(message) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": message })),
        )
            .into_response(),
    }
}

fn validate_request(payload: &TripAnalysisRequest) -> Result<(), String> {
    if payload.trip.title.trim().is_empty() {
        return Err("trip.title is required".to_string());
    }
    if payload.rows.is_empty() {
        return Err("at least one FMEA row is required".to_string());
    }
    for row in &payload.rows {
        if row.id.trim().is_empty() {
            return Err("each row requires an id".to_string());
        }
        if row.item_function.trim().is_empty() || row.failure_mode.trim().is_empty() {
            return Err(format!(
                "row '{}' requires item_function and failure_mode",
                row.id
            ));
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn _type_check_report(_: FmeaReport) {}

const DASHBOARD_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Modesa — Trip FMEA Readiness</title>
  <style>
    :root { color-scheme: light dark; --accent: #4665ff; --danger: #c62828; --warn: #b26a00; --ok: #2e7d32; }
    body { margin: 0; font-family: Inter, ui-sans-serif, system-ui, -apple-system, Segoe UI, sans-serif; background: #f5f7fb; color: #172033; }
    header { padding: 2rem clamp(1rem, 4vw, 4rem); background: linear-gradient(135deg, #263160, #4665ff); color: white; }
    main { padding: 1.5rem clamp(1rem, 4vw, 4rem); display: grid; gap: 1rem; }
    h1 { margin: 0 0 .35rem; font-size: clamp(2rem, 5vw, 4rem); }
    h2 { margin: 0 0 .75rem; }
    p { line-height: 1.55; }
    .grid { display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); }
    .card { background: white; border: 1px solid #dde3f0; border-radius: 18px; padding: 1rem; box-shadow: 0 10px 30px rgba(30,40,80,.08); }
    textarea { width: 100%; min-height: 24rem; font: 13px/1.45 ui-monospace, SFMono-Regular, Menlo, monospace; border: 1px solid #cbd5e1; border-radius: 12px; padding: .75rem; box-sizing: border-box; }
    button { border: 0; border-radius: 999px; padding: .8rem 1rem; margin: .25rem .25rem .25rem 0; background: var(--accent); color: white; font-weight: 700; cursor: pointer; }
    button.secondary { background: #24304f; }
    table { width: 100%; border-collapse: collapse; font-size: .92rem; }
    th, td { text-align: left; border-bottom: 1px solid #e5e7eb; padding: .55rem; vertical-align: top; }
    th { color: #4b5563; }
    .tier-critical { color: var(--danger); font-weight: 800; }
    .tier-high { color: var(--warn); font-weight: 800; }
    .tier-medium { color: #5b5fc7; font-weight: 700; }
    .pill { display: inline-block; border-radius: 999px; padding: .15rem .5rem; background: #eef2ff; margin: .1rem; }
    .timeline { display: grid; gap: .75rem; }
    .moment { border-left: 4px solid var(--accent); padding-left: .75rem; }
    .error { color: var(--danger); font-weight: 700; }
    @media (prefers-color-scheme: dark) { body { background: #101522; color: #eef2ff; } .card { background: #171d2d; border-color: #30384f; } textarea { background: #0f1421; color: #eef2ff; border-color: #3b455f; } th, td { border-color: #30384f; } th { color: #bac4db; } }
  </style>
</head>
<body>
  <header>
    <h1>Modesa</h1>
    <p>Turn travel packing into a lightweight Failure Mode and Effects Analysis: score severity, occurrence, and detection risk, then focus on the controls that prevent trip-disrupting failures.</p>
  </header>
  <main>
    <section class="grid">
      <div class="card">
        <h2>Trip FMEA JSON</h2>
        <p>Edit the sample rows or paste your own request. Detection is scored as risk of <em>not</em> catching the failure before consequence: 1 is easy to catch, 10 is very hard.</p>
        <button onclick="loadSample()">Load sample</button>
        <button class="secondary" onclick="analyze()">Analyze trip</button>
        <p id="status"></p>
        <textarea id="payload" spellcheck="false"></textarea>
      </div>
      <div class="card">
        <h2>Readiness summary</h2>
        <div id="summary">Load the sample and run analysis.</div>
      </div>
    </section>
    <section class="card">
      <h2>Prioritized FMEA table</h2>
      <div id="table"></div>
    </section>
    <section class="grid">
      <div class="card">
        <h2>Action cards</h2>
        <div id="actions"></div>
      </div>
      <div class="card">
        <h2>Verification timeline</h2>
        <div id="timeline" class="timeline"></div>
      </div>
      <div class="card">
        <h2>Post-trip learning</h2>
        <div id="learning"></div>
      </div>
    </section>
  </main>
<script>
const $ = (id) => document.getElementById(id);
async function loadSample() {
  const res = await fetch('/api/sample');
  const json = await res.json();
  $('payload').value = JSON.stringify(json, null, 2);
  $('status').textContent = 'Sample loaded.';
}
async function analyze() {
  $('status').textContent = 'Analyzing...';
  try {
    const payload = JSON.parse($('payload').value);
    const res = await fetch('/api/analyze', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(payload) });
    const report = await res.json();
    if (!res.ok) throw new Error(report.error || 'analysis failed');
    render(report);
    $('status').textContent = 'Analysis complete.';
  } catch (err) {
    $('status').innerHTML = '<span class="error">' + escapeHtml(err.message) + '</span>';
  }
}
function render(report) {
  $('summary').innerHTML = `<h3>${escapeHtml(report.trip.title)}</h3>
    <p>${escapeHtml(report.summary.message)}</p>
    <p><span class="pill">Rows: ${report.summary.row_count}</span><span class="pill">Critical: ${report.summary.critical_count}</span><span class="pill">High: ${report.summary.high_count}</span><span class="pill">Top RPN: ${report.summary.top_rpn}</span></p>`;
  $('table').innerHTML = `<table><thead><tr><th>Tier</th><th>RPN</th><th>Function</th><th>Failure</th><th>Effect</th><th>Scores</th></tr></thead><tbody>` +
    report.sorted_failures.map(row => `<tr><td class="tier-${row.priority_tier}">${row.priority_tier}</td><td>${row.rpn}</td><td>${escapeHtml(row.item_function)}<br><small>${escapeHtml(row.process_area)} · ${escapeHtml(row.bag_location)}</small></td><td>${escapeHtml(row.failure_mode)}<br><small>${escapeHtml(row.cause)}</small></td><td>${escapeHtml(row.downstream_effect)}</td><td>S${row.severity} O${row.occurrence} D${row.detection}</td></tr>`).join('') + '</tbody></table>';
  $('actions').innerHTML = report.action_cards.map(card => `<p><strong>${escapeHtml(card.action_type)}</strong> — ${escapeHtml(card.description)}<br><small>${escapeHtml(card.owner)} · ${escapeHtml(card.verification_moment)} · ${escapeHtml(card.residual_risk_note)}</small></p>`).join('');
  $('timeline').innerHTML = report.verification_timeline.map(group => `<div class="moment"><h3>${escapeHtml(group.moment)}</h3>${group.checkpoints.map(card => `<p>${escapeHtml(card.description)}</p>`).join('')}</div>`).join('');
  $('learning').innerHTML = report.post_trip_recommendations.map(rec => `<p>${escapeHtml(rec.recommendation)}</p>`).join('');
}
function escapeHtml(text) { return String(text).replace(/[&<>'"]/g, ch => ({'&':'&amp;','<':'&lt;','>':'&gt;',"'":'&#39;','"':'&quot;'}[ch])); }
loadSample().then(analyze);
</script>
</body>
</html>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn sample_route_returns_trip_json() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/api/sample")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn analyze_route_returns_report() {
        let payload = serde_json::to_vec(&sample_request()).unwrap();
        let response = app()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/analyze")
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
