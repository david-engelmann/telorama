//! Protocol tests for the telorama MCP server: the whole surface is
//! exercised through `handle_message`, the same pure function the
//! stdio binary delegates to.

use serde_json::{Value, json};

fn call(request: Value) -> Value {
    let line = serde_json::to_string(&request).expect("request must serialize");
    let response = telorama_mcp::handle_message(&line).expect("requests get replies");
    serde_json::from_str(&response).expect("the reply must be JSON")
}

fn call_tool(id: u64, name: &str, arguments: Value) -> Value {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments}
    }));
    reply["result"].clone()
}

fn workspace_file(rel: &str) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

#[test]
fn initialize_returns_server_info_and_capabilities() {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}
    }));
    assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(reply["result"]["serverInfo"]["name"], "telorama");
    assert_eq!(
        reply["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    assert!(reply["result"]["capabilities"]["tools"].is_object());
    assert!(reply["result"]["capabilities"]["resources"].is_object());
}

#[test]
fn notifications_get_no_reply() {
    let out =
        telorama_mcp::handle_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert!(out.is_none());
}

#[test]
fn unknown_method_is_a_protocol_error() {
    let reply = call(json!({"jsonrpc": "2.0", "id": 9, "method": "nope/nope"}));
    assert_eq!(reply["error"]["code"], -32601);
}

#[test]
fn tools_list_links_the_view_and_hides_the_drilldown() {
    let reply = call(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let tools = reply["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        vec![
            "validate_scene",
            "inspect_traces",
            "render_scene",
            "session_run",
            "session_frames",
            "scene_panel_detail",
            "incident_scene",
            "discover_sessions",
            "inspect_latest_session",
            "diff_telemetry"
        ]
    );
    let render = tools.iter().find(|t| t["name"] == "render_scene").unwrap();
    assert_eq!(render["_meta"]["ui"]["resourceUri"], telorama_mcp::VIEW_URI);
    let detail = tools
        .iter()
        .find(|t| t["name"] == "scene_panel_detail")
        .unwrap();
    assert_eq!(detail["_meta"]["ui"]["visibility"], json!(["app"]));
    let validate = tools
        .iter()
        .find(|t| t["name"] == "validate_scene")
        .unwrap();
    assert!(
        validate.get("_meta").is_none(),
        "model tools carry no ui meta"
    );
    for tool in tools {
        let ann = &tool["annotations"];
        assert_eq!(ann["readOnlyHint"], json!(true), "{}", tool["name"]);
        assert_eq!(ann["destructiveHint"], json!(false), "{}", tool["name"]);
        assert_eq!(ann["idempotentHint"], json!(true), "{}", tool["name"]);
        assert_eq!(ann["openWorldHint"], json!(false), "{}", tool["name"]);
    }
}

#[test]
fn resources_read_returns_the_app_view() {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "resources/read",
        "params": {"uri": telorama_mcp::VIEW_URI}
    }));
    let contents = &reply["result"]["contents"][0];
    assert_eq!(contents["mimeType"], "text/html;profile=mcp-app");
    let html = contents["text"].as_str().expect("view text");
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("ui/initialize"), "the view opens the bridge");
    assert!(
        html.contains(&format!("version: \"{}\"", env!("CARGO_PKG_VERSION"))),
        "the view names the crate version"
    );
    assert!(
        html.contains("ui/notifications/tool-result"),
        "the view listens for results"
    );
    assert!(
        html.contains("telorama/svg"),
        "the view reads the svg from _meta"
    );
    assert!(
        html.contains("telorama/frames"),
        "the view reads the frame stream from _meta"
    );
    assert!(
        html.contains("id=\"stepper\""),
        "the view carries the stepper"
    );
    assert!(
        html.contains("delivered.length > 0"),
        "the stepper shows whenever a frame stream is delivered"
    );
    assert!(
        html.contains("<meta name=\"color-scheme\" content=\"light dark\">"),
        "the view declares both schemes for its chrome"
    );
    assert!(
        html.contains("@media (prefers-color-scheme:dark){body{background:#121212;color:#EDEDED}"),
        "the view paints its chrome dark under a dark host"
    );
    assert!(
        !html.contains("transition"),
        "frames replace: the view declares no transitions"
    );
    assert!(html.contains("Download SVG"), "view offers SVG download");
    assert!(
        html.contains("scene_panel_detail"),
        "view supports panel drill-down"
    );
}

