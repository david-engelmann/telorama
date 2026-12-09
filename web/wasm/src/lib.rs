use serde::{Deserialize, Serialize};
use telorama_scene::{Finding, Panel, Scene, Theme};

const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_FRAMES: usize = 60;

#[derive(Deserialize)]
struct AnalyzeRequest {
    text: String,
    #[serde(default)]
    mode: Option<String>,
}

#[derive(Serialize)]
struct AnchorOut {
    rank: usize,
    panel: usize,
}

#[derive(Serialize)]
struct FrameOut {
    frame: usize,
    turns: usize,
    findings: Vec<Finding>,
    anchors: Vec<AnchorOut>,
    panels: Vec<String>,
    svg: String,
    svg_fnv1a64: String,
    svg_dark: String,
    svg_dark_fnv1a64: String,
}

#[derive(Serialize)]
struct AnalyzeResponse {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dialect: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    available_modes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    headline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_light: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_light_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_dark: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_dark_hash: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    anchors: Vec<AnchorOut>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    panels: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    frames: Vec<FrameOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total_frames: Option<usize>,
}

fn error_response(msg: impl Into<String>) -> String {
    serde_json::to_string(&AnalyzeResponse {
        ok: false,
        error: Some(msg.into()),
        kind: None,
        dialect: None,
        mode: None,
        available_modes: Vec::new(),
        title: None,
        headline: None,
        svg_light: None,
        svg_light_hash: None,
        svg_dark: None,
        svg_dark_hash: None,
        findings: Vec::new(),
        anchors: Vec::new(),
        panels: Vec::new(),
        frames: Vec::new(),
        total_frames: None,
    })
    .unwrap_or_else(|_| {
        "{\"ok\":false,\"error\":\"failed to serialize error response\"}".to_string()
    })
}

fn panel_type_names(scene: &Scene) -> Vec<String> {
    scene
        .panels
        .iter()
        .map(|panel| match panel {
            Panel::Waterfall { .. } => "waterfall",
            Panel::ServiceMap { .. } => "service_map",
            Panel::Heatmap { .. } => "heatmap",
            Panel::Sankey { .. } => "sankey",
            Panel::RedRow { .. } => "red_row",
            Panel::Stat { .. } => "stat",
            Panel::Flame { .. } => "flame",
            Panel::AgentRun { .. } => "agent_run",
            Panel::AgentState { .. } => "agent_state",
            Panel::TokenBurn { .. } => "token_burn",
        })
        .map(ToOwned::to_owned)
        .collect()
}

fn anchor_panel(scene: &Scene, finding: &Finding) -> Option<usize> {
    match finding.kind.as_str() {
        "errors" => scene.panels.iter().position(|panel| match panel {
            Panel::RedRow { service, .. } => service
                .as_deref()
                .is_none_or(|kept| kept == finding.subject),
            _ => false,
        }),
        "latency" => scene.panels.iter().position(|panel| match panel {
            Panel::Waterfall { data, .. } => {
                let exemplar_trace = finding.exemplars.get(1);
                scene
                    .data
                    .iter()
                    .find(|entry| &entry.id == data)
                    .and_then(|entry| entry.source.trace_id.as_ref())
                    .is_some_and(|trace| Some(trace) == exemplar_trace)
            }
            _ => false,
        }),
        "fanout" => scene
            .panels
            .iter()
            .position(|panel| matches!(panel, Panel::ServiceMap { .. } | Panel::Waterfall { .. })),
        "wait" | "thrash" => scene
            .panels
            .iter()
            .position(|panel| matches!(panel, Panel::AgentRun { .. })),
        "cost" | "cache" => scene
            .panels
            .iter()
            .position(|panel| matches!(panel, Panel::TokenBurn { .. } | Panel::AgentRun { .. })),
        _ => None,
    }
}

fn finding_anchors(scene: &Scene, findings: &[Finding]) -> Vec<AnchorOut> {
    findings
        .iter()
        .filter_map(|finding| {
            anchor_panel(scene, finding).map(|panel| AnchorOut {
                rank: finding.rank,
                panel,
            })
        })
        .collect()
}

fn with_theme(mut scene: Scene, theme: Theme) -> Scene {
    scene.theme = theme;
    scene
}

