//! telorama-mcp: the MCP server for the telorama visualization engine.
//!
//! The server speaks JSON-RPC 2.0 over stdio, one message per line,
//! and implements the MCP surface the dossier settled: tools that
//! validate, inspect, render, and summarize, returning the triple
//! output contract on every render (concise text for the model and
//! text-only hosts, compact model-legible structuredContent, and the
//! SVG itself in `_meta` for the MCP Apps view), plus the `ui://`
//! view resource the render tool links to, and one app-only
//! drill-down tool the view can call for panel detail the model never
//! needs in context.
//!
//! The protocol core is a pure function from a request line to a
//! response line, so the whole surface is testable without a host.
//!
//! # Example
//!
//! Ask the server what tools it offers, through the same pure
//! handler the stdio loop drives.
//!
//! ```rust
//! let response = telorama_mcp::handle_message(
//!     r#"{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}"#,
//! )
//! .expect("a request with an id always answers");
//! assert!(response.contains("validate_scene"));
//! ```

#![deny(missing_docs)]

use serde_json::{Value, json};
use std::io::Read as _;
use telorama_scene::{
    AgentRun, Finding, Panel, Scene, Span, StackSample, StatKind, Theme, content_hash,
    critical_path, diff_sessions, diff_traces, flame_from_spans, flame_tree, heatmap_grid,
    investigate, percentile_nanos, red_by_service, sankey_flow, service_graph, token_burn_scene,
    waterfall_rows,
};

/// The MCP Apps view resource the render tool links to.
pub const VIEW_URI: &str = "ui://telorama/scene";

const LEGACY_PROTOCOL_VERSION: &str = "2025-06-18";
const MODERN_PROTOCOL_VERSION: &str = "2026-07-28";
const VIEW_MIME: &str = "text/html;profile=mcp-app";

/// The reserved `_meta` keys of the modern envelope: the two
/// required fields a modern request carries in its params, and
/// the server identity stamp every modern result carries back.
const META_PROTOCOL_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

/// The cache hints the four cacheable results carry, an hour
/// in milliseconds and the public scope, because those payloads
/// are constants of the compiled binary.
const CACHE_TTL_MS: u64 = 3600000;
const CACHE_SCOPE: &str = "public";