#[test]
fn render_scene_returns_the_triple_contract() {
    let result = call_tool(
        4,
        "render_scene",
        json!({
            "scene": workspace_file("tests/fixtures/scenes/checkout_scene.json"),
            "traces": workspace_file("tests/fixtures/otel-demo-checkout.json")
        }),
    );
    assert_eq!(result["isError"], false);
    let text = result["content"][0]["text"].as_str().expect("text part");
    assert!(text.contains("Checkout trace 4bf92f35"), "got: {text}");
    assert!(text.contains("waterfall, stat, red_row"), "got: {text}");
    // Since M5 the tool render carries the investigation layer the
    // library render does not: the forcing function means the tool
    // never returns the lazy version. The panels stay identical.
    let svg = result["_meta"]["telorama/svg"]
        .as_str()
        .expect("svg in _meta");
    assert!(
        svg.contains("Look here first"),
        "the strip rides the tool render"
    );
    assert!(svg.contains("email carries 100.0% of the errors"), "{svg}");
    assert_eq!(
        result["structuredContent"]["svg_fnv1a64"],
        telorama_scene::content_hash(svg.as_bytes())
    );
    assert_eq!(
        result["structuredContent"]["investigation"][0]["kind"],
        "errors"
    );
    assert_eq!(
        result["structuredContent"]["investigation"][0]["subject"],
        "email"
    );
    assert!(text.contains("Look here first"), "got: {text}");
    assert_eq!(
        result["structuredContent"]["panels"][0]["type"],
        "waterfall"
    );
    assert_eq!(result["structuredContent"]["panels"][0]["spans"], 9);
    assert_eq!(
        result["structuredContent"]["panels"][0]["critical_path_spans"],
        3
    );
}

#[test]
fn validate_scene_reports_the_honesty_rules_as_tool_errors() {
    let bad = workspace_file("tests/fixtures/scenes/checkout_scene.json")
        .replace("\"p95\"", "\"average\"");
    let result = call_tool(5, "validate_scene", json!({"scene": bad}));
    assert_eq!(result["isError"], true);
    assert_eq!(result["structuredContent"]["valid"], false);
    let text = result["content"][0]["text"].as_str().expect("text part");
    assert!(text.contains("percentile"), "got: {text}");
}

#[test]
fn session_run_tool_prices_a_codex_session() {
    let result = call_tool(
        6,
        "session_run",
        json!({
            "logs": workspace_file("tests/fixtures/agents/codex-session-logs.json"),
            "dialect": "codex"
        }),
    );
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["dialect"], "codex");
    assert_eq!(
        result["structuredContent"]["pricing"]["table_as_of"],
        "2026-11-25"
    );
    let text = result["content"][0]["text"].as_str().expect("text part");
    assert!(text.contains("$0.0289"), "got: {text}");
    assert!(text.contains("estimate"), "got: {text}");
    // The session payload carries the run's findings too (INV-57).
    let investigation = result["structuredContent"]["investigation"]
        .as_array()
        .expect("investigation list");
    assert!(
        investigation
            .iter()
            .any(|f| f["kind"] == "cost" && f["evidence"].is_array()),
        "the cost finding rides the session payload with its evidence"
    );
}

#[test]
fn panel_detail_drills_into_one_panel() {
    let result = call_tool(
        7,
        "scene_panel_detail",
        json!({
            "scene": workspace_file("tests/fixtures/scenes/checkout_scene.json"),
            "traces": workspace_file("tests/fixtures/otel-demo-checkout.json"),
            "panel_index": 0
        }),
    );
    assert_eq!(result["isError"], false);
    let detail = &result["structuredContent"];
    assert_eq!(detail["type"], "waterfall");
    assert_eq!(detail["rows"].as_array().expect("rows").len(), 9);
    assert_eq!(detail["critical_path"].as_array().expect("path").len(), 3);
    let out_of_range = call_tool(
        8,
        "scene_panel_detail",
        json!({
            "scene": workspace_file("tests/fixtures/scenes/checkout_scene.json"),
            "panel_index": 99
        }),
    );
    assert_eq!(out_of_range["isError"], true);
}