fn analyze_traces(text: &str, requested_mode: &str) -> Result<String, String> {
    let spans = telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?;
    let available_modes = vec![
        "incident".to_string(),
        "trace".to_string(),
        "map".to_string(),
        "sankey".to_string(),
        "heatmap".to_string(),
    ];

    let (resolved_mode, light_scene) = match requested_mode {
        "auto" => match telorama_scene::incident_scene_with_theme(
            &spans,
            None,
            "telorama-wasm",
            Theme::Light,
        ) {
            Ok(scene) => ("incident", scene),
            Err(_) => (
                "trace",
                telorama_scene::trace_scene(&spans, "telorama-wasm", Theme::Light)?,
            ),
        },
        "incident" => (
            "incident",
            telorama_scene::incident_scene_with_theme(&spans, None, "telorama-wasm", Theme::Light)?,
        ),
        "trace" => (
            "trace",
            telorama_scene::trace_scene(&spans, "telorama-wasm", Theme::Light)?,
        ),
        "map" => (
            "map",
            telorama_scene::service_map_scene(&spans, "telorama-wasm", Theme::Light)?,
        ),
        "sankey" => (
            "sankey",
            telorama_scene::sankey_scene(&spans, "telorama-wasm", Theme::Light)?,
        ),
        "heatmap" => (
            "heatmap",
            telorama_scene::heatmap_scene(&spans, "telorama-wasm", Theme::Light)?,
        ),
        other => {
            return Err(format!(
                "mode {other:?} does not apply to OTLP trace data (choose incident, trace, map, sankey, or heatmap)"
            ));
        }
    };

    let dark_scene = with_theme(light_scene.clone(), Theme::Dark);
    let findings = telorama_scene::investigate(&spans, None, light_scene.context.range.seconds());

    let light_data = telorama_svg::SceneData {
        spans: &spans,
        stacks: &[],
        agent_run: None,
        agent_state: &[],
        findings: &findings,
    };
    let dark_data = telorama_svg::SceneData {
        spans: &spans,
        stacks: &[],
        agent_run: None,
        agent_state: &[],
        findings: &findings,
    };

    let svg_light = telorama_svg::render_scene_with_data(&light_scene, &light_data)
        .map_err(|e| e.to_string())?;
    let svg_dark =
        telorama_svg::render_scene_with_data(&dark_scene, &dark_data).map_err(|e| e.to_string())?;
    let svg_light_hash = telorama_scene::content_hash(svg_light.as_bytes());
    let svg_dark_hash = telorama_scene::content_hash(svg_dark.as_bytes());

    let anchors = finding_anchors(&light_scene, &findings);
    let panels = panel_type_names(&light_scene);

    serde_json::to_string(&AnalyzeResponse {
        ok: true,
        error: None,
        kind: Some("otlp_traces".to_string()),
        dialect: None,
        mode: Some(resolved_mode.to_string()),
        available_modes,
        title: Some(light_scene.title),
        headline: Some(light_scene.headline),
        svg_light: Some(svg_light),
        svg_light_hash: Some(svg_light_hash),
        svg_dark: Some(svg_dark),
        svg_dark_hash: Some(svg_dark_hash),
        findings,
        anchors,
        panels,
        frames: Vec::new(),
        total_frames: None,
    })
    .map_err(|e| e.to_string())
}