/// The MCP Apps view: one self-contained HTML document. It speaks the
/// app bridge (ui/initialize, then it waits for the tool result
/// notification) and injects the SVG the render tool carried in its
/// `_meta`. It fetches nothing.
pub const VIEW_HTML: &str = concat!(
    r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="color-scheme" content="light dark">
<title>telorama scene</title>
<style>
:root{--bg:#FFFFFF;--card:#F7F8FA;--ink:#1A1A1A;--muted:#5A5A5A;--line:#DCE1E8;--accent:#0072B2}
@media (prefers-color-scheme:dark){body{background:#121212;color:#EDEDED}:root{--bg:#121212;--card:#1A1D21;--ink:#EDEDED;--muted:#A3A3A3;--line:#30353D;--accent:#4DA3D8}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font-family:system-ui,-apple-system,sans-serif;line-height:1.45}
.bar{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:8px;padding:8px 12px;background:var(--card);border-bottom:1px solid var(--line);position:sticky;top:0;z-index:5}
.brand{display:flex;align-items:center;gap:8px;font-size:12px;font-weight:700;letter-spacing:.04em;color:var(--muted)}
.controls{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
button{font:inherit;font-size:12px;font-weight:600;padding:4px 10px;border-radius:6px;border:1px solid var(--line);background:var(--bg);color:var(--ink);cursor:pointer}
button:disabled{opacity:.45;cursor:default}
button.active{background:var(--accent);color:#FFFFFF;border-color:var(--accent)}
nav{display:none;gap:6px;align-items:center}
nav span{color:var(--muted);font-size:12px;font-weight:600}
#findings{display:none;margin:10px 12px 0;padding:10px 12px;border-radius:8px;background:var(--card);border:1px solid var(--line);border-left:4px solid var(--accent);font-size:12.5px}
#findings h2,#detail h2{margin:0 0 6px;font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted)}
#findings ul{margin:0;padding:0;list-style:none;display:flex;flex-direction:column;gap:6px}
.fstmt{font-weight:600}
.fchips{display:flex;flex-wrap:wrap;gap:4px;margin-top:3px}
.chip{display:inline-block;padding:1px 6px;border-radius:4px;border:1px solid var(--line);background:var(--bg);color:var(--muted);font-size:11px;font-family:ui-monospace,monospace}
#pbar{display:none;flex-wrap:wrap;gap:6px;margin:10px 12px 0}
#detail{display:none;margin:10px 12px 0;padding:10px 12px;border-radius:8px;background:var(--card);border:1px solid var(--line);font-size:12px}
#detail pre{margin:0;white-space:pre-wrap;word-break:break-word;font-family:ui-monospace,monospace;font-size:11.5px;color:var(--ink)}
main{padding:12px;overflow-x:auto}
svg{width:100%;height:auto;display:block}
main.zoom svg{width:auto;max-width:none}
.empty{padding:28px 20px;border:1px dashed var(--line);border-radius:10px;text-align:center;color:var(--muted);background:var(--card);font-size:13px}
</style>
</head>
<body>
<div class="bar">
  <div class="brand">
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 44 44" width="18" height="18" aria-hidden="true"><rect x="1" y="1" width="42" height="42" rx="9" fill="#1A1D21" stroke="#30353D" stroke-width="1.5"/><rect x="7" y="9" width="30" height="5" rx="2.5" fill="#4DA3D8"/><rect x="11" y="16.5" width="20" height="5" rx="2.5" fill="#2FBF8F"/><rect x="17" y="24" width="15" height="5" rx="2.5" fill="#E69F00"/><rect x="26" y="31.5" width="11" height="5" rx="2.5" fill="#EE8434"/><circle cx="9.5" cy="34" r="2.2" fill="#EE8434"/></svg>
    <span>TELORAMA</span>
  </div>
  <div class="controls">
    <nav id="stepper"><button id="prev" type="button">Previous</button><span id="pos"></span><button id="next" type="button">Next</button></nav>
    <button id="zout" type="button" title="Zoom out">-</button>
    <button id="zfit" type="button">Fit</button>
    <button id="zin" type="button" title="Zoom in">+</button>
    <button id="copy" type="button">Copy SVG</button>
    <button id="dl" type="button">Download SVG</button>
  </div>
</div>
<section id="findings"><h2>Look here first</h2><ul id="flist"></ul></section>
<div id="pbar" role="group" aria-label="Panel drill-down"></div>
<section id="detail"><h2 id="dhead">Panel detail</h2><pre id="dbody"></pre></section>
<main id="scene"><div class="empty">Waiting for a scene render.</div></main>
<script>
"use strict";
var sceneEl = document.getElementById("scene");
var stepperEl = document.getElementById("stepper");
var posEl = document.getElementById("pos");
var prevEl = document.getElementById("prev");
var nextEl = document.getElementById("next");
var findingsEl = document.getElementById("findings");
var flistEl = document.getElementById("flist");
var pbarEl = document.getElementById("pbar");
var detailEl = document.getElementById("detail");
var dheadEl = document.getElementById("dhead");
var dbodyEl = document.getElementById("dbody");
var copyEl = document.getElementById("copy");
var dlEl = document.getElementById("dl");
var frames = null;
var frameIndex = 0;
var currentSvg = "";
var currentPanels = [];
var currentContext = null;
var scalePct = 0;
var nextRpcId = 2;
var detailRpcId = 0;
function applyZoom() {
  var svgEl = sceneEl.querySelector("svg");
  if (!svgEl) { return; }
  if (scalePct <= 0) {
    sceneEl.classList.remove("zoom");
    svgEl.style.width = "";
  } else {
    sceneEl.classList.add("zoom");
    svgEl.style.width = scalePct + "%";
  }
  notifySize();
}
function renderFindings(list) {
  flistEl.innerHTML = "";
  if (!Array.isArray(list) || list.length === 0) {
    findingsEl.style.display = "none";
    return;
  }
  for (var i = 0; i < list.length; i++) {
    var f = list[i];
    var li = document.createElement("li");
    var stmt = document.createElement("div");
    stmt.className = "fstmt";
    stmt.textContent = f.rank + " [" + (f.kind || "finding") + "] " + f.statement;
    li.appendChild(stmt);
    var chips = document.createElement("div");
    chips.className = "fchips";
    if (Array.isArray(f.evidence)) {
      for (var j = 0; j < f.evidence.length; j++) {
        var ev = document.createElement("span");
        ev.className = "chip";
        ev.textContent = f.evidence[j].label + ": " + f.evidence[j].value;
        chips.appendChild(ev);
      }
    }
    if (Array.isArray(f.exemplars)) {
      for (var k = 0; k < f.exemplars.length; k++) {
        var ex = document.createElement("span");
        ex.className = "chip";
        ex.textContent = "exemplar " + f.exemplars[k];
        chips.appendChild(ex);
      }
    }
    if (chips.childNodes.length > 0) { li.appendChild(chips); }
    flistEl.appendChild(li);
  }
  findingsEl.style.display = "block";
}
function renderPanelBar(panels) {
  pbarEl.innerHTML = "";
  detailEl.style.display = "none";
  currentPanels = Array.isArray(panels) ? panels : [];
  if (currentPanels.length === 0) {
    pbarEl.style.display = "none";
    return;
  }
  for (var i = 0; i < currentPanels.length; i++) {
    (function (idx, panel) {
      var btn = document.createElement("button");
      btn.type = "button";
      btn.textContent = (idx + 1) + ". " + (panel.type || "panel");
      btn.addEventListener("click", function () {
        var btns = pbarEl.querySelectorAll("button");
        for (var j = 0; j < btns.length; j++) { btns[j].classList.remove("active"); }
        btn.classList.add("active");
        dheadEl.textContent = "Panel " + (idx + 1) + " (" + (panel.type || "panel") + ")";
        dbodyEl.textContent = JSON.stringify(panel, null, 2);
        detailEl.style.display = "block";
        if (currentContext && currentContext.scene) {
          detailRpcId = nextRpcId++;
          post({
            jsonrpc: "2.0",
            id: detailRpcId,
            method: "tools/call",
            params: {
              name: "scene_panel_detail",
              arguments: Object.assign({}, currentContext, {panel_index: idx})
            }
          });
        }
        notifySize();
      });
      pbarEl.appendChild(btn);
    })(i, currentPanels[i]);
  }
  pbarEl.style.display = "flex";
}
function showFrame(i) {
  frameIndex = i;
  currentSvg = frames[i];
  sceneEl.innerHTML = currentSvg;
  posEl.textContent = "Frame " + (i + 1) + " of " + frames.length;
  prevEl.disabled = i === 0;
  nextEl.disabled = i === frames.length - 1;
  applyZoom();
}
prevEl.addEventListener("click", function () { if (frames && frameIndex > 0) { showFrame(frameIndex - 1); } });
nextEl.addEventListener("click", function () { if (frames && frameIndex < frames.length - 1) { showFrame(frameIndex + 1); } });
window.addEventListener("keydown", function (e) {
  if (!frames) { return; }
  if (e.key === "ArrowLeft" && frameIndex > 0) { showFrame(frameIndex - 1); }
  if (e.key === "ArrowRight" && frameIndex < frames.length - 1) { showFrame(frameIndex + 1); }
});
document.getElementById("zfit").addEventListener("click", function () { scalePct = 0; applyZoom(); });
document.getElementById("zin").addEventListener("click", function () { scalePct = Math.min(250, (scalePct || 100) + 25); applyZoom(); });
document.getElementById("zout").addEventListener("click", function () { scalePct = Math.max(50, (scalePct || 100) - 25); applyZoom(); });
copyEl.addEventListener("click", function () {
  if (!currentSvg || !navigator.clipboard) { return; }
  navigator.clipboard.writeText(currentSvg).then(function () {
    copyEl.textContent = "Copied";
    setTimeout(function () { copyEl.textContent = "Copy SVG"; }, 1200);
  });
});
dlEl.addEventListener("click", function () {
  if (!currentSvg) { return; }
  var blob = new Blob([currentSvg], {type: "image/svg+xml;charset=utf-8"});
  var url = URL.createObjectURL(blob);
  var a = document.createElement("a");
  a.href = url;
  a.download = "telorama-scene.svg";
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
});
var initId = 1;
function post(msg) { window.parent.postMessage(msg, "*"); }
function notifySize() {
  post({jsonrpc: "2.0", method: "ui/notifications/size-changed", params: {height: document.body.scrollHeight}});
}
window.addEventListener("message", function (event) {
  var msg = event.data;
  if (!msg || msg.jsonrpc !== "2.0") { return; }
  if (msg.id === initId && msg.result) {
    post({jsonrpc: "2.0", method: "ui/notifications/initialized"});
    return;
  }
  if (detailRpcId && msg.id === detailRpcId && msg.result && msg.result.structuredContent) {
    dbodyEl.textContent = JSON.stringify(msg.result.structuredContent, null, 2);
    detailEl.style.display = "block";
    notifySize();
    return;
  }
  if (msg.method === "ui/notifications/tool-result") {
    var meta = (msg.params && msg.params._meta) || {};
    var sc = (msg.params && msg.params.structuredContent) || {};
    currentContext = meta["telorama/detail_context"] || null;
    renderFindings(sc.investigation);
    renderPanelBar(sc.panels);
    var delivered = meta["telorama/frames"];
    if (Array.isArray(delivered) && delivered.length > 0) {
      frames = delivered;
      stepperEl.style.display = "flex";
      showFrame(frames.length - 1);
      return;
    }
    frames = null;
    stepperEl.style.display = "none";
    var svg = meta["telorama/svg"];
    if (typeof svg === "string") {
      currentSvg = svg;
      sceneEl.innerHTML = svg;
      applyZoom();
    }
  }
});
post({jsonrpc: "2.0", id: initId, method: "ui/initialize", params: {appCapabilities: {availableDisplayModes: ["inline"]}, protocolVersion: "2026-01-26", appInfo: {name: "telorama-view", version: ""##,
    env!("CARGO_PKG_VERSION"),
    r##""}}});
</script>
</body>
</html>
"##
);

/// Handle one JSON-RPC line. Returns the response line, or None for
/// notifications, which take no reply.
pub fn handle_message(line: &str) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(error_line(
                Value::Null,
                -32700,
                &format!("parse error: {e}"),
            ));
        }
    };
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    id.as_ref()?;
    let id = id.expect("checked above");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    // Era is chosen per message, from the message's own shape
    // (INV-94): a request whose params carry the modern envelope
    // in `_meta` takes the modern path, and every other request,
    // the initialize handshake included, takes the legacy path,
    // which is the behaviour the server has always had.
    let declared = params
        .get("_meta")
        .and_then(|meta| meta.get(META_PROTOCOL_VERSION));
    let modern = declared.is_some();
    if let Some(declared) = declared
        && let Some(line) = check_modern_envelope(&id, &params, declared)
    {
        return Some(line);
    }
    let result = match method {
        "initialize" if !modern => Ok(json!({
            "protocolVersion": LEGACY_PROTOCOL_VERSION,
            "capabilities": server_capabilities(),
            "serverInfo": server_info()
        })),
        "ping" if !modern => Ok(json!({})),
        "server/discover" if modern => Ok(json!({
            "supportedVersions": [MODERN_PROTOCOL_VERSION],
            "capabilities": server_capabilities()
        })),
        "tools/list" => Ok(json!({"tools": tool_definitions()})),
        "tools/call" => Ok(call_tool(&params)),
        "resources/list" => Ok(json!({
            "resources": [{
                "uri": VIEW_URI,
                "name": "telorama scene view",
                "description": "The MCP Apps view that displays a rendered telorama scene",
                "mimeType": VIEW_MIME
            }]
        })),
        "resources/read" => read_resource(&params),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    match result {
        Ok(mut value) => {
            if modern {
                modern_result(&mut value, method);
            }
            Some(
                serde_json::to_string(&json!({"jsonrpc": "2.0", "id": id, "result": value}))
                    .expect("response must serialize"),
            )
        }
        Err((code, message)) => Some(error_line(id, code, &message)),
    }
}

/// Validate the modern envelope a request carries in its
/// `_meta`. Returns the error line to answer with, or None when
/// the envelope is well formed: both required fields present,
/// and the declared revision the modern one this server
/// implements. The clientInfo field is read for nothing and
/// required for nothing, and the capabilities object is read
/// only for presence, because the server relies on no client
/// capability at all.
fn check_modern_envelope(id: &Value, params: &Value, declared: &Value) -> Option<String> {
    let meta = params.get("_meta").expect("the envelope rides in _meta");
    if meta.get(META_CLIENT_CAPABILITIES).is_none() {
        return Some(error_line(
            id.clone(),
            -32602,
            &format!("missing required _meta field: {META_CLIENT_CAPABILITIES}"),
        ));
    }
    if declared.as_str() != Some(MODERN_PROTOCOL_VERSION) {
        return Some(error_line_with_data(
            id.clone(),
            -32022,
            "Unsupported protocol version",
            json!({
                "supported": [MODERN_PROTOCOL_VERSION, LEGACY_PROTOCOL_VERSION],
                "requested": declared
            }),
        ));
    }
    None
}

/// Carry the modern envelope on a result on its way out
/// (INV-94): resultType complete, the server identity stamped
/// into the result's `_meta`, merged into whatever `_meta` the
/// result already carries, which for tool results is the
/// telorama payload keys, and the cache hints on the four
/// cacheable results. Those four payloads are constants of the
/// compiled binary, identical for every caller and unable to
/// change during the life of the process, so they carry the
/// hour and the public scope the revision's examples print.
fn modern_result(result: &mut Value, method: &str) {
    result["resultType"] = json!("complete");
    if !result["_meta"].is_object() {
        result["_meta"] = json!({});
    }
    result["_meta"][META_SERVER_INFO] = server_info();
    if matches!(
        method,
        "server/discover" | "tools/list" | "resources/list" | "resources/read"
    ) {
        result["ttlMs"] = json!(CACHE_TTL_MS);
        result["cacheScope"] = json!(CACHE_SCOPE);
    }
}

/// The capabilities object every answer carries, in either era.
fn server_capabilities() -> Value {
    json!({"tools": {}, "resources": {}})
}

/// The server identity: the initialize answer's serverInfo,
/// and the stamp every modern result carries in its `_meta`.
fn server_info() -> Value {
    json!({"name": "telorama", "version": env!("CARGO_PKG_VERSION")})
}

fn error_line(id: Value, code: i64, message: &str) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message}
    }))
    .expect("error response must serialize")
}

fn error_line_with_data(id: Value, code: i64, message: &str, data: Value) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message, "data": data}
    }))
    .expect("error response must serialize")
}