#[test]
fn sankey_panel_reports_its_flow_through_both_tools() {
    let scene = workspace_file("tests/fixtures/scenes/sankey_scene.json");
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let rendered = call_tool(
        12,
        "render_scene",
        json!({"scene": scene, "traces": traces}),
    );
    assert_eq!(rendered["isError"], false);
    let panels = rendered["structuredContent"]["panels"]
        .as_array()
        .expect("panels");
    let sankey = &panels[0];
    assert_eq!(sankey["type"], "sankey");
    assert_eq!(sankey["stages"], 4);
    assert_eq!(sankey["nodes"], 9);
    assert_eq!(sankey["links"], 8);
    assert_eq!(sankey["residual_spans"], 0);
    let detail = call_tool(
        13,
        "scene_panel_detail",
        json!({"scene": scene, "traces": traces, "panel_index": 0}),
    );
    assert_eq!(detail["isError"], false);
    let flow = &detail["structuredContent"];
    assert_eq!(flow["type"], "sankey");
    let nodes = flow["nodes"].as_array().expect("nodes");
    assert_eq!(nodes.len(), 9);
    let checkout = nodes
        .iter()
        .find(|n| n["stage"] == 1 && n["service"] == "checkout")
        .expect("the checkout node is reported");
    assert_eq!(checkout["spans"], 1);
    assert_eq!(
        checkout["outflow"], 6,
        "fan-out is reported as its own figure"
    );
    let links = flow["links"].as_array().expect("links");
    assert_eq!(links.len(), 8);
    assert!(links.iter().all(|l| l["from_residual"] == false));
}

#[test]
fn session_run_tool_maps_genai_spans() {
    let result = call_tool(
        10,
        "session_run",
        json!({"spans": workspace_file("tests/fixtures/agents/genai-session-spans.json"), "dialect": "genai"}),
    );
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["dialect"], "genai");
    assert_eq!(result["structuredContent"]["session_id"], "conv-genai-demo");
    let text = result["content"][0]["text"].as_str().expect("text");
    assert!(text.contains("conv-genai-demo"), "{text}");
    assert!(text.contains("estimate"), "{text}");
}

#[test]
fn incident_scene_tool_composes_and_renders() {
    let result = call_tool(
        11,
        "incident_scene",
        json!({"traces": workspace_file("tests/fixtures/otel-demo-checkout.json")}),
    );
    assert_eq!(result["isError"], false);
    let text = result["content"][0]["text"].as_str().expect("text");
    assert!(text.contains("email is failing at 100.0%"), "{text}");
    assert_eq!(
        result["structuredContent"]["scene"]["title"],
        "Incident: email errors"
    );
    let svg = result["_meta"]["telorama/svg"]
        .as_str()
        .expect("view payload");
    assert!(svg.contains("<svg"), "the view payload is the render");
}

#[test]
fn panel_detail_reads_a_very_deep_profile() {
    // INV-87: the detail path builds the folded tree
    // iteratively and dismantles it after reading, so a
    // profile whose single stack runs fifty thousand
    // frames deep returns its frames instead of
    // overflowing on the way in or out. Fifty thousand
    // is the depth at which the drop itself is proven
    // to overflow, so the dismantle is pinned too.
    let frames: Vec<String> = (0..50_000).map(|i| format!("f{i}")).collect();
    let profile = format!("{} 970", frames.join(";"));
    let result = call_tool(
        15,
        "scene_panel_detail",
        json!({
            "scene": workspace_file("tests/fixtures/scenes/flame_scene.json"),
            "profile": profile,
            "panel_index": 0
        }),
    );
    assert_eq!(result["isError"], false);
    let detail = &result["structuredContent"];
    assert_eq!(detail["type"], "flame");
    assert_eq!(detail["total"], 970);
    let frames_out = detail["frames"].as_array().expect("frames");
    assert_eq!(frames_out.len(), 1);
    assert_eq!(frames_out[0]["name"], "f0");
    assert_eq!(frames_out[0]["value"], 970);
}

#[test]
fn incident_scene_tool_counts_a_duplicated_span_once() {
    // INV-86: the input assembly dedupes, so an export whose
    // error span arrives twice composes the same incident as
    // the clean export, the counts the CLI reports.
    let clean = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let mut doc: Value = serde_json::from_str(&clean).expect("the fixture must parse");
    let mut duplicated_error = false;
    for resource in doc["resourceSpans"]
        .as_array_mut()
        .expect("the fixture carries resource spans")
    {
        for scope in resource["scopeSpans"]
            .as_array_mut()
            .expect("the fixture carries scope spans")
        {
            let spans = scope["spans"]
                .as_array_mut()
                .expect("the fixture carries a spans array");
            if let Some(error_span) = spans.iter().find(|s| s["status"]["code"] == 2).cloned() {
                spans.push(error_span);
                duplicated_error = true;
            }
        }
    }
    assert!(duplicated_error, "the fixture carries an error span");
    let duplicated = serde_json::to_string(&doc).expect("the export must serialize");
    let plain = call_tool(13, "incident_scene", json!({"traces": clean}));
    let doubled = call_tool(14, "incident_scene", json!({"traces": duplicated}));
    assert_eq!(doubled["isError"], false);
    assert_eq!(doubled["content"], plain["content"]);
    assert_eq!(doubled["structuredContent"], plain["structuredContent"]);
}