fn analyze_session(
    run: telorama_scene::AgentRun,
    spans: Vec<telorama_scene::Span>,
    requested_mode: &str,
) -> Result<String, String> {
    let resolved_mode = match requested_mode {
        "auto" | "agent" => "agent",
        "token_burn" => "token_burn",
        other => {
            return Err(format!(
                "mode {other:?} does not apply to agent sessions (choose agent or token_burn)"
            ));
        }
    };
    let light_scene = if resolved_mode == "token_burn" {
        telorama_scene::token_burn_scene(&run, "telorama-wasm", Theme::Light)?
    } else {
        telorama_scene::agent_scene(&run, "telorama-wasm", Theme::Light)?
    };
    let dark_scene = with_theme(light_scene.clone(), Theme::Dark);
    let findings =
        telorama_scene::investigate(&spans, Some(&run), light_scene.context.range.seconds());

    let light_data = telorama_svg::SceneData {
        spans: &spans,
        stacks: &[],
        agent_run: Some(&run),
        agent_state: &[],
        findings: &findings,
    };
    let dark_data = telorama_svg::SceneData {
        spans: &spans,
        stacks: &[],
        agent_run: Some(&run),
        agent_state: &[],
        findings: &findings,
    };
    let svg_light = telorama_svg::render_scene_with_data(&light_scene, &light_data)
        .map_err(|e| e.to_string())?;
    let svg_dark =
        telorama_svg::render_scene_with_data(&dark_scene, &dark_data).map_err(|e| e.to_string())?;

    let (frames_out, total_frames) = if resolved_mode == "token_burn" {
        (Vec::new(), None)
    } else {
        let light_frames =
            telorama_scene::session_frames_with_theme(&run, "telorama-wasm", Theme::Light);
        let total = light_frames.len();
        let skip_leading = total.saturating_sub(MAX_FRAMES);

        let mut out = Vec::with_capacity(total.min(MAX_FRAMES));
        for frame in light_frames.into_iter().skip(skip_leading) {
            let dark_frame_scene = with_theme(frame.scene.clone(), Theme::Dark);
            let f_light_data = telorama_svg::SceneData {
                spans: &[],
                stacks: &[],
                agent_run: Some(&frame.run),
                agent_state: &[],
                findings: &frame.findings,
            };
            let f_dark_data = telorama_svg::SceneData {
                spans: &[],
                stacks: &[],
                agent_run: Some(&frame.run),
                agent_state: &[],
                findings: &frame.findings,
            };
            let f_svg = telorama_svg::render_scene_with_data(&frame.scene, &f_light_data)
                .map_err(|e| e.to_string())?;
            let f_svg_dark = telorama_svg::render_scene_with_data(&dark_frame_scene, &f_dark_data)
                .map_err(|e| e.to_string())?;
            let anchors = finding_anchors(&frame.scene, &frame.findings);
            let panels = panel_type_names(&frame.scene);
            out.push(FrameOut {
                frame: frame.index + 1,
                turns: frame.turns,
                findings: frame.findings,
                anchors,
                panels,
                svg_fnv1a64: telorama_scene::content_hash(f_svg.as_bytes()),
                svg_dark_fnv1a64: telorama_scene::content_hash(f_svg_dark.as_bytes()),
                svg: f_svg,
                svg_dark: f_svg_dark,
            });
        }
        (out, Some(total))
    };

    let anchors = finding_anchors(&light_scene, &findings);
    let panels = panel_type_names(&light_scene);
    let svg_light_hash = telorama_scene::content_hash(svg_light.as_bytes());
    let svg_dark_hash = telorama_scene::content_hash(svg_dark.as_bytes());

    serde_json::to_string(&AnalyzeResponse {
        ok: true,
        error: None,
        kind: Some("agent_session".to_string()),
        dialect: Some(run.dialect),
        mode: Some(resolved_mode.to_string()),
        available_modes: vec!["agent".to_string(), "token_burn".to_string()],
        title: Some(light_scene.title),
        headline: Some(light_scene.headline),
        svg_light: Some(svg_light),
        svg_light_hash: Some(svg_light_hash),
        svg_dark: Some(svg_dark),
        svg_dark_hash: Some(svg_dark_hash),
        findings,
        anchors,
        panels,
        frames: frames_out,
        total_frames,
    })
    .map_err(|e| e.to_string())
}