fn read_resource(params: &Value) -> Result<Value, (i64, String)> {
    let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
    if uri != VIEW_URI {
        return Err((-32602, format!("unknown resource: {uri}")));
    }
    Ok(json!({
        "contents": [{
            "uri": VIEW_URI,
            "mimeType": VIEW_MIME,
            "text": VIEW_HTML
        }]
    }))
}

/// The tool catalogue. The render tool links the view in its
/// definition metadata, as SEP-1865 specifies; the drill-down tool is
/// app-only, so hosts must not show it to the model.
fn tool_definitions() -> Value {
    let data_args = json!({
        "traces": {"type": "string", "description": "OTLP trace export JSON text"},
        "profile": {"type": "string", "description": "Folded-stack profile text for flame panels"},
        "session_logs": {"type": "string", "description": "OTLP log export text for agent_run panels"},
        "session_spans": {"type": "string", "description": "OTLP trace export text to fuse into the session"},
        "dialect": {"type": "string", "enum": ["auto", "claude_code", "codex", "claude_code_jsonl", "codex_jsonl", "genai", "openinference"], "description": "Session dialect, default auto (auto-detects OTLP logs, native JSONL transcripts, GenAI spans, or OpenInference spans)."},
        "agent_state": {"type": "string", "description": "Agent state report JSON text for agent_state panels, a list of entries with agent, doing, and why"}
    });
    let mut render_props = json!({
        "scene": {"type": "string", "description": "The scene spec JSON text"}
    });
    let mut detail_props = json!({
        "scene": {"type": "string", "description": "The scene spec JSON text"},
        "panel_index": {"type": "integer", "description": "Zero-based index of the panel to detail"}
    });
    for (k, v) in data_args.as_object().expect("object") {
        render_props[k] = v.clone();
        detail_props[k] = v.clone();
    }
    json!([
        {
            "name": "validate_scene",
            "description": "Validate a telorama scene spec against the schema and the honesty rules without rendering it.",
            "inputSchema": {
                "type": "object",
                "properties": {"scene": {"type": "string", "description": "The scene spec JSON text"}},
                "required": ["scene"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        },
        {
            "name": "inspect_traces",
            "description": "Summarize an OTLP trace export: span and trace counts, the window, and per-service span and error counts.",
            "inputSchema": {
                "type": "object",
                "properties": {"traces": {"type": "string", "description": "OTLP trace export JSON text"}},
                "required": ["traces"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        },
        {
            "name": "render_scene",
            "description": "Render a telorama scene to a deterministic SVG. Returns concise text, a compact structured summary, and the SVG for the view.",
            "inputSchema": {
                "type": "object",
                "properties": render_props,
                "required": ["scene"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "_meta": {"ui": {"resourceUri": VIEW_URI}}
        },
        {
            "name": "session_run",
            "description": "Adapt an agent session export into the canonical run model and return it as JSON. Claude Code and Codex read OTLP logs; the GenAI and OpenInference dialects read OTLP spans.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "logs": {"type": "string", "description": "OTLP log export or native Claude Code / Codex JSONL transcript text"},
                    "spans": {"type": "string", "description": "OTLP trace export text: fusion input for the Claude Code dialect, the session itself for the span dialects"},
                    "dialect": {"type": "string", "enum": ["auto", "claude_code", "codex", "claude_code_jsonl", "codex_jsonl", "genai", "openinference"]}
                },
                "required": []
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        },
        {
            "name": "session_frames",
            "description": "Build the live frame stream for a session export: one complete scene per turn boundary, each a pure function of the session prefix through that turn. The view steps through the frames; the final frame rides telorama/svg and every frame rides telorama/frames.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "logs": {"type": "string", "description": "OTLP log export or native Claude Code / Codex JSONL transcript text"},
                    "spans": {"type": "string", "description": "OTLP trace export text: fusion input for the Claude Code dialect, the session itself for the span dialects"},
                    "dialect": {"type": "string", "enum": ["auto", "claude_code", "codex", "claude_code_jsonl", "codex_jsonl", "genai", "openinference"]}
                },
                "required": []
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "_meta": {"ui": {"resourceUri": VIEW_URI}}
        },
        {
            "name": "scene_panel_detail",
            "description": "Derived detail for one panel of a scene, for the view's drill-down. App-only: not shown to the model.",
            "inputSchema": {
                "type": "object",
                "properties": detail_props,
                "required": ["scene", "panel_index"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "_meta": {"ui": {"visibility": ["app"]}}
        },
        {
            "name": "incident_scene",
            "description": "Compose the incident template from a trace export: service map, RED row, exemplar waterfall, and latency heatmap, with the headline and narrative derived from the data. Returns the triple contract and the composed scene spec.",
            "inputSchema": {
                "type": "object",
                "properties": data_args,
                "required": ["traces"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "_meta": {"ui": {"resourceUri": VIEW_URI}}
        },
        {
            "name": "discover_sessions",
            "description": "Discover recent local Claude Code and Codex CLI transcripts on disk (bounded scan under ~/.claude/projects and ~/.codex/sessions, or under dir when given).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": {"type": "string", "description": "Optional directory root to scan instead of default user session directories"},
                    "limit": {"type": "integer", "description": "Maximum number of sessions to return (default 20, 1..=100)"}
                },
                "required": []
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        },
        {
            "name": "inspect_latest_session",
            "description": "Read a local AI agent session file (either explicit path or the newest discovered session), adapt it, rank findings, and render an Agent Run or Token Burn scene with interactive SVG view.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Optional explicit path to a local session transcript; defaults to newest discovered session"},
                    "dir": {"type": "string", "description": "Optional directory root override for discovery when path is omitted"},
                    "mode": {"type": "string", "enum": ["agent", "token_burn"], "description": "Scene mode: agent (timeline, default) or token_burn (stacked token/USD burn)"},
                    "theme": {"type": "string", "enum": ["light", "dark"], "description": "SVG color theme (default light)"}
                },
                "required": []
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "_meta": {"ui": {"resourceUri": VIEW_URI}}
        },
        {
            "name": "diff_telemetry",
            "description": "Compare two OTLP trace exports or two AI agent sessions and render an Okabe-Ito regression diff SVG plus structured percentile/cost/error deltas.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "before": {"type": "string", "description": "Baseline OTLP trace JSON or agent session export text"},
                    "after": {"type": "string", "description": "Candidate OTLP trace JSON or agent session export text"},
                    "dialect": {"type": "string", "enum": ["auto", "claude_code", "codex", "claude_code_jsonl", "codex_jsonl", "genai", "openinference"], "description": "Optional session dialect override (default auto)"},
                    "before_label": {"type": "string", "description": "Short label for baseline snapshot (default before)"},
                    "after_label": {"type": "string", "description": "Short label for candidate snapshot (default after)"},
                    "theme": {"type": "string", "enum": ["light", "dark"], "description": "SVG color theme (default light)"}
                },
                "required": ["before", "after"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "_meta": {"ui": {"resourceUri": VIEW_URI}}
        }
    ])
}

/// The data a tool call carries, built once per call.
struct Inputs {
    spans: Vec<Span>,
    stacks: Vec<StackSample>,
    run: Option<AgentRun>,
    state: Vec<telorama_scene::AgentStateEntry>,
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn build_inputs(args: &Value) -> Result<Inputs, String> {
    let parsed = match arg_str(args, "traces") {
        Some(text) => telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    // One count per span on every surface (INV-86): the
    // shared whole-span dedup the CLI's combined set applies,
    // so the MCP tools report the same counts as the CLI on
    // the same export. A span delivered twice counts once,
    // and two different spans under one id both count
    // (INV-89).
    let spans: Vec<Span> = telorama_scene::unique_spans(parsed);
    let stacks = match arg_str(args, "profile") {
        Some(text) => telorama_ingest::parse_folded_stacks(text).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    let logs_arg = arg_str(args, "session_logs");
    let spans_arg = arg_str(args, "session_spans");
    let run = if logs_arg.is_some() || spans_arg.is_some() {
        let dialect = arg_str(args, "dialect").unwrap_or("auto");
        match dialect {
            "auto" => {
                let s_vec = match spans_arg {
                    Some(text) => {
                        telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?
                    }
                    None => Vec::new(),
                };
                Some(
                    telorama_ingest::parse_session_auto(logs_arg, spans_arg, &s_vec)
                        .map_err(|e| e.to_string())?,
                )
            }
            "genai" => {
                let text =
                    spans_arg.ok_or_else(|| "session_spans required for genai".to_string())?;
                Some(
                    telorama_ingest::parse_genai_session(
                        &telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?,
                )
            }
            "openinference" => {
                let text = spans_arg
                    .ok_or_else(|| "session_spans required for openinference".to_string())?;
                Some(
                    telorama_ingest::parse_openinference_session(
                        &telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?,
                )
            }
            _ => {
                let logs =
                    logs_arg.ok_or_else(|| "session_logs required for log dialects".to_string())?;
                Some(parse_session(logs, spans_arg, args)?)
            }
        }
    } else {
        None
    };
    let state = match arg_str(args, "agent_state") {
        Some(text) => telorama_ingest::parse_agent_state(text).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    Ok(Inputs {
        spans,
        stacks,
        run,
        state,
    })
}

fn parse_session(logs: &str, spans_text: Option<&str>, args: &Value) -> Result<AgentRun, String> {
    let spans = match spans_text {
        Some(text) => telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    let resolved = match arg_str(args, "dialect").unwrap_or("auto") {
        "auto" => telorama_ingest::detect_session_dialect(Some(logs), spans_text)
            .map_err(|e| e.to_string())?,
        other => other,
    };
    match resolved {
        "claude_code" => {
            telorama_ingest::parse_claude_code_session(logs, &spans).map_err(|e| e.to_string())
        }
        "codex" => telorama_ingest::parse_codex_session(logs, &spans).map_err(|e| e.to_string()),
        "claude_code_jsonl" => {
            telorama_ingest::parse_claude_code_jsonl(logs).map_err(|e| e.to_string())
        }
        "codex_jsonl" => telorama_ingest::parse_codex_jsonl(logs).map_err(|e| e.to_string()),
        other => Err(format!(
            "unknown dialect {other:?}: expected auto, claude_code, codex, claude_code_jsonl, or codex_jsonl"
        )),
    }
}

fn call_tool(params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    match name {
        "validate_scene" => tool_validate(&args),
        "inspect_traces" => tool_inspect(&args),
        "render_scene" => tool_render(&args),
        "session_run" => tool_session(&args),
        "session_frames" => tool_frames(&args),
        "scene_panel_detail" => tool_detail(&args),
        "incident_scene" => tool_incident(&args),
        "discover_sessions" => tool_discover_sessions(&args),
        "inspect_latest_session" => tool_inspect_latest_session(&args),
        "diff_telemetry" => tool_diff_telemetry(&args),
        _ => tool_error(&format!("unknown tool: {name}")),
    }
}

fn tool_error(message: &str) -> Value {
    json!({"content": [{"type": "text", "text": message}], "isError": true})
}

fn tool_ok(text: String, structured: Value, meta: Option<Value>) -> Value {
    let mut out = json!({
        "content": [{"type": "text", "text": text}],
        "isError": false,
        "structuredContent": structured
    });
    if let Some(m) = meta {
        out["_meta"] = m;
    }
    out
}

fn invalid_scene(errors: &[telorama_scene::ValidationError]) -> Value {
    let messages: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
    let mut out = tool_error(&messages.join("\n"));
    out["structuredContent"] = json!({"valid": false, "errors": messages});
    out
}

fn parse_scene_arg(args: &Value) -> Result<Scene, Value> {
    let Some(text) = arg_str(args, "scene") else {
        return Err(tool_error("missing required argument: scene"));
    };
    telorama_scene::parse_scene(text).map_err(|errors| invalid_scene(&errors))
}

fn tool_validate(args: &Value) -> Value {
    match parse_scene_arg(args) {
        Ok(scene) => tool_ok(
            format!(
                "valid: {} ({} panels, {} data sources)",
                scene.title,
                scene.panels.len(),
                scene.data.len()
            ),
            json!({
                "valid": true,
                "title": scene.title,
                "panels": scene.panels.len(),
                "data_sources": scene.data.len()
            }),
            None,
        ),
        Err(result) => result,
    }
}

fn tool_inspect(args: &Value) -> Value {
    let Some(text) = arg_str(args, "traces") else {
        return tool_error("missing required argument: traces");
    };
    let spans = match telorama_ingest::parse_otlp_traces(text) {
        Ok(s) => s,
        Err(e) => return tool_error(&e.to_string()),
    };
    let summary = telorama_ingest::summarize(&spans);
    let mut text = format!(
        "spans: {}\ntraces: {}\nwindow: {} .. {}\n",
        summary.span_count,
        summary.trace_count,
        telorama_svg::fmt_time_ms(summary.from_unix_nano / 1_000_000),
        telorama_svg::fmt_time_ms(summary.to_unix_nano / 1_000_000)
    );
    let services: Vec<Value> = summary
        .services
        .iter()
        .map(|s| {
            text.push_str(&format!(
                "service {}: {} spans, {} errors\n",
                s.service, s.spans, s.errors
            ));
            json!({"service": s.service, "spans": s.spans, "errors": s.errors})
        })
        .collect();
    tool_ok(
        text.trim_end().to_string(),
        json!({
            "span_count": summary.span_count,
            "trace_count": summary.trace_count,
            "from_unix_nano": summary.from_unix_nano,
            "to_unix_nano": summary.to_unix_nano,
            "services": services
        }),
        None,
    )
}

/// The investigation layer for a scene and its inputs. Every render
/// path computes it automatically; no argument suppresses it.
fn investigate_inputs(scene: &Scene, inputs: &Inputs) -> Vec<Finding> {
    investigate(
        &inputs.spans,
        inputs.run.as_ref(),
        scene.context.range.seconds(),
    )
}

/// The findings as one text run, appended to a tool's text result so
/// the model reader gets the same ranking the human reader sees.
fn findings_text(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return String::new();
    }
    let mut text = " Look here first:".to_string();
    for finding in findings {
        text.push_str(&format!(" {}. {}", finding.rank, finding.statement));
    }
    text
}

fn tool_render(args: &Value) -> Value {
    let scene = match parse_scene_arg(args) {
        Ok(s) => s,
        Err(result) => return result,
    };
    let inputs = match build_inputs(args) {
        Ok(i) => i,
        Err(m) => return tool_error(&m),
    };
    let findings = investigate_inputs(&scene, &inputs);
    let data = telorama_svg::SceneData {
        spans: &inputs.spans,
        stacks: &inputs.stacks,
        agent_run: inputs.run.as_ref(),
        agent_state: &inputs.state,
        findings: &findings,
    };
    let svg = match telorama_svg::render_scene_with_data(&scene, &data) {
        Ok(s) => s,
        Err(e) => return tool_error(&e.to_string()),
    };
    let types: Vec<&str> = scene.panels.iter().map(|p| p.type_name()).collect();
    let mut text = format!(
        "{}. {} Panels: {}. SVG {} bytes, fnv1a64 {}.",
        scene.title,
        scene.headline,
        types.join(", "),
        svg.len(),
        content_hash(svg.as_bytes())
    );
    text.push_str(&findings_text(&findings));
    let mut structured = scene_summary(&scene, &inputs, &svg);
    structured["investigation"] = serde_json::to_value(&findings).expect("findings must serialize");
    tool_ok(text, structured, Some(json!({"telorama/svg": svg})))
}

fn fmt_cost(value: f64) -> String {
    let mut text = format!("{value:.4}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push_str("00");
    }
    format!("${text}")
}

/// Adapt a session export into the canonical run, shared by the
/// session_run and session_frames tools.
fn adapt_session(args: &Value) -> Result<AgentRun, String> {
    let logs = arg_str(args, "logs");
    let spans_text = arg_str(args, "spans");
    let dialect = match arg_str(args, "dialect").unwrap_or("auto") {
        "auto" => {
            telorama_ingest::detect_session_dialect(logs, spans_text).map_err(|e| e.to_string())?
        }
        other => other,
    };
    match dialect {
        "genai" | "openinference" => {
            let Some(spans_text) = spans_text else {
                return Err(
                    "missing required argument: spans (span dialects read spans)".to_string(),
                );
            };
            let spans =
                telorama_ingest::parse_otlp_traces(spans_text).map_err(|e| e.to_string())?;
            match dialect {
                "genai" => telorama_ingest::parse_genai_session(&spans).map_err(|e| e.to_string()),
                _ => {
                    telorama_ingest::parse_openinference_session(&spans).map_err(|e| e.to_string())
                }
            }
        }
        "claude_code_jsonl" => {
            let Some(logs) = logs else {
                return Err("missing required argument: logs".to_string());
            };
            telorama_ingest::parse_claude_code_jsonl(logs).map_err(|e| e.to_string())
        }
        "codex_jsonl" => {
            let Some(logs) = logs else {
                return Err("missing required argument: logs".to_string());
            };
            telorama_ingest::parse_codex_jsonl(logs).map_err(|e| e.to_string())
        }
        "claude_code" | "codex" => {
            let Some(logs) = logs else {
                return Err("missing required argument: logs".to_string());
            };
            parse_session(logs, spans_text, &json!({"dialect": dialect}))
        }
        other => Err(format!(
            "unknown dialect {other:?}: expected auto, claude_code, codex, claude_code_jsonl, codex_jsonl, genai, or openinference"
        )),
    }
}

fn tool_frames(args: &Value) -> Value {
    let run = match adapt_session(args) {
        Ok(r) => r,
        Err(m) => return tool_error(&m),
    };
    let frames = telorama_scene::session_frames(&run, "telorama-mcp");
    if frames.is_empty() {
        return tool_error("the session has no turns: nothing to frame");
    }
    let mut lines = Vec::new();
    let mut payloads = Vec::new();
    let mut svgs = Vec::new();
    for frame in &frames {
        let data = telorama_svg::SceneData {
            spans: &[],
            stacks: &[],
            agent_run: Some(&frame.run),
            agent_state: &[],
            findings: &frame.findings,
        };
        let svg = match telorama_svg::render_scene_with_data(&frame.scene, &data) {
            Ok(s) => s,
            Err(e) => return tool_error(&e.to_string()),
        };
        let input: u64 = frame
            .run
            .turns
            .iter()
            .fold(0u64, |acc, t| acc.saturating_add(t.input_tokens));
        let output: u64 = frame
            .run
            .turns
            .iter()
            .fold(0u64, |acc, t| acc.saturating_add(t.output_tokens));
        let cost: f64 = frame
            .run
            .turns
            .iter()
            .fold(0.0f64, |acc, t| telorama_scene::add_costs(acc, t.cost_usd));
        lines.push(format!(
            "Frame {} of {}: {} {}, {} in, {} out, {}.",
            frame.index + 1,
            frames.len(),
            frame.turns,
            if frame.turns == 1 { "turn" } else { "turns" },
            input,
            output,
            fmt_cost(cost)
        ));
        payloads.push(json!({
            "frame": frame.index + 1,
            "turns": frame.turns,
            "scene": frame.scene,
            "findings": frame.findings,
            "svg_fnv1a64": content_hash(svg.as_bytes()),
        }));
        svgs.push(svg);
    }
    let structured = json!({
        "session_id": run.session_id,
        "dialect": run.dialect,
        "frames": payloads,
    });
    let meta = json!({
        "telorama/svg": svgs.last().expect("at least one frame"),
        "telorama/frames": svgs,
    });
    tool_ok(lines.join("\n"), structured, Some(meta))
}

fn tool_session(args: &Value) -> Value {
    let run = match adapt_session(args) {
        Ok(r) => r,
        Err(m) => return tool_error(&m),
    };
    let input: u64 = run
        .turns
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.input_tokens));
    let output: u64 = run
        .turns
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.output_tokens));
    let cost: f64 = run
        .turns
        .iter()
        .fold(0.0f64, |acc, t| telorama_scene::add_costs(acc, t.cost_usd));
    let mut text = format!(
        "Session {} ({}): {} turns, {} in, {} out, {} total.",
        run.session_id,
        run.dialect,
        run.turns.len(),
        input,
        output,
        fmt_cost(cost)
    );
    if let Some(pricing) = &run.pricing {
        text.push_str(&format!(
            " The cost is an estimate priced by telorama from tokens at the price table dated {}.",
            pricing.table_as_of
        ));
        if !pricing.unpriced_models.is_empty() {
            text.push_str(&format!(
                " Unpriced models excluded: {}.",
                pricing.unpriced_models.join(", ")
            ));
        }
    }
    let run_findings = investigate(&[], Some(&run), 0.0);
    text.push_str(&findings_text(&run_findings));
    let mut structured = serde_json::to_value(&run).expect("the run model must serialize");
    structured["investigation"] =
        serde_json::to_value(&run_findings).expect("findings must serialize");
    tool_ok(text, structured, None)
}

fn tool_incident(args: &Value) -> Value {
    let inputs = match build_inputs(args) {
        Ok(i) => i,
        Err(m) => return tool_error(&m),
    };
    if inputs.spans.is_empty() {
        return tool_error("incident_scene needs traces");
    }
    let scene =
        match telorama_scene::incident_scene(&inputs.spans, inputs.run.as_ref(), "telorama-mcp") {
            Ok(s) => s,
            Err(m) => return tool_error(&m),
        };
    let findings = investigate_inputs(&scene, &inputs);
    let data = telorama_svg::SceneData {
        spans: &inputs.spans,
        stacks: &inputs.stacks,
        agent_run: inputs.run.as_ref(),
        agent_state: &inputs.state,
        findings: &findings,
    };
    let svg = match telorama_svg::render_scene_with_data(&scene, &data) {
        Ok(s) => s,
        Err(e) => return tool_error(&e.to_string()),
    };
    let mut structured = scene_summary(&scene, &inputs, &svg);
    structured["scene"] = serde_json::to_value(&scene).expect("the composed scene must serialize");
    structured["investigation"] = serde_json::to_value(&findings).expect("findings must serialize");
    let types: Vec<&str> = scene.panels.iter().map(|p| p.type_name()).collect();
    let mut text = format!(
        "{}. {} Panels: {}. SVG {} bytes, fnv1a64 {}.",
        scene.title,
        scene.headline,
        types.join(", "),
        svg.len(),
        telorama_scene::content_hash(svg.as_bytes())
    );
    text.push_str(&findings_text(&findings));
    tool_ok(text, structured, Some(json!({"telorama/svg": svg})))
}

const MAX_SESSION_FILE_BYTES: u64 = 32 * 1024 * 1024;

fn parse_theme_arg(args: &Value) -> Result<Theme, String> {
    match arg_str(args, "theme").unwrap_or("light") {
        "light" => Ok(Theme::Light),
        "dark" => Ok(Theme::Dark),
        other => Err(format!("unknown theme {other:?}: expected light or dark")),
    }
}

fn probe_session_file_dialect(path: &std::path::Path) -> Option<&'static str> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; 4096];
    let n = file.read(&mut buf).ok()?;
    let sample = std::str::from_utf8(&buf[..n]).ok()?;
    telorama_ingest::detect_session_dialect(Some(sample), None).ok()
}

fn discover_sessions_in(
    dir: Option<&str>,
    limit: usize,
) -> Result<Vec<telorama_ingest::LocalSession>, String> {
    let mut sessions = if let Some(dir_str) = dir {
        let root = std::path::Path::new(dir_str);
        if !root.is_dir() {
            return Err(format!("session directory not found: {dir_str}"));
        }
        let mut found = telorama_ingest::discover_local_sessions(&[
            telorama_ingest::LocalSessionRoot {
                kind: telorama_ingest::SessionSourceKind::ClaudeCode,
                path: root.to_path_buf(),
            },
            telorama_ingest::LocalSessionRoot {
                kind: telorama_ingest::SessionSourceKind::Codex,
                path: root.to_path_buf(),
            },
        ]);
        found.retain_mut(|session| match probe_session_file_dialect(&session.path) {
            Some("claude_code_jsonl") => {
                session.dialect = "claude_code_jsonl".to_string();
                session.source = telorama_ingest::SessionSourceKind::ClaudeCode;
                true
            }
            Some("codex_jsonl") => {
                session.dialect = "codex_jsonl".to_string();
                session.source = telorama_ingest::SessionSourceKind::Codex;
                true
            }
            _ => false,
        });
        found
    } else {
        telorama_ingest::discover_local_sessions(&telorama_ingest::default_session_roots())
    };
    if sessions.len() > limit {
        sessions.truncate(limit);
    }
    Ok(sessions)
}

fn tool_discover_sessions(args: &Value) -> Value {
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 100))
        .unwrap_or(20);
    let sessions = match discover_sessions_in(arg_str(args, "dir"), limit) {
        Ok(s) => s,
        Err(m) => return tool_error(&m),
    };
    let mut text = if sessions.is_empty() {
        "No local Claude Code or Codex sessions found.".to_string()
    } else {
        let mut lines = vec![format!("Discovered {} local sessions:", sessions.len())];
        for (i, s) in sessions.iter().enumerate() {
            lines.push(format!(
                "{}. [{}] {} ({} bytes) — {}",
                i + 1,
                s.source.label(),
                s.session_id,
                s.size_bytes,
                s.path.display()
            ));
        }
        lines.join("\n")
    };
    if text.is_empty() {
        text = "No local sessions found.".to_string();
    }
    let items: Vec<Value> = sessions
        .iter()
        .map(|s| {
            json!({
                "path": s.path.to_string_lossy(),
                "source": s.source.label(),
                "dialect": s.dialect,
                "session_id": s.session_id,
                "project": s.project,
                "size_bytes": s.size_bytes,
                "modified_unix_secs": s.modified_unix_secs
            })
        })
        .collect();
    tool_ok(text, json!({"count": items.len(), "sessions": items}), None)
}

fn looks_like_plain_otlp_trace(text: &str) -> bool {
    text.contains("\"resourceSpans\"")
        && !text.contains("\"resourceLogs\"")
        && !text.contains("openinference.span.kind")
        && !text.contains("llm.model_name")
        && !text.contains("gen_ai.")
}

fn parse_session_text(text: &str, dialect: &str) -> Result<AgentRun, String> {
    if dialect == "auto" {
        if text.contains("\"resourceSpans\"") && !text.contains("\"resourceLogs\"") {
            let spans = telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?;
            telorama_ingest::parse_session_auto(None, Some(text), &spans).map_err(|e| e.to_string())
        } else {
            telorama_ingest::parse_session_auto(Some(text), None, &[]).map_err(|e| e.to_string())
        }
    } else {
        match dialect {
            "genai" | "openinference" => {
                let spans = telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?;
                if dialect == "genai" {
                    telorama_ingest::parse_genai_session(&spans).map_err(|e| e.to_string())
                } else {
                    telorama_ingest::parse_openinference_session(&spans).map_err(|e| e.to_string())
                }
            }
            "claude_code_jsonl" => {
                telorama_ingest::parse_claude_code_jsonl(text).map_err(|e| e.to_string())
            }
            "codex_jsonl" => telorama_ingest::parse_codex_jsonl(text).map_err(|e| e.to_string()),
            "claude_code" => {
                telorama_ingest::parse_claude_code_session(text, &[]).map_err(|e| e.to_string())
            }
            "codex" => telorama_ingest::parse_codex_session(text, &[]).map_err(|e| e.to_string()),
            other => Err(format!("unknown dialect {other:?}")),
        }
    }
}

fn tool_inspect_latest_session(args: &Value) -> Value {
    let mode = arg_str(args, "mode").unwrap_or("agent");
    if !matches!(mode, "agent" | "token_burn") {
        return tool_error(&format!(
            "unknown mode {mode:?}: expected agent or token_burn"
        ));
    }
    let theme = match parse_theme_arg(args) {
        Ok(t) => t,
        Err(m) => return tool_error(&m),
    };
    let path_str = match arg_str(args, "path") {
        Some(p) => p.to_string(),
        None => {
            let sessions = match discover_sessions_in(arg_str(args, "dir"), 1) {
                Ok(s) => s,
                Err(m) => return tool_error(&m),
            };
            let Some(latest) = sessions.into_iter().next() else {
                return tool_error("no local agent sessions found");
            };
            latest.path.to_string_lossy().into_owned()
        }
    };
    let meta = match std::fs::metadata(&path_str) {
        Ok(m) => m,
        Err(e) => return tool_error(&format!("cannot stat {path_str}: {e}")),
    };
    if meta.len() > MAX_SESSION_FILE_BYTES {
        return tool_error(&format!(
            "session file {} is {} bytes, above the {} byte MCP limit",
            path_str,
            meta.len(),
            MAX_SESSION_FILE_BYTES
        ));
    }
    let text = match std::fs::read_to_string(&path_str) {
        Ok(t) => t,
        Err(e) => return tool_error(&format!("cannot read {path_str}: {e}")),
    };
    let run = match parse_session_text(&text, "auto") {
        Ok(r) => r,
        Err(m) => return tool_error(&m),
    };
    let scene = match if mode == "token_burn" {
        token_burn_scene(&run, "telorama-mcp", theme)
    } else {
        telorama_scene::agent_scene(&run, "telorama-mcp", theme)
    } {
        Ok(s) => s,
        Err(m) => return tool_error(&m),
    };
    let findings = investigate(&[], Some(&run), scene.context.range.seconds());
    let data = telorama_svg::SceneData {
        spans: &[],
        stacks: &[],
        agent_run: Some(&run),
        agent_state: &[],
        findings: &findings,
    };
    let svg = match telorama_svg::render_scene_with_data(&scene, &data) {
        Ok(s) => s,
        Err(e) => return tool_error(&e.to_string()),
    };
    let inputs = Inputs {
        spans: Vec::new(),
        stacks: Vec::new(),
        run: Some(run.clone()),
        state: Vec::new(),
    };
    let mut summary = format!(
        "{} ({}, {} mode). {} SVG {} bytes, fnv1a64 {}.",
        scene.title,
        run.dialect,
        mode,
        scene.headline,
        svg.len(),
        content_hash(svg.as_bytes())
    );
    summary.push_str(&findings_text(&findings));
    let mut structured = scene_summary(&scene, &inputs, &svg);
    structured["session_path"] = json!(path_str);
    structured["dialect"] = json!(run.dialect);
    structured["mode"] = json!(mode);
    structured["investigation"] = serde_json::to_value(&findings).expect("findings must serialize");
    tool_ok(summary, structured, Some(json!({"telorama/svg": svg})))
}

fn tool_diff_telemetry(args: &Value) -> Value {
    let Some(before) = arg_str(args, "before") else {
        return tool_error("missing required argument: before");
    };
    let Some(after) = arg_str(args, "after") else {
        return tool_error("missing required argument: after");
    };
    let dialect = arg_str(args, "dialect").unwrap_or("auto");
    let before_label = arg_str(args, "before_label").unwrap_or("before");
    let after_label = arg_str(args, "after_label").unwrap_or("after");
    let theme = match parse_theme_arg(args) {
        Ok(t) => t,
        Err(m) => return tool_error(&m),
    };

    let (kind, has_regression, headline, reg_count, diff_val, svg) = if dialect == "auto" {
        let b_trace = looks_like_plain_otlp_trace(before);
        let a_trace = looks_like_plain_otlp_trace(after);
        if b_trace != a_trace {
            return tool_error(
                "cannot diff a plain OTLP trace export against an agent session export",
            );
        }
        if b_trace {
            let b_spans = match telorama_ingest::parse_otlp_traces(before) {
                Ok(s) => s,
                Err(e) => return tool_error(&e.to_string()),
            };
            let a_spans = match telorama_ingest::parse_otlp_traces(after) {
                Ok(s) => s,
                Err(e) => return tool_error(&e.to_string()),
            };
            let diff = match diff_traces(&b_spans, &a_spans) {
                Ok(d) => d,
                Err(m) => return tool_error(&m),
            };
            let svg = telorama_svg::render_trace_diff(&diff, before_label, after_label, theme);
            (
                "otlp_traces",
                diff.has_regression,
                diff.headline.clone(),
                diff.regressions.len(),
                serde_json::to_value(&diff).expect("trace diff must serialize"),
                svg,
            )
        } else {
            let b_run = match parse_session_text(before, "auto") {
                Ok(r) => r,
                Err(m) => return tool_error(&m),
            };
            let a_run = match parse_session_text(after, "auto") {
                Ok(r) => r,
                Err(m) => return tool_error(&m),
            };
            let diff = match diff_sessions(&b_run, &a_run) {
                Ok(d) => d,
                Err(m) => return tool_error(&m),
            };
            let svg = telorama_svg::render_session_diff(&diff, before_label, after_label, theme);
            (
                "agent_sessions",
                diff.has_regression,
                diff.headline.clone(),
                diff.regressions.len(),
                serde_json::to_value(&diff).expect("session diff must serialize"),
                svg,
            )
        }
    } else {
        let b_run = match parse_session_text(before, dialect) {
            Ok(r) => r,
            Err(m) => return tool_error(&m),
        };
        let a_run = match parse_session_text(after, dialect) {
            Ok(r) => r,
            Err(m) => return tool_error(&m),
        };
        let diff = match diff_sessions(&b_run, &a_run) {
            Ok(d) => d,
            Err(m) => return tool_error(&m),
        };
        let svg = telorama_svg::render_session_diff(&diff, before_label, after_label, theme);
        (
            "agent_sessions",
            diff.has_regression,
            diff.headline.clone(),
            diff.regressions.len(),
            serde_json::to_value(&diff).expect("session diff must serialize"),
            svg,
        )
    };

    let svg_hash = content_hash(svg.as_bytes());
    let summary = format!(
        "{headline} ({reg_count} regressions, SVG {} bytes, fnv1a64 {svg_hash}).",
        svg.len()
    );
    tool_ok(
        summary,
        json!({
            "kind": kind,
            "has_regression": has_regression,
            "headline": headline,
            "diff": diff_val,
            "svg_bytes": svg.len(),
            "svg_fnv1a64": svg_hash
        }),
        Some(json!({"telorama/svg": svg})),
    )
}

fn tool_detail(args: &Value) -> Value {
    let scene = match parse_scene_arg(args) {
        Ok(s) => s,
        Err(result) => return result,
    };
    let inputs = match build_inputs(args) {
        Ok(i) => i,
        Err(m) => return tool_error(&m),
    };
    let Some(index) = args
        .get("panel_index")
        .and_then(Value::as_u64)
        .map(|i| i as usize)
    else {
        return tool_error("missing required argument: panel_index");
    };
    let Some(panel) = scene.panels.get(index) else {
        return tool_error(&format!(
            "panel_index {index} is out of range: the scene has {} panels",
            scene.panels.len()
        ));
    };
    let detail = panel_detail(&scene, &inputs, panel);
    tool_ok(
        format!(
            "Panel {index} ({}) of {}: derived detail in structuredContent.",
            panel.type_name(),
            scene.title
        ),
        detail,
        None,
    )
}

/// The spans a panel reads: the data entry's trace when it names one,
/// the whole set otherwise. The same rule the renderer uses.
fn dataset(scene: &Scene, spans: &[Span], data_id: &str) -> Vec<Span> {
    let entry = scene.data.iter().find(|d| d.id == data_id);
    match entry.and_then(|e| e.source.trace_id.as_deref()) {
        Some(trace_id) => spans
            .iter()
            .filter(|s| s.trace_id == trace_id)
            .cloned()
            .collect(),
        None => spans.to_vec(),
    }
}

fn trace_id_of<'a>(scene: &'a Scene, data_id: &str) -> Option<&'a str> {
    scene
        .data
        .iter()
        .find(|d| d.id == data_id)
        .and_then(|e| e.source.trace_id.as_deref())
}

fn flame_tree_for(scene: &Scene, inputs: &Inputs, data_id: &str) -> telorama_scene::FlameNode {
    match trace_id_of(scene, data_id) {
        Some(trace_id) => flame_from_spans(&inputs.spans, trace_id),
        None => flame_tree(&inputs.stacks),
    }
}

fn red_json(stats: &telorama_scene::RedStats) -> Value {
    json!({
        "service": stats.service,
        "calls": stats.calls,
        "errors": stats.errors,
        "error_ratio": stats.error_ratio,
        "rate_per_sec": stats.rate_per_sec,
        "p50_nanos": stats.p50_nanos,
        "p95_nanos": stats.p95_nanos,
        "p99_nanos": stats.p99_nanos,
        "basis": stats.basis
    })
}

fn scene_summary(scene: &Scene, inputs: &Inputs, svg: &str) -> Value {
    let panels: Vec<Value> = scene
        .panels
        .iter()
        .map(|p| panel_summary(scene, inputs, p))
        .collect();
    json!({
        "title": scene.title,
        "headline": scene.headline,
        "panels": panels,
        "provenance": {
            "generated_by": scene.context.provenance.generated_by,
            "question": scene.context.provenance.question
        },
        "window": {
            "from_unix_ms": scene.context.range.from_unix_ms,
            "to_unix_ms": scene.context.range.to_unix_ms
        },
        "svg_bytes": svg.len(),
        "svg_fnv1a64": content_hash(svg.as_bytes())
    })
}

/// Compact per-panel figures for structuredContent: enough for the
/// model to reason about the scene, small enough to stay in context.
fn panel_summary(scene: &Scene, inputs: &Inputs, panel: &Panel) -> Value {
    let window = scene.context.range.seconds();
    match panel {
        Panel::Waterfall { data, .. } => {
            let tid = trace_id_of(scene, data).unwrap_or("");
            json!({
                "type": "waterfall",
                "spans": waterfall_rows(&inputs.spans, tid).len(),
                "critical_path_spans": critical_path(&inputs.spans, tid).len()
            })
        }
        Panel::Stat { stat, service, .. } => {
            json!({"type": "stat", "stat": stat.name(), "service": service})
        }
        Panel::RedRow { data, .. } => {
            let red = red_by_service(&dataset(scene, &inputs.spans, data), window);
            let worst = red.iter().map(|r| r.error_ratio).fold(0.0f64, f64::max);
            json!({"type": "red_row", "services": red.len(), "worst_error_ratio": worst})
        }
        Panel::Sankey { data, residual } => {
            let flow = sankey_flow(&dataset(scene, &inputs.spans, data), residual);
            json!({
                "type": "sankey",
                "stages": flow.stages,
                "nodes": flow.nodes.len(),
                "links": flow.links.len(),
                "residual_spans": flow.residual_spans
            })
        }
        Panel::Flame { data, .. } => {
            let mut tree = flame_tree_for(scene, inputs, data);
            let summary =
                json!({"type": "flame", "total": tree.value, "top_frames": tree.children.len()});
            telorama_scene::dismantle_flame_tree(&mut tree);
            summary
        }
        Panel::Heatmap { data, .. } => {
            let grid = heatmap_grid(
                &dataset(scene, &inputs.spans, data),
                scene.context.range,
                bucket_edges(scene, data),
                24,
            );
            json!({
                "type": "heatmap",
                "busiest_cell": grid.max_count,
                "outside_window": grid.outside_window,
                "exemplar_trace": grid.exemplar.as_ref().map(|e| e.trace_id.clone())
            })
        }
        Panel::ServiceMap { data, .. } => {
            let graph = service_graph(&dataset(scene, &inputs.spans, data), window);
            json!({"type": "service_map", "nodes": graph.nodes.len(), "edges": graph.edges.len()})
        }
        Panel::AgentRun { .. } => match &inputs.run {
            Some(run) => json!({
                "type": "agent_run",
                "turns": run.turns.len(),
                "input_tokens": run.turns.iter().map(|t| t.input_tokens).sum::<u64>(),
                "output_tokens": run.turns.iter().map(|t| t.output_tokens).sum::<u64>(),
                "cost_usd": run.turns.iter().map(|t| t.cost_usd).sum::<f64>(),
                "priced": run.pricing.is_some()
            }),
            None => json!({"type": "agent_run", "turns": 0}),
        },
        Panel::AgentState { .. } => json!({
            "type": "agent_state",
            "entries": inputs.state.len(),
            "waiting": inputs.state.iter().filter(|e| e.waiting_on.is_some()).count()
        }),
        Panel::TokenBurn { .. } => match &inputs.run {
            Some(run) => {
                let input: u64 = run.turns.iter().map(|t| t.input_tokens).sum();
                let cache_read: u64 = run.turns.iter().map(|t| t.cache_read_tokens).sum();
                let cache_creation: u64 = run.turns.iter().map(|t| t.cache_creation_tokens).sum();
                let output: u64 = run.turns.iter().map(|t| t.output_tokens).sum();
                let prompt = input
                    .saturating_add(cache_read)
                    .saturating_add(cache_creation);
                let cache_hit_ratio = if prompt > 0 {
                    cache_read as f64 / prompt as f64
                } else {
                    0.0
                };
                json!({
                    "type": "token_burn",
                    "turns": run.turns.len(),
                    "input_tokens": input,
                    "cache_read_tokens": cache_read,
                    "cache_creation_tokens": cache_creation,
                    "output_tokens": output,
                    "cache_hit_ratio": cache_hit_ratio,
                    "cost_usd": run.turns.iter().fold(0.0f64, |acc, t| telorama_scene::add_costs(acc, t.cost_usd))
                })
            }
            None => json!({"type": "token_burn", "turns": 0}),
        },
    }
}

fn bucket_edges<'a>(scene: &'a Scene, data_id: &str) -> &'a [f64] {
    scene
        .data
        .iter()
        .find(|d| d.id == data_id)
        .and_then(|e| e.source.buckets.as_deref())
        .unwrap_or(&[])
}