#[test]
fn render_scene_draws_the_agent_state_panel() {
    let result = call_tool(
        12,
        "render_scene",
        json!({
            "scene": workspace_file("tests/fixtures/scenes/agent_state_scene.json"),
            "agent_state": workspace_file("tests/fixtures/agents/agent-state.json")
        }),
    );
    assert_eq!(result["isError"], false);
    let svg = result["_meta"]["telorama/svg"]
        .as_str()
        .expect("svg in _meta");
    assert!(svg.contains("Agent state"), "the panel heading renders");
    assert!(
        svg.contains("builder · running the workspace test suite"),
        "the action line renders"
    );
    assert!(
        svg.contains("Why · the checkpoint rule needs an independent pass"),
        "the rationale renders"
    );
    assert!(
        svg.contains("Waiting on · the builder to push the final head"),
        "the waiting line renders"
    );
    assert_eq!(
        result["structuredContent"]["panels"][0]["entries"], 2,
        "the summary counts the entries"
    );
}

#[test]
fn session_frames_tool_returns_the_frame_stream() {
    let result = call_tool(
        13,
        "session_frames",
        json!({
            "logs": workspace_file("tests/fixtures/agents/claude-code-session-logs.json"),
            "spans": workspace_file("tests/fixtures/agents/claude-code-session-spans.json")
        }),
    );
    assert_eq!(result["isError"], false);
    let text = result["content"][0]["text"].as_str().expect("text");
    assert!(text.contains("Frame 1 of 2"), "{text}");
    assert!(text.contains("Frame 2 of 2"), "{text}");
    let frames = result["structuredContent"]["frames"]
        .as_array()
        .expect("frames");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0]["turns"], 1);
    assert_eq!(frames[1]["turns"], 2);
    let meta_frames = result["_meta"]["telorama/frames"]
        .as_array()
        .expect("meta frames");
    assert_eq!(meta_frames.len(), 2);
    assert_eq!(
        result["_meta"]["telorama/svg"], meta_frames[1],
        "the view payload is the final frame"
    );
}

#[test]
fn panel_detail_rows_name_their_own_occurrence() {
    // Round 16 (INV-89): two spans share spanId x, a client
    // copy and a server copy in different services. Each
    // detail row reports its own copy's name, service, and
    // duration.
    let scene = r#"{"scene":"0.1","title":"Shared id","headline":"Two spans under one id","context":{"range":{"from_unix_ms":0,"to_unix_ms":1000},"provenance":{"generated_by":"test","question":"Which copy is which?"}},"data":[{"id":"trace","sampled":"unknown","source":{"kind":"otlp_file","trace_id":"t1"}}],"panels":[{"type":"waterfall","data":"trace"}]}"#;
    let traces = r#"{"resourceSpans":[
        {"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"client"}}]},"scopeSpans":[{"spans":[
            {"traceId":"t1","spanId":"r","name":"root-op","kind":2,"startTimeUnixNano":"0","endTimeUnixNano":"100000000"},
            {"traceId":"t1","spanId":"x","parentSpanId":"r","name":"call-client","kind":3,"startTimeUnixNano":"10000000","endTimeUnixNano":"40000000"}
        ]}]},
        {"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"server"}}]},"scopeSpans":[{"spans":[
            {"traceId":"t1","spanId":"x","parentSpanId":"r","name":"call-server","kind":2,"startTimeUnixNano":"50000000","endTimeUnixNano":"90000000"}
        ]}]}
    ]}"#;
    let result = call_tool(
        41,
        "scene_panel_detail",
        json!({"scene": scene, "traces": traces, "panel_index": 0}),
    );
    assert_eq!(result["isError"], false, "{result}");
    let rows = result["structuredContent"]["rows"]
        .as_array()
        .expect("rows");
    assert_eq!(rows.len(), 3);
    let copies: Vec<(&str, &str, i64)> = rows
        .iter()
        .filter(|r| r["span_id"] == "x")
        .map(|r| {
            (
                r["name"].as_str().expect("name"),
                r["service"].as_str().expect("service"),
                r["duration_nanos"].as_i64().expect("duration"),
            )
        })
        .collect();
    assert_eq!(
        copies,
        vec![
            ("call-client", "client", 30_000_000),
            ("call-server", "server", 40_000_000)
        ]
    );
}