fn analyze_profile(text: &str, requested_mode: &str) -> Result<String, String> {
    if !matches!(requested_mode, "auto" | "profile") {
        return Err(format!(
            "mode {requested_mode:?} does not apply to folded CPU profiles"
        ));
    }
    let stacks = telorama_ingest::parse_folded_stacks(text).map_err(|e| e.to_string())?;
    let light_scene = telorama_scene::profile_scene(&stacks, "cpu", "telorama-wasm", Theme::Light)?;
    let dark_scene = with_theme(light_scene.clone(), Theme::Dark);
    let data = telorama_svg::SceneData {
        spans: &[],
        stacks: &stacks,
        agent_run: None,
        agent_state: &[],
        findings: &[],
    };
    let svg_light =
        telorama_svg::render_scene_with_data(&light_scene, &data).map_err(|e| e.to_string())?;
    let svg_dark =
        telorama_svg::render_scene_with_data(&dark_scene, &data).map_err(|e| e.to_string())?;
    let panels = panel_type_names(&light_scene);
    let svg_light_hash = telorama_scene::content_hash(svg_light.as_bytes());
    let svg_dark_hash = telorama_scene::content_hash(svg_dark.as_bytes());

    serde_json::to_string(&AnalyzeResponse {
        ok: true,
        error: None,
        kind: Some("profile".to_string()),
        dialect: None,
        mode: Some("profile".to_string()),
        available_modes: vec!["profile".to_string()],
        title: Some(light_scene.title),
        headline: Some(light_scene.headline),
        svg_light: Some(svg_light),
        svg_light_hash: Some(svg_light_hash),
        svg_dark: Some(svg_dark),
        svg_dark_hash: Some(svg_dark_hash),
        findings: Vec::new(),
        anchors: Vec::new(),
        panels,
        frames: Vec::new(),
        total_frames: None,
    })
    .map_err(|e| e.to_string())
}

/// Pure analyzer entrypoint accepting `{ "text": ..., "mode": ... }` JSON
/// and returning structured deterministic SVG + findings JSON.
pub fn analyze_json(input_json: &str) -> String {
    if input_json.len() > MAX_INPUT_BYTES {
        return error_response(format!(
            "Input exceeds the {} MiB browser sandbox budget.",
            MAX_INPUT_BYTES / (1024 * 1024)
        ));
    }
    let req: AnalyzeRequest = match serde_json::from_str(input_json) {
        Ok(req) => req,
        Err(err) => return error_response(format!("invalid sandbox request JSON: {err}")),
    };
    let text = req.text.trim();
    if text.is_empty() {
        return error_response("Drop a file or paste telemetry data to analyze.");
    }
    let mode = req.mode.as_deref().unwrap_or("auto");

    let result = if text.contains("\"resourceSpans\"") && !text.contains("\"resourceLogs\"") {
        let is_agent_spans = text.contains("openinference.span.kind")
            || text.contains("llm.model_name")
            || text.contains("gen_ai.");
        if is_agent_spans && matches!(mode, "auto" | "agent") {
            let spans = telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string());
            spans.and_then(|s| {
                telorama_ingest::parse_session_auto(None, Some(text), &s)
                    .map_err(|e| e.to_string())
                    .and_then(|run| analyze_session(run, s, mode))
            })
        } else {
            analyze_traces(text, mode)
        }
    } else if let Ok(dialect) = telorama_ingest::detect_session_dialect(Some(text), None) {
        let _ = dialect;
        telorama_ingest::parse_session_auto(Some(text), None, &[])
            .map_err(|e| e.to_string())
            .and_then(|run| analyze_session(run, Vec::new(), mode))
    } else if telorama_ingest::parse_folded_stacks(text).is_ok() {
        analyze_profile(text, mode)
    } else {
        Err(
            "Could not detect telemetry format. Drop or paste a Claude Code .jsonl, Codex rollout-*.jsonl, OTLP JSON trace/log export, GenAI/OpenInference spans, or folded CPU profile."
                .to_string(),
        )
    };

    match result {
        Ok(json) => json,
        Err(msg) => error_response(msg),
    }
}

/// Allocates `len` bytes inside WebAssembly linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let boxed = vec![0u8; len].into_boxed_slice();
    Box::into_raw(boxed) as *mut u8
}

/// Frees a buffer previously allocated by [`alloc`] or returned by [`analyze`].
///
/// # Safety
///
/// `ptr` must have been returned by [`alloc`] or [`analyze`] with exact slice
/// byte length `len` and must not be freed more than once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free_buf(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    let slice_ptr = std::ptr::slice_from_raw_parts_mut(ptr, len);
    unsafe {
        drop(Box::from_raw(slice_ptr));
    }
}

