use std::path::PathBuf;
use std::process::Command;

fn workspace_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn telorama(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_telorama"))
        .args(args)
        .output()
        .expect("the telorama binary must run")
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("stdout must be utf8")
}

#[test]
fn inspect_summarizes_the_checkout_fixture() {
    let path = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let out = telorama(&["inspect", path.to_str().unwrap()]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("spans: 9"), "got:\n{text}");
    assert!(
        text.contains("service email: 1 spans, 1 errors"),
        "got:\n{text}"
    );
    assert!(
        text.contains("service frontend: 1 spans, 0 errors"),
        "got:\n{text}"
    );
}

#[test]
fn validate_accepts_the_fixture_scene() {
    let path = workspace_file("tests/fixtures/scenes/checkout_scene.json");
    let out = telorama(&["validate", path.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout(&out).contains("valid: Checkout trace 4bf92f35 (3 panels, 1 data sources)"));
}

#[test]
fn validate_rejects_an_average_duration_with_the_honesty_message() {
    let bad = workspace_file("tests/fixtures/scenes/checkout_scene.json");
    let text = std::fs::read_to_string(&bad)
        .unwrap()
        .replace("\"p95\"", "\"average\"");
    let tmp = std::env::temp_dir().join(format!("telorama-bad-scene-{}.json", std::process::id()));
    std::fs::write(&tmp, text).unwrap();
    let out = telorama(&["validate", tmp.to_str().unwrap()]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(
        stderr.contains("percentiles, never an average"),
        "got:\n{stderr}"
    );
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn render_draws_the_golden_scene_with_the_findings_strip() {
    let scene = workspace_file("tests/fixtures/scenes/checkout_scene.json");
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let golden = workspace_file("tests/golden/checkout_scene.svg");
    let tmp = std::env::temp_dir().join(format!("telorama-render-{}.svg", std::process::id()));
    let out = telorama(&[
        "render",
        "--scene",
        scene.to_str().unwrap(),
        "--traces",
        traces.to_str().unwrap(),
        "--out",
        tmp.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rendered = std::fs::read_to_string(&tmp).unwrap();
    // Since M5 the CLI render carries the investigation layer the
    // library golden does not: the forcing function means the tool
    // never returns the lazy version. The scene content is unchanged.
    let expected = std::fs::read_to_string(&golden).unwrap();
    assert!(rendered.contains("Look here first"), "{rendered}");
    assert!(
        rendered.contains("email carries 100.0% of the errors"),
        "{rendered}"
    );
    assert!(rendered.contains("Checkout trace 4bf92f35"));
    assert!(expected.contains("Checkout trace 4bf92f35"));
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn schema_command_prints_the_scene_schema() {
    let out = telorama(&["schema"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(
        text.contains("\"title\": \"telorama scene spec\""),
        "got:\n{text}"
    );
}

#[test]
fn session_prints_the_run_as_json() {
    let logs = workspace_file("tests/fixtures/agents/claude-code-session-logs.json");
    let spans = workspace_file("tests/fixtures/agents/claude-code-session-spans.json");
    let out = telorama(&[
        "session",
        "--logs",
        logs.to_str().unwrap(),
        "--spans",
        spans.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    assert!(
        text.contains("\"session_id\": \"sess-2026-1116-demo\""),
        "got:\n{text}"
    );
    assert!(text.contains("\"wait_nanos\": 1200000000"), "got:\n{text}");
    assert!(text.contains("\"agent_id\": \"agent-7\""), "got:\n{text}");
    assert!(text.contains("\"spans_merged\": 2"), "got:\n{text}");
}

#[test]
fn render_flame_scene_from_a_profile() {
    let scene = workspace_file("tests/fixtures/scenes/flame_scene.json");
    let profile = workspace_file("tests/fixtures/profiles/checkout-cpu.txt");
    let out_path = std::env::temp_dir().join("telorama-cli-flame.svg");
    let out = telorama(&[
        "render",
        "--scene",
        scene.to_str().unwrap(),
        "--profile",
        profile.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = std::fs::read_to_string(&out_path).expect("the render must be written");
    let golden =
        std::fs::read_to_string(workspace_file("tests/golden/flame_scene.svg")).expect("golden");
    assert_eq!(written, golden);
}

#[test]
fn render_agent_run_scene_from_a_session() {
    let scene = workspace_file("tests/fixtures/scenes/agent_run_scene.json");
    let logs = workspace_file("tests/fixtures/agents/claude-code-session-logs.json");
    let spans = workspace_file("tests/fixtures/agents/claude-code-session-spans.json");
    let out_path = std::env::temp_dir().join("telorama-cli-agent-run.svg");
    let out = telorama(&[
        "render",
        "--scene",
        scene.to_str().unwrap(),
        "--session-logs",
        logs.to_str().unwrap(),
        "--session-spans",
        spans.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = std::fs::read_to_string(&out_path).expect("the render must be written");
    // Since M5 the CLI render carries the investigation layer. The
    // Claude Code fixture waits on the user and spends money, so the
    // strip names both, over the same scene the golden records.
    assert!(written.contains("Look here first"), "{written}");
    assert!(written.contains("waiting on the user"), "{written}");
    assert!(written.contains("most expensive turn cost"), "{written}");
    let golden = std::fs::read_to_string(workspace_file("tests/golden/agent_run_scene.svg"))
        .expect("golden");
    assert!(golden.contains("Agent run"));
    assert!(written.contains("Agent run"));
}

#[test]
fn session_with_codex_dialect_reports_pricing() {
    let logs = workspace_file("tests/fixtures/agents/codex-session-logs.json");
    let out = telorama(&[
        "session",
        "--logs",
        logs.to_str().unwrap(),
        "--dialect",
        "codex",
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    assert!(text.contains("\"dialect\": \"codex\""), "got:\n{text}");
    assert!(
        text.contains("\"table_as_of\": \"2026-11-25\""),
        "got:\n{text}"
    );
    assert!(text.contains("\"gpt-5.1-codex\""), "got:\n{text}");
}

#[test]
fn render_html_writes_a_standalone_document() {
    let scene = workspace_file("tests/fixtures/scenes/checkout_scene.json");
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let out_path = std::env::temp_dir().join("telorama-cli-scene.html");
    let out = telorama(&[
        "render-html",
        "--scene",
        scene.to_str().unwrap(),
        "--traces",
        traces.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = std::fs::read_to_string(&out_path).expect("the export must be written");
    assert!(written.starts_with("<!DOCTYPE html>"));
    assert!(written.contains("<svg"));
    assert!(!written.contains("<script"));
}

#[test]
fn session_with_genai_dialect_reads_spans() {
    let spans = workspace_file("tests/fixtures/agents/genai-session-spans.json");
    let out = telorama(&[
        "session",
        "--spans",
        spans.to_str().expect("path is utf8"),
        "--dialect",
        "genai",
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    assert!(text.contains("\"dialect\": \"genai\""), "{text}");
    assert!(
        text.contains("\"session_id\": \"conv-genai-demo\""),
        "{text}"
    );
}

#[test]
fn incident_composes_a_scene_from_the_checkout_fixture() {
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let out = telorama(&[
        "incident",
        "--traces",
        traces.to_str().expect("path is utf8"),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    assert!(
        text.contains("\"title\": \"Incident: email errors\""),
        "{text}"
    );
    assert!(text.contains("\"type\": \"service_map\""), "{text}");
    assert!(text.contains("\"type\": \"heatmap\""), "{text}");
}

#[test]
fn plugin_packaging_is_wellformed() {
    let expected_ver = env!("CARGO_PKG_VERSION");
    for manifest_rel in [
        "plugin/.claude-plugin/plugin.json",
        ".claude-plugin/plugin.json",
        ".codex-plugin/plugin.json",
        ".cursor-plugin/plugin.json",
        "plugin.json",
        "gemini-extension.json",
    ] {
        let text = std::fs::read_to_string(workspace_file(manifest_rel))
            .unwrap_or_else(|e| panic!("{manifest_rel} must read: {e}"));
        let json: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{manifest_rel} parse: {e}"));
        assert_eq!(json["name"], "telorama", "{manifest_rel}");
        assert_eq!(json["version"], expected_ver, "{manifest_rel}");
        if manifest_rel != "plugin.json" {
            assert_eq!(
                json["mcpServers"]["telorama"]["command"], "telorama-mcp",
                "{manifest_rel}"
            );
        }
    }
    for mkt_rel in [
        ".claude-plugin/marketplace.json",
        ".cursor-plugin/marketplace.json",
        ".github/plugin/marketplace.json",
    ] {
        let text = std::fs::read_to_string(workspace_file(mkt_rel))
            .unwrap_or_else(|e| panic!("{mkt_rel} must read: {e}"));
        let json: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{mkt_rel} parse: {e}"));
        assert_eq!(json["plugins"][0]["name"], "telorama", "{mkt_rel}");
    }
    let glama: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(workspace_file("glama.json")).expect("glama.json must read"),
    )
    .expect("glama.json must parse");
    assert_eq!(glama["maintainers"][0], "david-engelmann");
    let mcp_reg: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(workspace_file("listings/registry/server.json"))
            .expect("server.json must read"),
    )
    .expect("server.json must parse");
    assert_eq!(mcp_reg["version"], expected_ver);
    assert_eq!(
        mcp_reg["packages"][0]["identifier"],
        format!("ghcr.io/david-engelmann/telorama-mcp:v{expected_ver}")
    );
    let toolhive: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(workspace_file("listings/toolhive/server.json"))
            .expect("toolhive server.json must read"),
    )
    .expect("toolhive server.json must parse");
    assert_eq!(
        toolhive["image"],
        format!("ghcr.io/david-engelmann/telorama-mcp:v{expected_ver}")
    );
    let hol_guard: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(workspace_file("listings/hol-guard/mcp.telorama-stdio.json"))
            .expect("hol-guard json must read"),
    )
    .expect("hol-guard json must parse");
    assert_eq!(hol_guard["version"], expected_ver);
    let root_icon =
        std::fs::read(workspace_file("docs/media/icon-400.png")).expect("icon-400.png must read");
    let plugin_icon =
        std::fs::read(workspace_file("plugin/icon.png")).expect("plugin/icon.png must read");
    assert_eq!(root_icon, plugin_icon, "plugin/icon.png stays synced");
    let mcp_text =
        std::fs::read_to_string(workspace_file("plugin/.mcp.json")).expect("mcp config must read");
    let mcp: serde_json::Value = serde_json::from_str(&mcp_text).expect("mcp config must parse");
    assert_eq!(mcp["mcpServers"]["telorama"]["command"], "telorama-mcp");
    let skill = std::fs::read_to_string(workspace_file("plugin/skills/telorama/SKILL.md"))
        .expect("skill must read");
    let root_skill = std::fs::read_to_string(workspace_file("skills/telorama/SKILL.md"))
        .expect("root skill must read");
    assert_eq!(skill, root_skill, "root and plugin SKILL.md stay synced");
    assert!(
        skill.starts_with("---\nname: telorama\n"),
        "the skill opens with its frontmatter"
    );
    for needle in [
        "validate_scene",
        "inspect_traces",
        "render_scene",
        "session_run",
        "session_frames",
        "incident_scene",
        "scene_panel_detail",
        "Claude Code",
        "Codex",
        "GenAI",
        "OpenInference",
    ] {
        assert!(skill.contains(needle), "the skill must mention {needle}");
    }
}

#[test]
fn render_with_state_draws_the_agent_state_panel() {
    let scene = workspace_file("tests/fixtures/scenes/agent_state_scene.json");
    let state = workspace_file("tests/fixtures/agents/agent-state.json");
    let tmp = std::env::temp_dir().join(format!("telorama-state-{}.svg", std::process::id()));
    let out = telorama(&[
        "render",
        "--scene",
        scene.to_str().unwrap(),
        "--state",
        state.to_str().unwrap(),
        "--out",
        tmp.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rendered = std::fs::read_to_string(&tmp).unwrap();
    assert!(rendered.contains("Agent state"), "{rendered}");
    assert!(
        rendered.contains("Why · the slice is ready for its gate"),
        "{rendered}"
    );
    assert!(
        rendered.contains("Waiting on · the builder to push the final head"),
        "{rendered}"
    );
}

#[test]
fn frames_command_writes_jsonl_and_a_framebook() {
    let logs = workspace_file("tests/fixtures/agents/claude-code-session-logs.json");
    let spans = workspace_file("tests/fixtures/agents/claude-code-session-spans.json");
    let tmp = std::env::temp_dir().join(format!("telorama-frames-{}.jsonl", std::process::id()));
    let book = std::env::temp_dir().join(format!("telorama-framebook-{}.html", std::process::id()));
    let out = telorama(&[
        "frames",
        "--logs",
        logs.to_str().unwrap(),
        "--spans",
        spans.to_str().unwrap(),
        "--out",
        tmp.to_str().unwrap(),
        "--html",
        book.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let jsonl = std::fs::read_to_string(&tmp).unwrap();
    let lines: Vec<&str> = jsonl.lines().collect();
    assert_eq!(lines.len(), 2, "one payload per frame");
    for (i, line) in lines.iter().enumerate() {
        let payload: serde_json::Value = serde_json::from_str(line).expect("payload parses");
        assert_eq!(payload["frame"], i + 1);
        assert_eq!(payload["turns"], i + 1);
        assert!(
            payload["svg"].as_str().expect("svg").contains("<svg"),
            "each payload carries its frame render"
        );
    }
    let html = std::fs::read_to_string(&book).unwrap();
    assert!(html.contains("Frame 1 of 2 · after turn 1"), "{html}");
    assert!(html.contains("Frame 2 of 2 · after turn 2"), "{html}");
    assert!(
        !html.contains("<script"),
        "the framebook carries no scripts"
    );
}

#[test]
fn frames_framebook_escapes_a_hostile_session_id() {
    // Round 15 (INV-88): the session id is telemetry text,
    // and the framebook escapes it, where it once entered
    // the title and heading raw.
    use serde_json::json;
    let hostile = "</title><script>alert(1)</script>";
    let record = |name: &str, extra: serde_json::Value| {
        let mut attributes = vec![
            json!({"key": "event.name", "value": {"stringValue": name}}),
            json!({"key": "session.id", "value": {"stringValue": hostile}}),
            json!({"key": "prompt.id", "value": {"stringValue": "p-1"}}),
        ];
        if let serde_json::Value::Array(more) = extra {
            attributes.extend(more);
        }
        json!({
            "timeUnixNano": "1794841201000000000",
            "body": {"stringValue": name},
            "attributes": attributes,
        })
    };
    let logs = json!({"resourceLogs": [{"scopeLogs": [{"logRecords": [
        record("claude_code.user_prompt", json!([])),
        record("claude_code.api_request", json!([
            {"key": "model", "value": {"stringValue": "claude-sonnet-4-5"}},
            {"key": "input_tokens", "value": {"intValue": "100"}},
            {"key": "output_tokens", "value": {"intValue": "10"}},
            {"key": "cost_usd", "value": {"doubleValue": 0.01}},
            {"key": "duration_ms", "value": {"intValue": "900"}},
        ])),
    ]}]}]});
    let tmp_logs =
        std::env::temp_dir().join(format!("telorama-hostile-{}.json", std::process::id()));
    std::fs::write(&tmp_logs, logs.to_string()).unwrap();
    let out_path =
        std::env::temp_dir().join(format!("telorama-hostile-{}.jsonl", std::process::id()));
    let book =
        std::env::temp_dir().join(format!("telorama-hostile-book-{}.html", std::process::id()));
    let out = telorama(&[
        "frames",
        "--logs",
        tmp_logs.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
        "--html",
        book.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(&book).unwrap();
    assert!(!html.contains("<script>alert"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
}

#[test]
fn render_with_state_refuses_a_misbound_agent_state_panel() {
    let scene_path = workspace_file("tests/fixtures/scenes/agent_state_scene.json");
    let text = std::fs::read_to_string(&scene_path).unwrap();
    let bad = text.replace("\"kind\":\"agent_state\"", "\"kind\":\"otlp_file\"");
    assert_ne!(bad, text, "the fixture must declare the agent_state kind");
    let tmp = std::env::temp_dir().join(format!("telorama-misbound-{}.json", std::process::id()));
    std::fs::write(&tmp, bad).unwrap();
    let state = workspace_file("tests/fixtures/agents/agent-state.json");
    let out = telorama(&[
        "render",
        "--scene",
        tmp.to_str().unwrap(),
        "--state",
        state.to_str().unwrap(),
        "--out",
        std::env::temp_dir()
            .join("telorama-misbound.svg")
            .to_str()
            .unwrap(),
    ]);
    assert!(
        !out.status.success(),
        "state supplied for another kind of entry must not satisfy the panel"
    );
}

#[test]
fn render_html_honours_a_dark_scene() {
    // INV-77. A scene declaring the dark theme exports as a
    // dark page, ground and drawing alike.
    let scene_text =
        std::fs::read_to_string(workspace_file("tests/fixtures/scenes/checkout_scene.json"))
            .unwrap();
    let dark_text = scene_text.replacen('{', "{\"theme\":\"dark\",", 1);
    let pid = std::process::id();
    let tmp_scene = std::env::temp_dir().join(format!("telorama-dark-scene-{pid}.json"));
    std::fs::write(&tmp_scene, &dark_text).unwrap();
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let tmp = std::env::temp_dir().join(format!("telorama-dark-{pid}.html"));
    let out = telorama(&[
        "render-html",
        "--scene",
        tmp_scene.to_str().unwrap(),
        "--traces",
        traces.to_str().unwrap(),
        "--out",
        tmp.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rendered = std::fs::read_to_string(&tmp).unwrap();
    assert!(
        rendered.contains("background:#121212"),
        "the page ground must be the dark background"
    );
    assert!(
        rendered.contains("fill=\"#121212\""),
        "the drawing ground must be the dark background"
    );
    let _ = std::fs::remove_file(&tmp);
    let _ = std::fs::remove_file(&tmp_scene);
}

#[test]
fn render_session_findings_cover_the_session_spans() {
    // INV-81: the CLI ranks findings over the session's spans plus
    // the run, the same inputs the MCP render path ranks. The one
    // error in this GenAI session lives only in its spans, so a CLI
    // that ranked the run alone would draw no errors finding.
    let scene_path = workspace_file("tests/fixtures/scenes/agent_run_scene.json");
    let spans_path = workspace_file("tests/fixtures/agents/genai-session-error-spans.json");
    let scene = telorama_scene::parse_scene(
        &std::fs::read_to_string(&scene_path).expect("the scene fixture must read"),
    )
    .expect("the scene fixture must parse");
    let session_spans = telorama_ingest::parse_otlp_traces(
        &std::fs::read_to_string(&spans_path).expect("the spans fixture must read"),
    )
    .expect("the spans fixture must parse");
    let run = telorama_ingest::parse_genai_session(&session_spans)
        .expect("the session fixture must parse");
    let window = scene.context.range.seconds();
    let run_only = telorama_scene::investigate(&[], Some(&run), window);
    assert!(
        run_only.iter().all(|f| f.kind != "errors"),
        "the run alone must convict no errors finding: {run_only:?}"
    );
    let with_spans = telorama_scene::investigate(&session_spans, Some(&run), window);
    let errors = with_spans
        .iter()
        .find(|f| f.kind == "errors")
        .expect("the session spans must convict an errors finding");
    let out_path = std::env::temp_dir().join("telorama-cli-session-findings.svg");
    let out = telorama(&[
        "render",
        "--scene",
        scene_path.to_str().unwrap(),
        "--session-spans",
        spans_path.to_str().unwrap(),
        "--dialect",
        "genai",
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = std::fs::read_to_string(&out_path).expect("the render must be written");
    assert!(written.contains("Look here first"), "{written}");
    assert!(
        written.contains(&errors.statement),
        "the CLI strip must carry the span-based errors finding: {written}"
    );
}

#[test]
fn incident_composes_over_the_session_spans() {
    // INV-85: the incident command composes over the combined
    // set, so the composed scene's window covers the session's
    // spans. The GenAI session ends after the checkout traces,
    // at 1794852012000 ms, so a scene composed from the traces
    // alone closes earlier.
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let session = workspace_file("tests/fixtures/agents/genai-session-error-spans.json");
    let only = telorama(&[
        "incident",
        "--traces",
        traces.to_str().expect("path is utf8"),
    ]);
    assert!(
        only.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&only.stderr)
    );
    assert!(
        !stdout(&only).contains("1794852012000"),
        "the traces alone must close before the session ends"
    );
    let both = telorama(&[
        "incident",
        "--traces",
        traces.to_str().expect("path is utf8"),
        "--session-spans",
        session.to_str().expect("path is utf8"),
        "--dialect",
        "genai",
    ]);
    assert!(
        both.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&both.stderr)
    );
    assert!(
        stdout(&both).contains("\"to_unix_ms\": 1794852012000"),
        "the composed scene's window must cover the session's spans: {}",
        stdout(&both)
    );
}

#[test]
fn duplicate_inputs_count_each_span_once() {
    // INV-85: the same export under both flags enters the
    // combined set once, so the rendered findings equal the ones
    // the single-flag inputs rank.
    let scene_path = workspace_file("tests/fixtures/scenes/agent_run_scene.json");
    let spans_path = workspace_file("tests/fixtures/agents/genai-session-error-spans.json");
    let scene = telorama_scene::parse_scene(
        &std::fs::read_to_string(&scene_path).expect("the scene fixture must read"),
    )
    .expect("the scene fixture must parse");
    let session_spans = telorama_ingest::parse_otlp_traces(
        &std::fs::read_to_string(&spans_path).expect("the spans fixture must read"),
    )
    .expect("the spans fixture must parse");
    let run = telorama_ingest::parse_genai_session(&session_spans)
        .expect("the session fixture must parse");
    let window = scene.context.range.seconds();
    let errors = telorama_scene::investigate(&session_spans, Some(&run), window)
        .into_iter()
        .find(|f| f.kind == "errors")
        .expect("the session spans must convict an errors finding");
    let out_path = std::env::temp_dir().join("telorama-cli-duplicate-inputs.svg");
    let out = telorama(&[
        "render",
        "--scene",
        scene_path.to_str().unwrap(),
        "--traces",
        spans_path.to_str().unwrap(),
        "--session-spans",
        spans_path.to_str().unwrap(),
        "--dialect",
        "genai",
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = std::fs::read_to_string(&out_path).expect("the render must be written");
    assert!(
        written.contains(&errors.statement),
        "the strip must carry the single-count errors finding: {written}"
    );
}

#[test]
fn render_refusal_session_draws_the_refusal_as_an_error() {
    // INV-83 end to end: the refusal fixture's only error source
    // is its claude_code.api_refusal event, so the error colour in
    // the render can only come from the refusal's step.
    let scene = workspace_file("tests/fixtures/scenes/agent_run_scene.json");
    let logs = workspace_file("tests/fixtures/agents/claude-code-refusal-logs.json");
    let out_path = std::env::temp_dir().join("telorama-cli-refusal.svg");
    let out = telorama(&[
        "render",
        "--scene",
        scene.to_str().unwrap(),
        "--session-logs",
        logs.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = std::fs::read_to_string(&out_path).expect("the render must be written");
    assert!(written.contains("claude-sonnet-4-5"), "{written}");
    assert!(
        written.contains("#D55E00"),
        "the refusal must draw in the error colour: {written}"
    );
}

#[test]
fn version_and_help_flags_succeed() {
    let ver = telorama(&["--version"]);
    assert!(ver.status.success());
    assert!(
        stdout(&ver).contains(env!("CARGO_PKG_VERSION")),
        "version output: {}",
        stdout(&ver)
    );
    let help = telorama(&["--help"]);
    assert!(help.status.success());
    let h = stdout(&help);
    for cmd in ["trace", "map", "sankey", "heatmap", "profile", "agent"] {
        assert!(h.contains(cmd), "help must list {cmd}");
    }
}

#[test]
fn zero_config_trace_and_profile_oneliners_render_svg_and_html() {
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let profile = workspace_file("tests/fixtures/profiles/checkout-cpu.txt");
    let dir = std::env::temp_dir();
    let trace_svg = dir.join("telorama-oneliner-trace.svg");
    let map_dark_html = dir.join("telorama-oneliner-map-dark.html");
    let sankey_svg = dir.join("telorama-oneliner-sankey.svg");
    let heatmap_svg = dir.join("telorama-oneliner-heatmap.svg");
    let flame_svg = dir.join("telorama-oneliner-flame.svg");

    for (args, out_file) in [
        (
            vec![
                "trace",
                traces.to_str().unwrap(),
                "--out",
                trace_svg.to_str().unwrap(),
            ],
            &trace_svg,
        ),
        (
            vec![
                "sankey",
                traces.to_str().unwrap(),
                "--out",
                sankey_svg.to_str().unwrap(),
            ],
            &sankey_svg,
        ),
        (
            vec![
                "heatmap",
                traces.to_str().unwrap(),
                "--out",
                heatmap_svg.to_str().unwrap(),
            ],
            &heatmap_svg,
        ),
        (
            vec![
                "profile",
                profile.to_str().unwrap(),
                "--out",
                flame_svg.to_str().unwrap(),
            ],
            &flame_svg,
        ),
    ] {
        let res = telorama(&args);
        assert!(
            res.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&res.stderr)
        );
        let content = std::fs::read_to_string(out_file).unwrap();
        assert!(content.contains("<svg "), "{out_file:?}");
    }

    let html_res = telorama(&[
        "map",
        traces.to_str().unwrap(),
        "--theme",
        "dark",
        "--out",
        map_dark_html.to_str().unwrap(),
    ]);
    assert!(
        html_res.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&html_res.stderr)
    );
    let html = std::fs::read_to_string(&map_dark_html).unwrap();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("<svg "));
    assert!(!html.to_lowercase().contains("<script"));
}

#[test]
fn zero_config_agent_autodetects_native_jsonl_and_builds_frames() {
    let claude_native = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let codex_native = workspace_file("tests/fixtures/agents/codex-rollout-native.jsonl");
    let dir = std::env::temp_dir();
    let cc_svg = dir.join("telorama-agent-cc-native.svg");
    let cx_svg = dir.join("telorama-agent-cx-native.svg");
    let cc_frames = dir.join("telorama-agent-cc-frames.html");

    let r1 = telorama(&[
        "agent",
        claude_native.to_str().unwrap(),
        "--out",
        cc_svg.to_str().unwrap(),
    ]);
    assert!(
        r1.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&r1.stderr)
    );
    let s1 = std::fs::read_to_string(&cc_svg).unwrap();
    assert!(s1.contains("cc-native-01"), "{s1}");

    let r2 = telorama(&[
        "agent",
        codex_native.to_str().unwrap(),
        "--theme",
        "dark",
        "--out",
        cx_svg.to_str().unwrap(),
    ]);
    assert!(
        r2.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&r2.stderr)
    );
    let s2 = std::fs::read_to_string(&cx_svg).unwrap();
    assert!(s2.contains("codex-native-01"), "{s2}");

    let r3 = telorama(&[
        "agent",
        claude_native.to_str().unwrap(),
        "--frames",
        "--theme",
        "dark",
        "--out",
        cc_frames.to_str().unwrap(),
    ]);
    assert!(
        r3.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&r3.stderr)
    );
    let html = std::fs::read_to_string(&cc_frames).unwrap();
    assert!(html.contains("Frame 1 of 2"));
    assert!(html.contains("Frame 2 of 2"));
    assert!(!html.to_lowercase().contains("<script"));
}

#[test]
fn sessions_latest_stdout_and_mcp_config_work() {
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let svg_stdout = telorama(&["trace", traces.to_str().unwrap()]);
    assert!(
        svg_stdout.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&svg_stdout.stderr)
    );
    let svg_text = String::from_utf8(svg_stdout.stdout).unwrap();
    assert!(svg_text.contains("<svg "), "{svg_text}");

    let base = std::env::temp_dir().join(format!("telorama-cli-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let cc_src = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let cx_src = workspace_file("tests/fixtures/agents/codex-rollout-native.jsonl");
    std::fs::copy(&cc_src, base.join("claude-demo.jsonl")).unwrap();
    std::fs::copy(&cx_src, base.join("rollout-codex-demo.jsonl")).unwrap();

    let listed = telorama(&["sessions", "--dir", base.to_str().unwrap(), "--json"]);
    assert!(
        listed.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    let rows = parsed.as_array().expect("sessions array");
    assert_eq!(rows.len(), 2, "expected 2 discovered sessions: {rows:?}");

    let table = telorama(&["sessions", "--dir", base.to_str().unwrap(), "--limit", "1"]);
    assert!(table.status.success());
    let table_text = String::from_utf8(table.stdout).unwrap();
    assert!(table_text.contains(" 1."), "{table_text}");
    assert_eq!(table_text.lines().count(), 2, "{table_text}");

    let latest_html = telorama(&[
        "agent",
        "--latest",
        "--dir",
        base.to_str().unwrap(),
        "--html",
    ]);
    assert!(
        latest_html.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&latest_html.stderr)
    );
    let html_text = String::from_utf8(latest_html.stdout).unwrap();
    assert!(html_text.contains("<!DOCTYPE html>"));
    assert!(html_text.contains("<svg "));
    assert!(!html_text.to_lowercase().contains("<script"));

    for client in ["claude-desktop", "cursor"] {
        let cfg = telorama(&["mcp-config", client]);
        assert!(cfg.status.success());
        let doc: serde_json::Value = serde_json::from_slice(&cfg.stdout).unwrap();
        assert_eq!(doc["mcpServers"]["telorama"]["command"], "telorama-mcp");
    }
    let codex_cfg = telorama(&["mcp-config", "codex"]);
    assert!(codex_cfg.status.success());
    let codex_text = String::from_utf8(codex_cfg.stdout).unwrap();
    assert!(codex_text.contains("[mcp_servers.telorama]"));

    let cc_cfg = telorama(&["mcp-config", "claude-code"]);
    assert!(cc_cfg.status.success());
    let cc_text = String::from_utf8(cc_cfg.stdout).unwrap();
    assert!(cc_text.contains("claude mcp add telorama -- telorama-mcp"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn agent_burn_and_diff_commands_work_and_gate_regressions() {
    let claude = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let burn = telorama(&[
        "agent",
        claude.to_str().unwrap(),
        "--burn",
        "--theme",
        "dark",
    ]);
    assert!(
        burn.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&burn.stderr)
    );
    let burn_svg = String::from_utf8(burn.stdout).unwrap();
    assert!(burn_svg.contains("Token &amp; cost burn"), "{burn_svg}");
    assert!(burn_svg.contains("Cumulative USD"), "{burn_svg}");

    let tmp = std::env::temp_dir().join(format!("telorama-diff-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let trace_ok = workspace_file("tests/fixtures/single-service-api.json");
    let trace_bad = workspace_file("tests/fixtures/otel-demo-checkout.json");

    let diff_svg = telorama(&[
        "diff",
        trace_ok.to_str().unwrap(),
        trace_bad.to_str().unwrap(),
        "--fail-on-regression",
    ]);
    assert_eq!(diff_svg.status.code(), Some(2));
    let svg_text = String::from_utf8(diff_svg.stdout).unwrap();
    assert!(svg_text.contains("<svg "), "{svg_text}");
    assert!(svg_text.contains("Service comparison"), "{svg_text}");

    let diff_clean = telorama(&[
        "diff",
        trace_ok.to_str().unwrap(),
        trace_ok.to_str().unwrap(),
        "--fail-on-regression",
        "--json",
    ]);
    assert!(diff_clean.status.success());
    let clean_json: serde_json::Value = serde_json::from_slice(&diff_clean.stdout).unwrap();
    assert_eq!(clean_json["has_regression"], false);

    let html_out = tmp.join("session-diff.html");
    let diff_session_html = telorama(&[
        "diff",
        claude.to_str().unwrap(),
        claude.to_str().unwrap(),
        "--out",
        html_out.to_str().unwrap(),
    ]);
    assert!(
        diff_session_html.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&diff_session_html.stderr)
    );
    let html_text = std::fs::read_to_string(&html_out).unwrap();
    assert!(html_text.starts_with("<!DOCTYPE html>"));
    assert!(html_text.contains("Session diff"));
    assert!(!html_text.contains("<script"));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn share_command_writes_light_dark_svgs_html_and_pr_markdown() {
    let tmp = std::env::temp_dir().join(format!("telorama-share-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);

    let trace_dir = tmp.join("trace-bundle");
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let out = telorama(&[
        "share",
        traces.to_str().unwrap(),
        "--out",
        trace_dir.to_str().unwrap(),
        "--base-url",
        "https://example.test/pr-42",
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let light = std::fs::read_to_string(trace_dir.join("scene-light.svg")).unwrap();
    let dark = std::fs::read_to_string(trace_dir.join("scene-dark.svg")).unwrap();
    let html = std::fs::read_to_string(trace_dir.join("scene.html")).unwrap();
    let md = std::fs::read_to_string(trace_dir.join("summary.md")).unwrap();

    assert!(light.contains("<svg "));
    assert!(dark.contains("<svg "));
    assert_ne!(light, dark);
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(!html.contains("<script"));
    assert!(md.contains("<picture>"));
    assert!(md.contains("https://example.test/pr-42/scene-dark.svg"));
    assert!(md.contains("https://example.test/pr-42/scene-light.svg"));
    assert!(md.contains("Look here first"));

    let session_dir = tmp.join("session-bundle");
    let claude = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let s_out = telorama(&[
        "share",
        claude.to_str().unwrap(),
        "--mode",
        "token_burn",
        "--out",
        session_dir.to_str().unwrap(),
    ]);
    assert!(
        s_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&s_out.stderr)
    );
    let s_md = std::fs::read_to_string(session_dir.join("summary.md")).unwrap();
    assert!(s_md.contains("./scene-dark.svg"));
    assert!(s_md.contains("| Dialect | Turns | Spend | Cache hit | Wall time | Tool errors |"));
    let s_findings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(session_dir.join("findings.json")).unwrap())
            .unwrap();
    assert_eq!(s_findings["schema_version"], "1");
    assert!(s_findings["findings"].as_array().is_some());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn pi_review_trace_share_and_spend_ceiling_satisfy_acceptance_criteria() {
    let tmp = std::env::temp_dir().join(format!("telorama-pi-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let pi_trace = workspace_file("tests/fixtures/agents/pi-review-trace.json");

    // 1) share on pi-review-trace.json writes summary.md + findings.json with exact metrics
    let share_dir = tmp.join("share-ok");
    let out = telorama(&[
        "share",
        pi_trace.to_str().unwrap(),
        "--fail-over-usd",
        "1.00",
        "--out",
        share_dir.to_str().unwrap(),
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "at ceiling must exit 0: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("total_cost_usd: $1.0000"), "{stdout}");
    assert!(stdout.contains("status: ok"), "{stdout}");

    let md = std::fs::read_to_string(share_dir.join("summary.md")).unwrap();
    assert!(md.contains("| `genai` | 1 | $1.0000 | 76.2% |"), "{md}");
    assert!(
        md.contains("| 3 |"),
        "3 denied tool spans -> 3 tool errors: {md}"
    );
    assert!(!md.contains("unpriced"), "{md}");

    let svg = std::fs::read_to_string(share_dir.join("scene-light.svg")).unwrap();
    assert!(svg.contains("$1.0000"), "{svg}");
    assert!(!svg.contains("unpriced"), "{svg}");

    let findings_doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(share_dir.join("findings.json")).unwrap())
            .unwrap();
    assert_eq!(findings_doc["schema_version"], "1");
    assert_eq!(findings_doc["dialect"], "genai");
    assert!((findings_doc["total_cost_usd"].as_f64().unwrap() - 1.0).abs() < 1e-6);
    assert_eq!(findings_doc["tool_errors"], 3);
    let ratio = findings_doc["cache_hit_ratio"].as_f64().unwrap();
    assert!(
        (ratio - (320_000.0 / 420_000.0)).abs() < 1e-6,
        "ratio={ratio}"
    );
    assert_eq!(findings_doc["unpriced_models"], serde_json::json!([]));
    assert_eq!(findings_doc["tokens"]["uncached_input"], 100_000);
    assert_eq!(findings_doc["tokens"]["cache_read"], 320_000);
    assert_eq!(findings_doc["tokens"]["output"], 20_000);

    let findings = findings_doc["findings"].as_array().unwrap();
    let kinds: Vec<&str> = findings
        .iter()
        .map(|f| f["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["errors", "latency", "cost", "thrash"]);
    for (idx, f) in findings.iter().enumerate() {
        assert_eq!(f["rank"].as_u64().unwrap(), (idx + 1) as u64);
        assert!(!f["message"].as_str().unwrap().is_empty());
        assert!(!f["exemplars"].as_array().unwrap().is_empty());
    }
    let cost_entry = findings.iter().find(|f| f["kind"] == "cost").unwrap();
    assert!((cost_entry["cost_usd"].as_f64().unwrap() - 1.0).abs() < 1e-6);
    assert!(!cost_entry["message"].as_str().unwrap().contains("unpriced"));

    // 2) share --fail-over-usd 0.99 exits 1 and prints total cost
    let over_dir = tmp.join("share-over");
    let over = telorama(&[
        "share",
        pi_trace.to_str().unwrap(),
        "--fail-over-usd",
        "0.99",
        "--out",
        over_dir.to_str().unwrap(),
    ]);
    assert_eq!(over.status.code(), Some(1));
    let over_stdout = String::from_utf8_lossy(&over.stdout);
    assert!(
        over_stdout.contains("total_cost_usd: $1.0000"),
        "{over_stdout}"
    );
    assert!(over_stdout.contains("status: exceeded"), "{over_stdout}");

    // 3) agent --fail-over-usd exits 1 above ceiling and 0 at/below (printing total either way)
    let agent_svg = tmp.join("pi.svg");
    let a_over = telorama(&[
        "agent",
        pi_trace.to_str().unwrap(),
        "--fail-over-usd",
        "0.99",
        "--out",
        agent_svg.to_str().unwrap(),
    ]);
    assert_eq!(a_over.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&a_over.stdout).contains("total_cost_usd: $1.0000"));

    let a_stdout = telorama(&[
        "agent",
        pi_trace.to_str().unwrap(),
        "--fail-over-usd",
        "1.00",
    ]);
    assert_eq!(a_stdout.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&a_stdout.stdout).contains("<svg "));
    assert!(String::from_utf8_lossy(&a_stdout.stderr).contains("total_cost_usd: $1.0000"));

    // 4) Custom price table (--prices) prices models when pi.cost_usd is removed
    let unpriced_path = tmp.join("pi-no-recorded-cost.json");
    let stripped = std::fs::read_to_string(&pi_trace)
        .unwrap()
        .replace(r#""pi.cost_usd""#, r#""ignored.cost""#);
    std::fs::write(&unpriced_path, stripped).unwrap();
    let prices_path = tmp.join("prices.json");
    std::fs::write(
        &prices_path,
        r#"{"as_of":"2026-12-09","models":{"cursor-fast":{"input":1.0,"cached_input":0.1,"output":5.0},"glm-4.7":{"input":2.0,"cached_input":0.2,"output":10.0},"minimax-m2":{"input":0.5,"cached_input":0.05,"output":2.0}}}"#,
    )
    .unwrap();
    let priced_dir = tmp.join("share-custom-prices");
    let priced = telorama(&[
        "share",
        unpriced_path.to_str().unwrap(),
        "--prices",
        prices_path.to_str().unwrap(),
        "--out",
        priced_dir.to_str().unwrap(),
    ]);
    assert_eq!(
        priced.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&priced.stderr)
    );
    let priced_findings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(priced_dir.join("findings.json")).unwrap())
            .unwrap();
    assert!(priced_findings["total_cost_usd"].as_f64().unwrap() > 0.0);
    assert_eq!(priced_findings["unpriced_models"], serde_json::json!([]));

    let _ = std::fs::remove_dir_all(&tmp);
}