#[test]
fn panel_detail_offsets_saturate_at_time_extremes() {
    // Round 15 review repair (INV-88): a waterfall whose
    // spans sit at both ends of the i64 time range reports
    // start offsets with saturation, where the offset
    // subtraction once overflowed.
    let scene = r#"{"scene":"0.1","title":"Extremes","headline":"Spans at the edges of time","context":{"range":{"from_unix_ms":0,"to_unix_ms":1000},"provenance":{"generated_by":"test","question":"What happens at the edges?"}},"data":[{"id":"trace","sampled":"unknown","source":{"kind":"otlp_file","trace_id":"t1"}}],"panels":[{"type":"waterfall","data":"trace"}]}"#;
    let traces = r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"web"}}]},"scopeSpans":[{"spans":[
        {"traceId":"t1","spanId":"a","name":"first","kind":2,"startTimeUnixNano":"-9223372036854775808","endTimeUnixNano":"-9223372036854775800"},
        {"traceId":"t1","spanId":"b","name":"last","kind":2,"startTimeUnixNano":"9223372036854775800","endTimeUnixNano":"9223372036854775807"}
    ]}]}]}"#;
    let result = call_tool(
        40,
        "scene_panel_detail",
        json!({"scene": scene, "traces": traces, "panel_index": 0}),
    );
    assert_eq!(result["isError"], false, "{result}");
    let rows = result["structuredContent"]["rows"]
        .as_array()
        .expect("rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1]["start_offset_nanos"], i64::MAX);
}

#[test]
fn the_stdio_server_answers_a_non_utf8_line_and_keeps_serving() {
    // Round 15 (INV-88): a line that is not valid UTF-8
    // earns a parse error, and the server answers the next
    // request, where it once exited in silence.
    use std::io::Write;
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_telorama-mcp"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("the server binary must run");
    {
        let mut stdin = child.stdin.take().expect("stdin");
        stdin.write_all(&[0xff, 0xfe, b'\n']).expect("write");
        stdin
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n")
            .expect("write");
    }
    let out = child.wait_with_output().expect("the server exits");
    let text = String::from_utf8(out.stdout).expect("stdout is utf8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    let first: serde_json::Value = serde_json::from_str(lines[0]).expect("error parses");
    assert_eq!(first["error"]["code"], -32700);
    let second: serde_json::Value = serde_json::from_str(lines[1]).expect("reply parses");
    assert_eq!(second["id"], 1);
    assert!(
        second["result"]["serverInfo"]["name"]
            .as_str()
            .expect("server info")
            .contains("telorama")
    );
}

/// The modern envelope a 2026-07-28 request carries in its
/// params `_meta` (INV-94): the two required fields, plus the
/// optional client identity the server reads for nothing.
fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "0"},
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

#[test]
fn modern_tools_list_carries_the_envelope() {
    let legacy = call(json!({"jsonrpc": "2.0", "id": 24, "method": "tools/list"}));
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 25,
        "method": "tools/list",
        "params": {"_meta": modern_meta()}
    }));
    assert_eq!(
        reply["result"],
        json!({
            "resultType": "complete",
            "tools": legacy["result"]["tools"],
            "_meta": {
                "io.modelcontextprotocol/serverInfo": {
                    "name": "telorama",
                    "version": env!("CARGO_PKG_VERSION")
                }
            },
            "ttlMs": 3600000,
            "cacheScope": "public"
        })
    );
}

#[test]
fn discover_advertises_the_modern_revision() {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 26,
        "method": "server/discover",
        "params": {"_meta": modern_meta()}
    }));
    assert_eq!(
        reply["result"],
        json!({
            "resultType": "complete",
            "supportedVersions": ["2026-07-28"],
            "capabilities": {"tools": {}, "resources": {}},
            "_meta": {
                "io.modelcontextprotocol/serverInfo": {
                    "name": "telorama",
                    "version": env!("CARGO_PKG_VERSION")
                }
            },
            "ttlMs": 3600000,
            "cacheScope": "public"
        })
    );
}