/// Reads UTF-8 request JSON at `(ptr, len)` and returns a packed `(out_ptr << 32) | out_len`
/// pointing to UTF-8 response JSON in linear memory.
///
/// # Safety
///
/// `(ptr, len)` must point to `len` initialized bytes in WebAssembly linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn analyze(ptr: *const u8, len: usize) -> u64 {
    let response = if ptr.is_null() || len == 0 {
        error_response("Empty input buffer.")
    } else {
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        match std::str::from_utf8(bytes) {
            Ok(input) => analyze_json(input),
            Err(err) => error_response(format!("Input is not valid UTF-8: {err}")),
        }
    };
    let boxed = response.into_bytes().into_boxed_slice();
    let out_len = boxed.len();
    let out_ptr = Box::into_raw(boxed) as *mut u8;
    ((out_ptr as usize as u64) << 32) | (out_len as u64)
}

#[cfg(test)]
mod tests {
    use super::analyze_json;
    use serde_json::{Value, json};

    #[test]
    fn analyzes_claude_and_codex_native_sessions_and_frames() {
        let claude = include_str!("../../../tests/fixtures/agents/claude-code-native.jsonl");
        let resp: Value =
            serde_json::from_str(&analyze_json(&json!({"text": claude}).to_string())).unwrap();
        assert_eq!(resp["ok"], true);
        assert_eq!(resp["kind"], "agent_session");
        assert_eq!(resp["dialect"], "claude_code_jsonl");
        assert!(resp["svg_light"].as_str().unwrap().contains("<svg "));
        assert!(resp["svg_dark"].as_str().unwrap().contains("<svg "));
        assert_eq!(resp["frames"].as_array().unwrap().len(), 2);
        assert!(!resp["findings"].as_array().unwrap().is_empty());

        let codex = include_str!("../../../tests/fixtures/agents/codex-rollout-native.jsonl");
        let resp2: Value =
            serde_json::from_str(&analyze_json(&json!({"text": codex}).to_string())).unwrap();
        assert_eq!(resp2["ok"], true);
        assert_eq!(resp2["dialect"], "codex_jsonl");

        let burn: Value = serde_json::from_str(&analyze_json(
            &json!({"text": claude, "mode": "token_burn"}).to_string(),
        ))
        .unwrap();
        assert_eq!(burn["ok"], true);
        assert_eq!(burn["mode"], "token_burn");
        assert_eq!(burn["panels"], json!(["token_burn"]));
        assert!(
            burn["svg_light"]
                .as_str()
                .unwrap()
                .contains("Cumulative USD")
        );
    }

    #[test]
    fn analyzes_otlp_traces_across_all_modes_and_cpu_profiles() {
        let traces = include_str!("../../../tests/fixtures/otel-demo-checkout.json");
        for mode in ["auto", "incident", "trace", "map", "sankey", "heatmap"] {
            let resp: Value = serde_json::from_str(&analyze_json(
                &json!({"text": traces, "mode": mode}).to_string(),
            ))
            .unwrap();
            assert_eq!(resp["ok"], true, "mode {mode} failed: {resp}");
            assert_eq!(resp["kind"], "otlp_traces");
            assert!(resp["svg_light"].as_str().unwrap().contains("<svg "));
            assert!(resp["svg_dark"].as_str().unwrap().contains("<svg "));
        }

        let cpu = include_str!("../../../tests/fixtures/profiles/checkout-cpu.txt");
        let prof: Value =
            serde_json::from_str(&analyze_json(&json!({"text": cpu}).to_string())).unwrap();
        assert_eq!(prof["ok"], true);
        assert_eq!(prof["kind"], "profile");
        assert!(prof["svg_light"].as_str().unwrap().contains("<svg "));
    }

    #[test]
    fn rejects_invalid_and_empty_inputs_cleanly() {
        let empty: Value =
            serde_json::from_str(&analyze_json(&json!({"text": "   "}).to_string())).unwrap();
        assert_eq!(empty["ok"], false);

        let garbage: Value = serde_json::from_str(&analyze_json(
            &json!({"text": "hello world not telemetry"}).to_string(),
        ))
        .unwrap();
        assert_eq!(garbage["ok"], false);
        assert!(
            garbage["error"]
                .as_str()
                .unwrap()
                .contains("Could not detect telemetry format")
        );
    }
}