/// Full derived detail for one panel, for the view's drill-down.
fn panel_detail(scene: &Scene, inputs: &Inputs, panel: &Panel) -> Value {
    let window = scene.context.range.seconds();
    match panel {
        Panel::Waterfall { data, .. } => {
            let tid = trace_id_of(scene, data).unwrap_or("");
            let set = dataset(scene, &inputs.spans, data);
            let origin = set.iter().map(|s| s.start_unix_nano).min().unwrap_or(0);
            let rows: Vec<Value> = waterfall_rows(&inputs.spans, tid)
                .iter()
                .map(|row| {
                    // The row names its own occurrence, so
                    // the detail reports the copy its figures
                    // came from (INV-89).
                    let span = &inputs.spans[row.span_index];
                    json!({
                        "span_id": row.span_id,
                        "name": span.name.clone(),
                        "service": span.service.clone(),
                        "depth": row.depth,
                        "start_offset_nanos": span.start_unix_nano.saturating_sub(origin),
                        "duration_nanos": span.duration_nanos(),
                        "self_time_nanos": row.self_time_nanos,
                        "is_error": span.is_error
                    })
                })
                .collect();
            json!({
                "type": "waterfall",
                "trace_id": tid,
                "rows": rows,
                "critical_path": critical_path(&inputs.spans, tid)
            })
        }
        Panel::Stat {
            data,
            stat,
            service,
            ..
        } => {
            let mut set = dataset(scene, &inputs.spans, data);
            if let Some(want) = service {
                set.retain(|s| &s.service == want);
            }
            let durations: Vec<i64> = set.iter().map(|s| s.duration_nanos()).collect();
            let calls = set.len() as u64;
            let errors = set.iter().filter(|s| s.is_error).count() as u64;
            let mut out = json!({
                "type": "stat",
                "stat": stat.name(),
                "service": service,
                "spans": calls,
                "errors": errors
            });
            match stat {
                StatKind::Count => out["value"] = json!(calls),
                StatKind::Rate => {
                    out["value"] = json!(if window > 0.0 {
                        calls as f64 / window
                    } else {
                        0.0
                    })
                }
                StatKind::ErrorRatio => {
                    out["value"] = json!(if calls > 0 {
                        errors as f64 / calls as f64
                    } else {
                        0.0
                    })
                }
                StatKind::Last => {
                    out["value_nanos"] = json!(
                        set.iter()
                            .max_by_key(|s| s.end_unix_nano)
                            .map(|s| s.duration_nanos())
                    )
                }
                _ => {
                    out["value_nanos"] = json!(percentile_nanos(
                        &durations,
                        stat.percentile().unwrap_or(95)
                    ))
                }
            }
            out
        }
        Panel::RedRow { data, .. } => {
            let red = red_by_service(&dataset(scene, &inputs.spans, data), window);
            json!({
                "type": "red_row",
                "rows": red.iter().map(red_json).collect::<Vec<_>>()
            })
        }
        Panel::Sankey { data, residual } => {
            let flow = sankey_flow(&dataset(scene, &inputs.spans, data), residual);
            json!({
                "type": "sankey",
                "stages": flow.stages,
                "nodes": flow.nodes.iter().map(|n| json!({
                    "stage": n.stage,
                    "service": n.service,
                    "spans": n.value,
                    "outflow": n.outflow,
                    "residual": n.residual
                })).collect::<Vec<_>>(),
                "links": flow.links.iter().map(|l| json!({
                    "from_stage": l.from_stage,
                    "from": l.from_service,
                    "from_residual": l.from_residual,
                    "to_stage": l.to_stage,
                    "to": l.to_service,
                    "spans": l.value
                })).collect::<Vec<_>>(),
                "residual_spans": flow.residual_spans
            })
        }
        Panel::Flame { data, .. } => {
            let mut tree = flame_tree_for(scene, inputs, data);
            let frames: Vec<Value> = tree
                .children
                .iter()
                .map(|child| {
                    json!({
                        "name": child.name,
                        "value": child.value,
                        "share": if tree.value > 0 {
                            child.value as f64 / tree.value as f64
                        } else {
                            0.0
                        }
                    })
                })
                .collect();
            let detail = json!({"type": "flame", "total": tree.value, "frames": frames});
            telorama_scene::dismantle_flame_tree(&mut tree);
            detail
        }
        Panel::Heatmap { data, .. } => {
            let grid = heatmap_grid(
                &dataset(scene, &inputs.spans, data),
                scene.context.range,
                bucket_edges(scene, data),
                24,
            );
            json!({
                "type": "heatmap",
                "columns": grid.columns,
                "rows": grid.rows.iter().map(|row| json!({
                    "upper_edge_seconds": row.upper_edge_seconds,
                    "total": row.total,
                    "counts": row.counts
                })).collect::<Vec<_>>(),
                "outside_window": grid.outside_window,
                "exemplar": grid.exemplar.as_ref().map(|e| json!({
                    "trace_id": e.trace_id,
                    "span_id": e.span_id,
                    "service": e.service,
                    "name": e.name,
                    "duration_nanos": e.duration_nanos
                }))
            })
        }
        Panel::ServiceMap { data, .. } => {
            let graph = service_graph(&dataset(scene, &inputs.spans, data), window);
            json!({
                "type": "service_map",
                "nodes": graph.nodes.iter().map(red_json).collect::<Vec<_>>(),
                "edges": graph.edges.iter().map(|e| json!({
                    "from": e.from,
                    "to": e.to,
                    "calls": e.calls,
                    "errors": e.errors,
                    "p50_nanos": e.p50_nanos,
                    "p99_nanos": e.p99_nanos
                })).collect::<Vec<_>>()
            })
        }
        Panel::AgentRun { .. } => json!({
            "type": "agent_run",
            "run": inputs.run.as_ref().map(|r| serde_json::to_value(r).expect("the run model must serialize"))
        }),
        Panel::AgentState { .. } => json!({
            "type": "agent_state",
            "state": serde_json::to_value(&inputs.state).expect("the state model must serialize")
        }),
        Panel::TokenBurn { .. } => {
            let mut running = 0.0f64;
            let turns = inputs
                .run
                .as_ref()
                .map(|r| {
                    r.turns
                        .iter()
                        .enumerate()
                        .map(|(i, t)| {
                            running = telorama_scene::add_costs(running, t.cost_usd.max(0.0));
                            json!({
                                "turn": i + 1,
                                "prompt_id": t.prompt_id,
                                "input_tokens": t.input_tokens,
                                "cache_read_tokens": t.cache_read_tokens,
                                "cache_creation_tokens": t.cache_creation_tokens,
                                "output_tokens": t.output_tokens,
                                "cost_usd": t.cost_usd,
                                "cumulative_cost_usd": running
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            json!({
                "type": "token_burn",
                "turns": turns
            })
        }
    }
}