#[test]
fn modern_request_without_capabilities_is_invalid_params() {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 20,
        "method": "tools/list",
        "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}
    }));
    assert_eq!(
        reply["error"],
        json!({
            "code": -32602,
            "message": "missing required _meta field: io.modelcontextprotocol/clientCapabilities"
        })
    );
}

#[test]
fn modern_request_with_an_unknown_version_names_the_supported_set() {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 21,
        "method": "tools/list",
        "params": {"_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-01-01",
            "io.modelcontextprotocol/clientCapabilities": {}
        }}
    }));
    assert_eq!(
        reply["error"],
        json!({
            "code": -32022,
            "message": "Unsupported protocol version",
            "data": {
                "supported": ["2026-07-28", "2025-06-18"],
                "requested": "2026-01-01"
            }
        })
    );
}

#[test]
fn modern_ping_is_method_not_found() {
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 22,
        "method": "ping",
        "params": {"_meta": modern_meta()}
    }));
    assert_eq!(
        reply["error"],
        json!({
            "code": -32601,
            "message": "method not found: ping"
        })
    );
    // The legacy path keeps ping's empty result.
    let legacy = call(json!({"jsonrpc": "2.0", "id": 23, "method": "ping"}));
    assert_eq!(legacy["result"], json!({}));
}

#[test]
fn legacy_and_modern_requests_interleave_on_one_handler() {
    // A legacy initialize, a modern tools/call, and a bare
    // tools/call in sequence: each answer comes back in its own
    // era's shape, because era is chosen per message and no
    // state bleeds between eras (INV-94).
    let init = call(json!({
        "jsonrpc": "2.0",
        "id": 30,
        "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}
    }));
    assert_eq!(
        init["result"],
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {"tools": {}, "resources": {}},
            "serverInfo": {"name": "telorama", "version": env!("CARGO_PKG_VERSION")}
        })
    );
    let scene = workspace_file("tests/fixtures/scenes/checkout_scene.json");
    let modern = call(json!({
        "jsonrpc": "2.0",
        "id": 31,
        "method": "tools/call",
        "params": {
            "name": "validate_scene",
            "arguments": {"scene": scene.clone()},
            "_meta": modern_meta()
        }
    }));
    assert_eq!(modern["result"]["isError"], false);
    assert_eq!(modern["result"]["resultType"], "complete");
    assert_eq!(
        modern["result"]["_meta"]["io.modelcontextprotocol/serverInfo"],
        json!({"name": "telorama", "version": env!("CARGO_PKG_VERSION")})
    );
    let bare = call(json!({
        "jsonrpc": "2.0",
        "id": 32,
        "method": "tools/call",
        "params": {"name": "validate_scene", "arguments": {"scene": scene}}
    }));
    assert_eq!(bare["result"]["isError"], false);
    assert!(bare["result"].get("resultType").is_none());
    assert!(bare["result"].get("_meta").is_none());
}

#[test]
fn modern_render_keeps_the_triple_contract() {
    let scene = workspace_file("tests/fixtures/scenes/checkout_scene.json");
    let traces = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let legacy = call_tool(
        33,
        "render_scene",
        json!({"scene": scene.clone(), "traces": traces.clone()}),
    );
    let reply = call(json!({
        "jsonrpc": "2.0",
        "id": 34,
        "method": "tools/call",
        "params": {
            "name": "render_scene",
            "arguments": {"scene": scene, "traces": traces},
            "_meta": modern_meta()
        }
    }));
    let modern = reply["result"].clone();
    // The contract inside the envelope is the legacy contract:
    // the same text, the same structuredContent, the same SVG.
    assert_eq!(modern["content"], legacy["content"]);
    assert_eq!(modern["structuredContent"], legacy["structuredContent"]);
    assert_eq!(
        modern["_meta"]["telorama/svg"],
        legacy["_meta"]["telorama/svg"]
    );
    // Only the envelope fields differ.
    assert_eq!(modern["resultType"], "complete");
    assert_eq!(
        modern["_meta"]["io.modelcontextprotocol/serverInfo"],
        json!({"name": "telorama", "version": env!("CARGO_PKG_VERSION")})
    );
    assert!(
        modern.get("ttlMs").is_none(),
        "tools/call is not a cacheable result"
    );
    let mut stripped = modern.clone();
    stripped
        .as_object_mut()
        .expect("result object")
        .remove("resultType");
    stripped["_meta"]
        .as_object_mut()
        .expect("meta object")
        .remove("io.modelcontextprotocol/serverInfo");
    assert_eq!(stripped, legacy);
}

#[test]
fn session_tools_autodetect_native_claude_and_codex_jsonl() {
    let cc_native = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let cx_native = workspace_file("tests/fixtures/agents/codex-rollout-native.jsonl");

    let res_cc = call_tool(50, "session_run", json!({"logs": cc_native}));
    assert_eq!(res_cc["isError"], false, "{res_cc}");
    assert_eq!(res_cc["structuredContent"]["dialect"], "claude_code_jsonl");
    assert_eq!(res_cc["structuredContent"]["session_id"], "cc-native-01");

    let res_cx = call_tool(
        51,
        "session_frames",
        json!({"logs": cx_native, "dialect": "auto"}),
    );
    assert_eq!(res_cx["isError"], false, "{res_cx}");
    assert_eq!(res_cx["structuredContent"]["dialect"], "codex_jsonl");
    assert_eq!(
        res_cx["structuredContent"]["frames"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn discover_sessions_and_inspect_latest_session_work_on_temp_root() {
    let base = std::env::temp_dir().join(format!("telorama-mcp-disc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let cc_src = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let cx_src = workspace_file("tests/fixtures/agents/codex-rollout-native.jsonl");
    std::fs::write(base.join("claude-demo.jsonl"), &cc_src).unwrap();
    std::fs::write(base.join("rollout-codex-demo.jsonl"), &cx_src).unwrap();

    let disc = call_tool(
        60,
        "discover_sessions",
        json!({"dir": base.to_str().unwrap(), "limit": 5}),
    );
    assert_eq!(disc["isError"], false, "{disc}");
    assert_eq!(disc["structuredContent"]["count"], 2);

    let agent = call_tool(
        61,
        "inspect_latest_session",
        json!({"dir": base.to_str().unwrap(), "mode": "agent"}),
    );
    assert_eq!(agent["isError"], false, "{agent}");
    assert_eq!(agent["structuredContent"]["mode"], "agent");
    assert!(
        agent["_meta"]["telorama/svg"]
            .as_str()
            .unwrap()
            .contains("<svg ")
    );

    let burn = call_tool(
        62,
        "inspect_latest_session",
        json!({
            "path": base.join("claude-demo.jsonl").to_str().unwrap(),
            "mode": "token_burn",
            "theme": "dark"
        }),
    );
    assert_eq!(burn["isError"], false, "{burn}");
    assert_eq!(burn["structuredContent"]["mode"], "token_burn");
    assert_eq!(burn["structuredContent"]["panels"][0]["type"], "token_burn");
    assert!(
        burn["_meta"]["telorama/svg"]
            .as_str()
            .unwrap()
            .contains("Cumulative USD")
    );

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn diff_telemetry_compares_traces_and_sessions_and_emits_svg() {
    let t_before = workspace_file("tests/fixtures/single-service-api.json");
    let t_after = workspace_file("tests/fixtures/otel-demo-checkout.json");
    let t_res = call_tool(
        70,
        "diff_telemetry",
        json!({
            "before": t_before,
            "after": t_after,
            "before_label": "baseline.json",
            "after_label": "checkout.json"
        }),
    );
    assert_eq!(t_res["isError"], false, "{t_res}");
    assert_eq!(t_res["structuredContent"]["kind"], "otlp_traces");
    assert_eq!(t_res["structuredContent"]["has_regression"], true);
    assert!(
        t_res["_meta"]["telorama/svg"]
            .as_str()
            .unwrap()
            .contains("Service comparison")
    );

    let cc = workspace_file("tests/fixtures/agents/claude-code-native.jsonl");
    let s_res = call_tool(
        71,
        "diff_telemetry",
        json!({"before": cc, "after": cc, "theme": "dark"}),
    );
    assert_eq!(s_res["isError"], false, "{s_res}");
    assert_eq!(s_res["structuredContent"]["kind"], "agent_sessions");
    assert_eq!(s_res["structuredContent"]["has_regression"], false);
    assert!(
        s_res["_meta"]["telorama/svg"]
            .as_str()
            .unwrap()
            .contains("Token distribution")
    );
}
