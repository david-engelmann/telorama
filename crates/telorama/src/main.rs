//! The telorama command line tool.
//!
//! Covers both schema-backed scene authoring (`inspect`, `validate`,
//! `render`, `render-html`, `schema`), local session discovery
//! (`sessions`, `mcp-config`), and zero-config one-liner commands
//! (`trace`, `map`, `sankey`, `heatmap`, `profile`, `agent`, `incident`,
//! `session`, `frames`) across OTLP traces, folded profiles, and six
//! agent session formats (`claude_code`, `codex`, `claude_code_jsonl`,
//! `codex_jsonl`, `genai`, `openinference`, or `auto`).

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

fn usage() -> &'static str {
    concat!(
        "telorama ",
        env!("CARGO_PKG_VERSION"),
        " - deterministic OpenTelemetry visualization engine\n\n",
        "Zero-config commands (--out defaults to stdout; use --out - for stdout):\n",
        "  telorama trace <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]\n",
        "  telorama map <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]\n",
        "  telorama sankey <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]\n",
        "  telorama heatmap <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]\n",
        "  telorama profile <stacks.txt> [--out <out.svg|out.html|->] [--sample-type <type>] [--theme light|dark] [--html]\n",
        "  telorama agent (<session-file> | --latest [--dir <path>]) [--spans <spans.json>] [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--fail-over-usd <usd>] [--out <out.svg|out.html|->] [--theme light|dark] [--html] [--frames | --burn]\n",
        "  telorama diff <before> <after> [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--out <out.svg|out.html|out.json|->] [--theme light|dark] [--html] [--json] [--fail-on-regression]\n",
        "  telorama share <input> [--spans <spans.json>] [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--fail-over-usd <usd>] [--mode auto|incident|trace|map|sankey|heatmap|agent|token_burn|profile] --out <dir> [--base-url <url>]\n",
        "  telorama incident --traces <traces.json> [--session-logs <logs>] [--session-spans <spans.json>] [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--theme light|dark] [--out <scene.json>] [--render <out.svg|out.html|->] [--html]\n\n",
        "Discovery & setup:\n",
        "  telorama sessions [--limit <N>] [--dir <path>] [--json]\n",
        "  telorama mcp-config [claude-code|claude-desktop|codex|cursor]\n\n",
        "Scene & session pipeline:\n",
        "  telorama inspect <traces.json>\n",
        "  telorama validate <scene.json>\n",
        "  telorama render --scene <scene.json> [--traces <traces.json>] [--profile <stacks.txt>] [--session-logs <logs>] [--session-spans <spans.json>] [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--state <state.json>] [--theme light|dark] --out <scene.svg|->\n",
        "  telorama render-html --scene <scene.json> [...] [--theme light|dark] --out <scene.html|->\n",
        "  telorama session (--logs <logs> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>]\n",
        "  telorama frames (--logs <logs> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--theme light|dark] --out <frames.jsonl> [--html <framebook.html>]\n",
        "  telorama schema\n\n",
        "Dialects: auto, claude_code, codex, claude_code_jsonl, codex_jsonl, genai, openinference\n",
        "Options: -h, --help | -V, --version"
    )
}

/// Escape a string for HTML element content and attribute values (INV-88).
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn parse_theme_str(raw: &str) -> Result<telorama_scene::Theme, String> {
    match raw {
        "light" => Ok(telorama_scene::Theme::Light),
        "dark" => Ok(telorama_scene::Theme::Dark),
        other => Err(format!("unknown theme {other:?}: expected light or dark")),
    }
}

fn wants_html(out_path: Option<&str>, html_flag: bool) -> bool {
    html_flag || out_path.is_some_and(|p| p != "-" && (p.ends_with(".html") || p.ends_with(".htm")))
}

/// The combined span set for a command that takes traces and a
/// session (INV-85 / INV-89).
fn combined_spans(
    spans: &[telorama_scene::Span],
    session_spans: Vec<telorama_scene::Span>,
) -> Vec<telorama_scene::Span> {
    telorama_scene::unique_spans(spans.iter().cloned().chain(session_spans).collect())
}

fn cmd_inspect(path: &str) -> Result<String, String> {
    let text = read_file(path)?;
    let spans = telorama_ingest::parse_otlp_traces(&text).map_err(|e| e.to_string())?;
    let summary = telorama_ingest::summarize(&spans);
    let mut out = String::new();
    out.push_str(&format!("spans: {}\n", summary.span_count));
    out.push_str(&format!("traces: {}\n", summary.trace_count));
    out.push_str(&format!(
        "window: {} .. {}\n",
        telorama_svg::fmt_time_ms(summary.from_unix_nano / 1_000_000),
        telorama_svg::fmt_time_ms(summary.to_unix_nano / 1_000_000)
    ));
    for service in &summary.services {
        out.push_str(&format!(
            "service {}: {} spans, {} errors\n",
            service.service, service.spans, service.errors
        ));
    }
    Ok(out)
}

fn cmd_validate(path: &str) -> Result<String, String> {
    let text = read_file(path)?;
    match telorama_scene::parse_scene(&text) {
        Ok(scene) => Ok(format!(
            "valid: {} ({} panels, {} data sources)\n",
            scene.title,
            scene.panels.len(),
            scene.data.len()
        )),
        Err(errors) => {
            let mut out = String::new();
            for e in &errors {
                out.push_str(&format!("{e}\n"));
            }
            Err(out.trim_end().to_string())
        }
    }
}

fn flag<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    let mut value = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            let v = args
                .get(i + 1)
                .ok_or_else(|| format!("missing value for {name}"))?;
            value = Some(v.as_str());
            i += 2;
        } else {
            i += 1;
        }
    }
    Ok(value)
}

fn has_bool_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn check_allowed_flags(
    args: &[String],
    cmd: &str,
    value_flags: &[&str],
    bool_flags: &[&str],
) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if value_flags.contains(&a) {
            if i + 1 >= args.len() {
                return Err(format!("missing value for {a}\n{}", usage()));
            }
            i += 2;
        } else if bool_flags.contains(&a) {
            i += 1;
        } else {
            return Err(format!("unknown {cmd} argument {a:?}\n{}", usage()));
        }
    }
    Ok(())
}

fn all_flag_values<'a>(args: &'a [String], name: &str) -> Result<Vec<&'a str>, String> {
    let mut values = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            let v = args
                .get(i + 1)
                .ok_or_else(|| format!("missing value for {name}"))?;
            values.push(v.as_str());
            i += 2;
        } else {
            i += 1;
        }
    }
    Ok(values)
}

fn parse_ingest_options(args: &[String]) -> Result<telorama_ingest::IngestOptions, String> {
    let mut cost_attributes = Vec::new();
    for raw in all_flag_values(args, "--cost-attr")? {
        for part in raw.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                return Err("empty --cost-attr value".to_string());
            }
            cost_attributes.push(trimmed.to_string());
        }
    }
    let prices = match flag(args, "--prices")? {
        Some(path) => {
            let text = read_file(path)?;
            Some(telorama_ingest::PriceTable::from_json(&text).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    Ok(telorama_ingest::IngestOptions {
        cost_attributes,
        prices,
    })
}

fn parse_fail_over_usd(args: &[String]) -> Result<Option<f64>, String> {
    match flag(args, "--fail-over-usd")? {
        Some(raw) => {
            let val: f64 = raw.parse().map_err(|_| {
                format!("invalid --fail-over-usd value {raw:?}: expected non-negative number")
            })?;
            if !val.is_finite() || val < 0.0 {
                return Err(format!(
                    "invalid --fail-over-usd value {raw:?}: expected finite non-negative USD ceiling"
                ));
            }
            Ok(Some(val))
        }
        None => Ok(None),
    }
}

/// Build an agent run from a session export in the named dialect (or auto-detect).
fn parse_session(
    logs_path: Option<&str>,
    spans_path: Option<&str>,
    dialect: &str,
    options: &telorama_ingest::IngestOptions,
) -> Result<(telorama_scene::AgentRun, Vec<telorama_scene::Span>), String> {
    let spans_text = match spans_path {
        Some(path) => Some(read_file(path)?),
        None => None,
    };
    let spans = match &spans_text {
        Some(text) => telorama_ingest::parse_otlp_traces(text).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    let logs_text = match logs_path {
        Some(path) => Some(read_file(path)?),
        None => None,
    };
    let resolved = if dialect == "auto" {
        telorama_ingest::detect_session_dialect(logs_text.as_deref(), spans_text.as_deref())
            .map_err(|e| e.to_string())?
    } else {
        dialect
    };
    let run = match resolved {
        "genai" | "openinference" => {
            if spans_path.is_none() {
                return Err(format!("session --dialect {resolved} needs --spans"));
            }
            match resolved {
                "genai" => telorama_ingest::parse_genai_session_with_options(&spans, options)
                    .map_err(|e| e.to_string())?,
                _ => telorama_ingest::parse_openinference_session_with_options(&spans, options)
                    .map_err(|e| e.to_string())?,
            }
        }
        "claude_code_jsonl" => {
            let text = logs_text
                .as_deref()
                .ok_or_else(|| "session --dialect claude_code_jsonl needs --logs".to_string())?;
            telorama_ingest::parse_claude_code_jsonl_with_options(text, options)
                .map_err(|e| e.to_string())?
        }
        "codex_jsonl" => {
            let text = logs_text
                .as_deref()
                .ok_or_else(|| "session --dialect codex_jsonl needs --logs".to_string())?;
            telorama_ingest::parse_codex_jsonl_with_options(text, options)
                .map_err(|e| e.to_string())?
        }
        "claude_code" | "codex" => {
            let text = logs_text
                .as_deref()
                .ok_or_else(|| "session needs --logs for the log dialects".to_string())?;
            match resolved {
                "claude_code" => telorama_ingest::parse_claude_code_session(text, &spans)
                    .map_err(|e| e.to_string())?,
                _ => telorama_ingest::parse_codex_session_with_options(text, &spans, options)
                    .map_err(|e| e.to_string())?,
            }
        }
        other => {
            return Err(format!(
                "unknown dialect {other:?}: expected auto, claude_code, codex, claude_code_jsonl, codex_jsonl, genai, or openinference"
            ));
        }
    };
    Ok((run, spans))
}

fn write_text_output(mut out_text: String, out_path: Option<&str>) -> Result<String, String> {
    match out_path {
        None | Some("-") => {
            if !out_text.ends_with('\n') {
                out_text.push('\n');
            }
            Ok(out_text)
        }
        Some(path) => {
            std::fs::write(path, &out_text).map_err(|e| format!("cannot write {path}: {e}"))?;
            Ok(format!(
                "wrote {} ({} bytes, fnv1a64 {})\n",
                path,
                out_text.len(),
                telorama_scene::content_hash(out_text.as_bytes())
            ))
        }
    }
}

fn write_rendered_scene(
    scene: &telorama_scene::Scene,
    data: &telorama_svg::SceneData<'_>,
    out_path: Option<&str>,
    html: bool,
) -> Result<String, String> {
    let svg = telorama_svg::render_scene_with_data(scene, data).map_err(|e| e.to_string())?;
    let out_text = if html {
        telorama_svg::standalone_html_themed(
            &scene.title,
            &svg,
            &telorama_svg::palette_for(scene.theme),
        )
    } else {
        svg
    };
    write_text_output(out_text, out_path)
}

const RENDER_FLAGS: [&str; 11] = [
    "--scene",
    "--traces",
    "--profile",
    "--session-logs",
    "--session-spans",
    "--dialect",
    "--cost-attr",
    "--prices",
    "--state",
    "--theme",
    "--out",
];

fn cmd_render(args: &[String]) -> Result<String, String> {
    cmd_render_like(args, false)
}

fn cmd_render_html(args: &[String]) -> Result<String, String> {
    cmd_render_like(args, true)
}

fn cmd_render_like(args: &[String], html: bool) -> Result<String, String> {
    check_allowed_flags(args, "render", &RENDER_FLAGS, &["--html"])?;
    let ingest_options = parse_ingest_options(args)?;
    let (Some(scene_path), Some(out_path)) = (flag(args, "--scene")?, flag(args, "--out")?) else {
        return Err(format!("render needs --scene and --out\n{}", usage()));
    };
    let scene_text = read_file(scene_path)?;
    let mut scene = telorama_scene::parse_scene(&scene_text).map_err(|errors| {
        errors
            .iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    if let Some(theme_raw) = flag(args, "--theme")? {
        scene.theme = parse_theme_str(theme_raw)?;
    }
    let spans = match flag(args, "--traces")? {
        Some(path) => {
            telorama_ingest::parse_otlp_traces(&read_file(path)?).map_err(|e| e.to_string())?
        }
        None => Vec::new(),
    };
    let stacks = match flag(args, "--profile")? {
        Some(path) => {
            telorama_ingest::parse_folded_stacks(&read_file(path)?).map_err(|e| e.to_string())?
        }
        None => Vec::new(),
    };
    let logs_flag = flag(args, "--session-logs")?;
    let spans_flag = flag(args, "--session-spans")?;
    let mut session_spans: Vec<telorama_scene::Span> = Vec::new();
    let run = if logs_flag.is_some() || spans_flag.is_some() {
        let (run, spans) = parse_session(
            logs_flag,
            spans_flag,
            flag(args, "--dialect")?.unwrap_or("auto"),
            &ingest_options,
        )?;
        session_spans = spans;
        Some(run)
    } else {
        None
    };
    let state = match flag(args, "--state")? {
        Some(path) => {
            telorama_ingest::parse_agent_state(&read_file(path)?).map_err(|e| e.to_string())?
        }
        None => Vec::new(),
    };
    let finding_spans = combined_spans(&spans, session_spans);
    let findings =
        telorama_scene::investigate(&finding_spans, run.as_ref(), scene.context.range.seconds());
    let data = telorama_svg::SceneData {
        spans: &spans,
        stacks: &stacks,
        agent_run: run.as_ref(),
        agent_state: &state,
        findings: &findings,
    };
    write_rendered_scene(
        &scene,
        &data,
        Some(out_path),
        html || has_bool_flag(args, "--html"),
    )
}

const INCIDENT_FLAGS: [&str; 9] = [
    "--traces",
    "--session-logs",
    "--session-spans",
    "--dialect",
    "--cost-attr",
    "--prices",
    "--theme",
    "--out",
    "--render",
];

fn cmd_incident(args: &[String]) -> Result<String, String> {
    check_allowed_flags(args, "incident", &INCIDENT_FLAGS, &["--html"])?;
    let ingest_options = parse_ingest_options(args)?;
    let Some(traces_path) = flag(args, "--traces")? else {
        return Err(format!("incident needs --traces\n{}", usage()));
    };
    let theme = match flag(args, "--theme")? {
        Some(raw) => parse_theme_str(raw)?,
        None => telorama_scene::Theme::Light,
    };
    let spans =
        telorama_ingest::parse_otlp_traces(&read_file(traces_path)?).map_err(|e| e.to_string())?;
    let logs_flag = flag(args, "--session-logs")?;
    let spans_flag = flag(args, "--session-spans")?;
    let mut session_spans: Vec<telorama_scene::Span> = Vec::new();
    let run = if logs_flag.is_some() || spans_flag.is_some() {
        let (run, spans) = parse_session(
            logs_flag,
            spans_flag,
            flag(args, "--dialect")?.unwrap_or("auto"),
            &ingest_options,
        )?;
        session_spans = spans;
        Some(run)
    } else {
        None
    };
    let combined = combined_spans(&spans, session_spans);
    let scene =
        telorama_scene::incident_scene_with_theme(&combined, run.as_ref(), "telorama-cli", theme)?;
    let mut text = serde_json::to_string_pretty(&scene).map_err(|e| e.to_string())?;
    text.push('\n');
    if let Some(out_path) = flag(args, "--out")? {
        std::fs::write(out_path, &text).map_err(|e| format!("cannot write {out_path}: {e}"))?;
    }
    if let Some(render_path) = flag(args, "--render")? {
        let findings =
            telorama_scene::investigate(&combined, run.as_ref(), scene.context.range.seconds());
        let data = telorama_svg::SceneData {
            spans: &combined,
            stacks: &[],
            agent_run: run.as_ref(),
            agent_state: &[],
            findings: &findings,
        };
        let is_html = wants_html(Some(render_path), has_bool_flag(args, "--html"));
        let _ = write_rendered_scene(&scene, &data, Some(render_path), is_html)?;
    }
    Ok(text)
}

fn build_framebook_html(
    session_id: &str,
    theme: telorama_scene::Theme,
    frames_count: usize,
    sections: &str,
) -> String {
    let pal = telorama_svg::palette_for(theme);
    let scheme = match theme {
        telorama_scene::Theme::Light => "light",
        telorama_scene::Theme::Dark => "dark",
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"{scheme}\"><title>Session {} frames</title><style>:root{{color-scheme:{scheme}}}body{{margin:0 auto;max-width:1040px;padding:24px;background:{};color:{};font-family:system-ui,-apple-system,sans-serif}}h1{{font-size:20px;margin:0 0 18px}}section{{margin:0 0 24px;padding:16px;border-radius:10px;border:1px solid {};background:{}}}h2{{margin:0 0 10px;font-size:13px;letter-spacing:.04em;color:{}}}svg{{width:100%;height:auto;display:block}}</style></head>\n<body>\n<h1>Session {} · {} frames</h1>\n{}</body>\n</html>\n",
        escape_html(session_id),
        pal.background,
        pal.ink,
        pal.grid,
        pal.card,
        pal.muted,
        escape_html(session_id),
        frames_count,
        sections
    )
}

const FRAMES_FLAGS: [&str; 8] = [
    "--logs",
    "--spans",
    "--dialect",
    "--cost-attr",
    "--prices",
    "--theme",
    "--out",
    "--html",
];

fn cmd_frames(args: &[String]) -> Result<String, String> {
    check_allowed_flags(args, "frames", &FRAMES_FLAGS, &[])?;
    let ingest_options = parse_ingest_options(args)?;
    let Some(out_path) = flag(args, "--out")? else {
        return Err(format!("frames needs --out\n{}", usage()));
    };
    let theme = match flag(args, "--theme")? {
        Some(raw) => parse_theme_str(raw)?,
        None => telorama_scene::Theme::Light,
    };
    let (run, _) = parse_session(
        flag(args, "--logs")?,
        flag(args, "--spans")?,
        flag(args, "--dialect")?.unwrap_or("auto"),
        &ingest_options,
    )?;
    let frames = telorama_scene::session_frames_with_theme(&run, "telorama-cli", theme);
    if frames.is_empty() {
        return Err("the session has no turns: nothing to frame".to_string());
    }
    let mut jsonl = String::new();
    let mut book = String::new();
    for frame in &frames {
        let data = telorama_svg::SceneData {
            spans: &[],
            stacks: &[],
            agent_run: Some(&frame.run),
            agent_state: &[],
            findings: &frame.findings,
        };
        let svg =
            telorama_svg::render_scene_with_data(&frame.scene, &data).map_err(|e| e.to_string())?;
        let payload = serde_json::json!({
            "frame": frame.index + 1,
            "turns": frame.turns,
            "session_id": run.session_id,
            "scene": frame.scene,
            "findings": frame.findings,
            "svg": svg,
            "svg_fnv1a64": telorama_scene::content_hash(svg.as_bytes()),
        });
        jsonl.push_str(&serde_json::to_string(&payload).map_err(|e| e.to_string())?);
        jsonl.push('\n');
        let book_svg = svg.split('\n').skip(1).collect::<Vec<_>>().join("\n");
        book.push_str(&format!(
            "<section><h2>Frame {} of {} · after turn {}</h2>{}</section>\n",
            frame.index + 1,
            frames.len(),
            frame.turns,
            book_svg
        ));
    }
    std::fs::write(out_path, &jsonl).map_err(|e| format!("cannot write {out_path}: {e}"))?;
    let mut summary = format!("wrote {} frames to {}\n", frames.len(), out_path);
    if let Some(html_path) = flag(args, "--html")? {
        let doc = build_framebook_html(&run.session_id, theme, frames.len(), &book);
        std::fs::write(html_path, &doc).map_err(|e| format!("cannot write {html_path}: {e}"))?;
        summary.push_str(&format!("wrote the framebook to {html_path}\n"));
    }
    Ok(summary)
}

fn cmd_session(args: &[String]) -> Result<String, String> {
    check_allowed_flags(
        args,
        "session",
        &["--logs", "--spans", "--dialect", "--cost-attr", "--prices"],
        &[],
    )?;
    let ingest_options = parse_ingest_options(args)?;
    let (run, _) = parse_session(
        flag(args, "--logs")?,
        flag(args, "--spans")?,
        flag(args, "--dialect")?.unwrap_or("auto"),
        &ingest_options,
    )?;
    let mut out = serde_json::to_string_pretty(&run).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}

fn probe_file_dialect(path: &Path) -> Option<&'static str> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 64 * 1024];
    let n = file.read(&mut buf).ok()?;
    buf.truncate(n);
    let text = String::from_utf8_lossy(&buf);
    telorama_ingest::detect_session_dialect(Some(&text), None).ok()
}

fn resolve_sessions(dir: Option<&str>) -> Result<Vec<telorama_ingest::LocalSession>, String> {
    if let Some(dir_path) = dir {
        let root = Path::new(dir_path);
        if !root.is_dir() {
            return Err(format!("session directory not found: {dir_path}"));
        }
        let mut sessions = telorama_ingest::discover_local_sessions(&[
            telorama_ingest::LocalSessionRoot {
                kind: telorama_ingest::SessionSourceKind::ClaudeCode,
                path: root.to_path_buf(),
            },
            telorama_ingest::LocalSessionRoot {
                kind: telorama_ingest::SessionSourceKind::Codex,
                path: root.to_path_buf(),
            },
        ]);
        sessions.retain_mut(|session| match probe_file_dialect(&session.path) {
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
        return Ok(sessions);
    }
    Ok(telorama_ingest::discover_local_sessions(
        &telorama_ingest::default_session_roots(),
    ))
}

fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn cmd_sessions(args: &[String]) -> Result<String, String> {
    check_allowed_flags(args, "sessions", &["--limit", "--dir"], &["--json"])?;
    let limit = match flag(args, "--limit")? {
        Some(raw) => raw
            .parse::<usize>()
            .map_err(|_| format!("invalid --limit value {raw:?}: expected non-negative integer"))?,
        None => 10,
    };
    let mut sessions = resolve_sessions(flag(args, "--dir")?)?;
    if limit > 0 && sessions.len() > limit {
        sessions.truncate(limit);
    }
    if has_bool_flag(args, "--json") {
        let mut out = serde_json::to_string_pretty(&sessions).map_err(|e| e.to_string())?;
        out.push('\n');
        return Ok(out);
    }
    if sessions.is_empty() {
        return Ok("no local agent sessions found\n".to_string());
    }
    let mut out = String::new();
    for (idx, s) in sessions.iter().enumerate() {
        let modified = if s.modified_unix_secs > 0 {
            telorama_svg::fmt_time_ms(
                i64::try_from(s.modified_unix_secs)
                    .unwrap_or(0)
                    .saturating_mul(1000),
            )
        } else {
            "unknown time".to_string()
        };
        let proj = s
            .project
            .as_deref()
            .map(|p| format!(" [{p}]"))
            .unwrap_or_default();
        out.push_str(&format!(
            "{:>2}. {:<11} {:>8}  {}  {}{}\n    {}\n",
            idx + 1,
            s.source.label(),
            fmt_bytes(s.size_bytes),
            modified,
            s.session_id,
            proj,
            s.path.display()
        ));
    }
    Ok(out)
}

fn mcp_server_json() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "telorama": {
                "command": "telorama-mcp"
            }
        }
    }))
    .expect("static JSON must serialize")
}

fn cmd_mcp_config(args: &[String]) -> Result<String, String> {
    if args.len() > 1 {
        return Err(format!("expected at most one client target\n{}", usage()));
    }
    let codex_toml = "[mcp_servers.telorama]\ncommand = \"telorama-mcp\"\n";
    let server_json = mcp_server_json();
    match args.first().map(|s| s.as_str()) {
        Some("claude-code") => Ok(format!(
            "# CLI registration\nclaude mcp add telorama -- telorama-mcp\n\n# Or commit .mcp.json in your project root\n{server_json}\n"
        )),
        Some("claude-desktop") | Some("cursor") => Ok(format!("{server_json}\n")),
        Some("codex") => Ok(codex_toml.to_string()),
        None => Ok(format!(
            "=== Claude Code ===\nclaude mcp add telorama -- telorama-mcp\n# Or commit .mcp.json:\n{server_json}\n\n=== Claude Desktop (~/.config/claude/claude_desktop_config.json or ~/Library/Application Support/Claude/claude_desktop_config.json) ===\n{server_json}\n\n=== Cursor (~/.cursor/mcp.json or .cursor/mcp.json) ===\n{server_json}\n\n=== Codex (~/.codex/config.toml) ===\n{codex_toml}"
        )),
        Some(other) => Err(format!(
            "unknown mcp-config client {other:?}: expected claude-code, claude-desktop, codex, or cursor\n{}",
            usage()
        )),
    }
}

#[derive(Clone, Copy)]
enum TraceKind {
    Trace,
    Map,
    Sankey,
    Heatmap,
}

fn cmd_trace_oneliner(kind: TraceKind, args: &[String]) -> Result<String, String> {
    let Some(input_path) = args.first().filter(|a| !a.starts_with('-')) else {
        return Err(format!("missing trace file path\n{}", usage()));
    };
    let rest = &args[1..];
    check_allowed_flags(rest, "trace command", &["--out", "--theme"], &["--html"])?;
    let out_path = flag(rest, "--out")?;
    let theme = match flag(rest, "--theme")? {
        Some(raw) => parse_theme_str(raw)?,
        None => telorama_scene::Theme::Light,
    };
    let spans =
        telorama_ingest::parse_otlp_traces(&read_file(input_path)?).map_err(|e| e.to_string())?;
    let scene = match kind {
        TraceKind::Trace => telorama_scene::trace_scene(&spans, "telorama-cli", theme)?,
        TraceKind::Map => telorama_scene::service_map_scene(&spans, "telorama-cli", theme)?,
        TraceKind::Sankey => telorama_scene::sankey_scene(&spans, "telorama-cli", theme)?,
        TraceKind::Heatmap => telorama_scene::heatmap_scene(&spans, "telorama-cli", theme)?,
    };
    let findings = telorama_scene::investigate(&spans, None, scene.context.range.seconds());
    let data = telorama_svg::SceneData {
        spans: &spans,
        stacks: &[],
        agent_run: None,
        agent_state: &[],
        findings: &findings,
    };
    write_rendered_scene(
        &scene,
        &data,
        out_path,
        wants_html(out_path, has_bool_flag(rest, "--html")),
    )
}

fn cmd_profile(args: &[String]) -> Result<String, String> {
    let Some(input_path) = args.first().filter(|a| !a.starts_with('-')) else {
        return Err(format!("missing profile file path\n{}", usage()));
    };
    let rest = &args[1..];
    check_allowed_flags(
        rest,
        "profile",
        &["--out", "--theme", "--sample-type"],
        &["--html"],
    )?;
    let out_path = flag(rest, "--out")?;
    let theme = match flag(rest, "--theme")? {
        Some(raw) => parse_theme_str(raw)?,
        None => telorama_scene::Theme::Light,
    };
    let sample_type = flag(rest, "--sample-type")?.unwrap_or("cpu");
    let stacks =
        telorama_ingest::parse_folded_stacks(&read_file(input_path)?).map_err(|e| e.to_string())?;
    let scene = telorama_scene::profile_scene(&stacks, sample_type, "telorama-cli", theme)?;
    let data = telorama_svg::SceneData {
        spans: &[],
        stacks: &stacks,
        agent_run: None,
        agent_state: &[],
        findings: &[],
    };
    write_rendered_scene(
        &scene,
        &data,
        out_path,
        wants_html(out_path, has_bool_flag(rest, "--html")),
    )
}

fn run_cost_usd(run: &telorama_scene::AgentRun) -> f64 {
    run.turns.iter().fold(0.0f64, |acc, t| {
        telorama_scene::add_costs(acc, t.cost_usd.max(0.0))
    })
}

fn spans_cost_usd(
    spans: &[telorama_scene::Span],
    options: &telorama_ingest::IngestOptions,
) -> f64 {
    let attrs = options.effective_cost_attributes();
    let span_cost = |span: &telorama_scene::Span| -> Option<f64> {
        for key in &attrs {
            if let Some(raw) = span.attributes.get(*key)
                && let Ok(val) = raw.parse::<f64>()
                && val.is_finite()
                && val >= 0.0
            {
                return Some(val);
            }
        }
        None
    };
    let mut parents_with_costed_child = std::collections::BTreeSet::new();
    for s in spans {
        if span_cost(s).is_some()
            && let Some(parent_id) = s.parent_span_id.as_deref()
        {
            parents_with_costed_child.insert((s.trace_id.as_str(), parent_id));
        }
    }
    let mut total = 0.0f64;
    for s in spans {
        if parents_with_costed_child.contains(&(s.trace_id.as_str(), s.span_id.as_str())) {
            continue;
        }
        if let Some(cost) = span_cost(s) {
            total = telorama_scene::add_costs(total, cost);
        }
    }
    total
}

fn format_spend_gate(total_cost_usd: f64, ceiling: f64) -> (String, ExitCode) {
    let exceeded = total_cost_usd > ceiling;
    let status = if exceeded { "exceeded" } else { "ok" };
    let line = format!("total_cost_usd: ${total_cost_usd:.4} (ceiling: ${ceiling:.4}, status: {status})\n");
    let code = if exceeded {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    };
    (line, code)
}

fn cmd_agent(args: &[String]) -> Result<(String, ExitCode), String> {
    let (positional_path, rest): (Option<&str>, &[String]) = match args.first() {
        Some(first) if !first.starts_with('-') => (Some(first.as_str()), &args[1..]),
        _ => (None, args),
    };
    check_allowed_flags(
        rest,
        "agent",
        &[
            "--spans",
            "--dialect",
            "--cost-attr",
            "--prices",
            "--fail-over-usd",
            "--out",
            "--theme",
            "--dir",
        ],
        &["--html", "--frames", "--burn", "--latest"],
    )?;
    let ingest_options = parse_ingest_options(rest)?;
    let fail_over_usd = parse_fail_over_usd(rest)?;
    if has_bool_flag(rest, "--frames") && has_bool_flag(rest, "--burn") {
        return Err("pass either --frames or --burn, not both".to_string());
    }
    let use_latest = has_bool_flag(rest, "--latest");
    if positional_path.is_some() && use_latest {
        return Err(format!(
            "pass either <session-file> or --latest, not both\n{}",
            usage()
        ));
    }
    let dir_flag = flag(rest, "--dir")?;
    if dir_flag.is_some() && !use_latest {
        return Err("--dir requires --latest".to_string());
    }
    let resolved_path: String = match (positional_path, use_latest) {
        (Some(p), false) => p.to_string(),
        (None, true) => {
            let latest = resolve_sessions(dir_flag)?.into_iter().next().ok_or_else(|| {
                "no local agent sessions found (run `telorama sessions` to inspect scanned roots or pass a file path)".to_string()
            })?;
            latest.path.to_string_lossy().into_owned()
        }
        _ => {
            return Err(format!(
                "missing session file path (or pass --latest)\n{}",
                usage()
            ));
        }
    };
    let input_path = resolved_path.as_str();
    let out_path = flag(rest, "--out")?;
    let theme = match flag(rest, "--theme")? {
        Some(raw) => parse_theme_str(raw)?,
        None => telorama_scene::Theme::Light,
    };
    let dialect = flag(rest, "--dialect")?.unwrap_or("auto");
    let spans_flag = flag(rest, "--spans")?;
    let is_span_only = matches!(dialect, "genai" | "openinference")
        || (dialect == "auto" && spans_flag.is_none() && {
            let txt = read_file(input_path)?;
            txt.contains("\"resourceSpans\"") && !txt.contains("\"resourceLogs\"")
        });
    let (run, spans) = if is_span_only {
        parse_session(None, Some(input_path), dialect, &ingest_options)?
    } else {
        parse_session(Some(input_path), spans_flag, dialect, &ingest_options)?
    };
    let total_cost = run_cost_usd(&run);
    let (mut out_text, code) = if has_bool_flag(rest, "--frames") {
        let frames = telorama_scene::session_frames_with_theme(&run, "telorama-cli", theme);
        if frames.is_empty() {
            return Err("the session has no turns: nothing to frame".to_string());
        }
        let mut book = String::new();
        for frame in &frames {
            let data = telorama_svg::SceneData {
                spans: &[],
                stacks: &[],
                agent_run: Some(&frame.run),
                agent_state: &[],
                findings: &frame.findings,
            };
            let svg = telorama_svg::render_scene_with_data(&frame.scene, &data)
                .map_err(|e| e.to_string())?;
            let book_svg = svg.split('\n').skip(1).collect::<Vec<_>>().join("\n");
            book.push_str(&format!(
                "<section><h2>Frame {} of {} · after turn {}</h2>{}</section>\n",
                frame.index + 1,
                frames.len(),
                frame.turns,
                book_svg
            ));
        }
        let doc = build_framebook_html(&run.session_id, theme, frames.len(), &book);
        let text = match out_path {
            None | Some("-") => doc,
            Some(path) => {
                std::fs::write(path, &doc).map_err(|e| format!("cannot write {path}: {e}"))?;
                format!(
                    "wrote {} frames ({} bytes, fnv1a64 {})\n",
                    frames.len(),
                    doc.len(),
                    telorama_scene::content_hash(doc.as_bytes())
                )
            }
        };
        (text, ExitCode::SUCCESS)
    } else {
        let scene = if has_bool_flag(rest, "--burn") {
            telorama_scene::token_burn_scene(&run, "telorama-cli", theme)?
        } else {
            telorama_scene::agent_scene(&run, "telorama-cli", theme)?
        };
        let findings = telorama_scene::investigate(&spans, Some(&run), scene.context.range.seconds());
        let data = telorama_svg::SceneData {
            spans: &[],
            stacks: &[],
            agent_run: Some(&run),
            agent_state: &[],
            findings: &findings,
        };
        let text = write_rendered_scene(
            &scene,
            &data,
            out_path,
            wants_html(out_path, has_bool_flag(rest, "--html")),
        )?;
        (text, ExitCode::SUCCESS)
    };
    if let Some(ceiling) = fail_over_usd {
        let (gate_line, gate_code) = format_spend_gate(total_cost, ceiling);
        if matches!(out_path, None | Some("-")) {
            eprint!("{gate_line}");
        } else {
            out_text.push_str(&gate_line);
        }
        return Ok((out_text, gate_code));
    }
    Ok((out_text, code))
}

fn looks_like_plain_otlp_trace(text: &str) -> bool {
    text.contains("\"resourceSpans\"")
        && !text.contains("\"resourceLogs\"")
        && !text.contains("openinference.span.kind")
        && !text.contains("llm.model_name")
        && !text.contains("gen_ai.")
        && !text.contains("\"pi.seat\"")
        && !text.contains("\"pi.task\"")
        && !text.contains("\"pi.tool\"")
}

fn file_label(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

fn parse_session_for_diff(
    path: &str,
    text: &str,
    dialect: &str,
    options: &telorama_ingest::IngestOptions,
) -> Result<telorama_scene::AgentRun, String> {
    let is_span_only = matches!(dialect, "genai" | "openinference")
        || (dialect == "auto"
            && text.contains("\"resourceSpans\"")
            && !text.contains("\"resourceLogs\""));
    let (run, _) = if is_span_only {
        parse_session(None, Some(path), dialect, options)?
    } else {
        parse_session(Some(path), None, dialect, options)?
    };
    Ok(run)
}

fn cmd_diff(args: &[String]) -> Result<(String, ExitCode), String> {
    let Some(before_path) = args.first().filter(|a| !a.starts_with('-')) else {
        return Err(format!("missing baseline file path\n{}", usage()));
    };
    let Some(after_path) = args.get(1).filter(|a| !a.starts_with('-')) else {
        return Err(format!("missing candidate file path\n{}", usage()));
    };
    let rest = &args[2..];
    check_allowed_flags(
        rest,
        "diff",
        &["--dialect", "--cost-attr", "--prices", "--out", "--theme"],
        &["--html", "--json", "--fail-on-regression"],
    )?;
    let ingest_options = parse_ingest_options(rest)?;
    let out_path = flag(rest, "--out")?;
    let wants_json =
        has_bool_flag(rest, "--json") || out_path.is_some_and(|p| p != "-" && p.ends_with(".json"));
    let wants_html_out = wants_html(out_path, has_bool_flag(rest, "--html"));
    if wants_json && wants_html_out {
        return Err("choose either --json or --html, not both".to_string());
    }
    let theme = match flag(rest, "--theme")? {
        Some(raw) => parse_theme_str(raw)?,
        None => telorama_scene::Theme::Light,
    };
    let dialect = flag(rest, "--dialect")?.unwrap_or("auto");
    let fail_on_reg = has_bool_flag(rest, "--fail-on-regression");

    let before_text = read_file(before_path)?;
    let after_text = read_file(after_path)?;
    let before_lbl = file_label(before_path);
    let after_lbl = file_label(after_path);

    let (has_regression, title, rendered_svg, json_text) = if dialect == "auto" {
        let b_trace = looks_like_plain_otlp_trace(&before_text);
        let a_trace = looks_like_plain_otlp_trace(&after_text);
        if b_trace != a_trace {
            return Err(
                "cannot diff a plain OTLP trace export against an agent session export".to_string(),
            );
        }
        if b_trace {
            let b_spans =
                telorama_ingest::parse_otlp_traces(&before_text).map_err(|e| e.to_string())?;
            let a_spans =
                telorama_ingest::parse_otlp_traces(&after_text).map_err(|e| e.to_string())?;
            let diff = telorama_scene::diff_traces(&b_spans, &a_spans)?;
            let reg = diff.has_regression;
            let svg = (!wants_json)
                .then(|| telorama_svg::render_trace_diff(&diff, before_lbl, after_lbl, theme));
            let json = wants_json
                .then(|| serde_json::to_string_pretty(&diff).expect("trace diff must serialize"));
            (
                reg,
                format!("Trace diff · {before_lbl} vs {after_lbl}"),
                svg,
                json,
            )
        } else {
            let b_run = parse_session_for_diff(before_path, &before_text, "auto", &ingest_options)?;
            let a_run = parse_session_for_diff(after_path, &after_text, "auto", &ingest_options)?;
            let diff = telorama_scene::diff_sessions(&b_run, &a_run)?;
            let reg = diff.has_regression;
            let svg = (!wants_json)
                .then(|| telorama_svg::render_session_diff(&diff, before_lbl, after_lbl, theme));
            let json = wants_json
                .then(|| serde_json::to_string_pretty(&diff).expect("session diff must serialize"));
            (
                reg,
                format!("Session diff · {before_lbl} vs {after_lbl}"),
                svg,
                json,
            )
        }
    } else {
        let b_run = parse_session_for_diff(before_path, &before_text, dialect, &ingest_options)?;
        let a_run = parse_session_for_diff(after_path, &after_text, dialect, &ingest_options)?;
        let diff = telorama_scene::diff_sessions(&b_run, &a_run)?;
        let reg = diff.has_regression;
        let svg = (!wants_json)
            .then(|| telorama_svg::render_session_diff(&diff, before_lbl, after_lbl, theme));
        let json = wants_json
            .then(|| serde_json::to_string_pretty(&diff).expect("session diff must serialize"));
        (
            reg,
            format!("Session diff · {before_lbl} vs {after_lbl}"),
            svg,
            json,
        )
    };

    let body = if let Some(json) = json_text {
        json
    } else {
        let svg = rendered_svg.expect("svg rendered when not json");
        if wants_html_out {
            telorama_svg::standalone_html_themed(&title, &svg, &telorama_svg::palette_for(theme))
        } else {
            svg
        }
    };
    let output = write_text_output(body, out_path)?;
    let code = if fail_on_reg && has_regression {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    };
    Ok((output, code))
}

fn looks_like_profile_text(text: &str) -> bool {
    let trimmed = text.trim_start();
    !trimmed.is_empty() && !trimmed.starts_with('{') && !trimmed.starts_with('[')
}

fn with_scene_theme(
    mut scene: telorama_scene::Scene,
    theme: telorama_scene::Theme,
) -> telorama_scene::Scene {
    scene.theme = theme;
    scene
}

fn finding_cost_usd(finding: &telorama_scene::Finding, total_cost_usd: f64) -> Option<f64> {
    if finding.kind != "cost" {
        return None;
    }
    for point in &finding.evidence {
        if point.label == "turn_cost_usd"
            && let Ok(parsed) = point.value.trim_start_matches('$').parse::<f64>()
            && parsed.is_finite()
        {
            return Some(parsed);
        }
    }
    Some(total_cost_usd)
}

fn build_share_findings_json(
    scene: &telorama_scene::Scene,
    run: Option<&telorama_scene::AgentRun>,
    findings: &[telorama_scene::Finding],
    total_cost_usd: f64,
) -> Result<String, String> {
    let mut tool_errors = 0u64;
    let mut cache_hit_ratio = None;
    let mut unpriced_models: Vec<String> = Vec::new();
    let mut tokens = serde_json::Value::Null;
    let dialect = run.map(|r| r.dialect.clone());
    if let Some(run) = run {
        for turn in &run.turns {
            telorama_scene::AgentStep::walk(&turn.steps, &mut |s| {
                if let telorama_scene::AgentStep::ToolCall(tc) = s
                    && tc.is_error
                {
                    tool_errors += 1;
                }
            });
        }
        let uncached_input: u64 = run.turns.iter().map(|t| t.input_tokens).sum();
        let cache_read: u64 = run.turns.iter().map(|t| t.cache_read_tokens).sum();
        let cache_creation: u64 = run.turns.iter().map(|t| t.cache_creation_tokens).sum();
        let output: u64 = run.turns.iter().map(|t| t.output_tokens).sum();
        let gross_input = uncached_input.saturating_add(cache_read);
        let prompt = gross_input.saturating_add(cache_creation);
        cache_hit_ratio = (prompt > 0).then(|| cache_read as f64 / prompt as f64);
        tokens = serde_json::json!({
            "uncached_input": uncached_input,
            "cache_read": cache_read,
            "cache_creation": cache_creation,
            "output": output,
            "gross_input": gross_input,
        });
        if let Some(p) = &run.pricing {
            unpriced_models = p.unpriced_models.clone();
        }
    }
    let entries: Vec<serde_json::Value> = findings
        .iter()
        .map(|f| {
            serde_json::json!({
                "rank": f.rank,
                "kind": f.kind,
                "subject": f.subject,
                "message": f.statement,
                "exemplars": f.exemplars,
                "cost_usd": finding_cost_usd(f, total_cost_usd),
                "evidence": f.evidence,
            })
        })
        .collect();
    let report = serde_json::json!({
        "schema_version": "1",
        "telorama_version": env!("CARGO_PKG_VERSION"),
        "headline": scene.headline,
        "title": scene.title,
        "dialect": dialect,
        "total_cost_usd": total_cost_usd,
        "tool_errors": tool_errors,
        "cache_hit_ratio": cache_hit_ratio,
        "unpriced_models": unpriced_models,
        "tokens": tokens,
        "findings": entries,
    });
    let mut json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    json.push('\n');
    Ok(json)
}

fn run_stats(run: &telorama_scene::AgentRun) -> (f64, f64, i64, u64) {
    let cost = run_cost_usd(run);
    let input: u64 = run.turns.iter().map(|t| t.input_tokens).sum();
    let cache_read: u64 = run.turns.iter().map(|t| t.cache_read_tokens).sum();
    let cache_write: u64 = run.turns.iter().map(|t| t.cache_creation_tokens).sum();
    let prompt = input.saturating_add(cache_read).saturating_add(cache_write);
    let hit_ratio = if prompt > 0 {
        cache_read as f64 / prompt as f64
    } else {
        0.0
    };
    let min_s = run
        .turns
        .iter()
        .map(|t| t.start_unix_nano)
        .min()
        .unwrap_or(0);
    let max_e = run.turns.iter().map(|t| t.end_unix_nano).max().unwrap_or(0);
    let wall = max_e.saturating_sub(min_s).max(0);
    let mut tool_errors = 0u64;
    for turn in &run.turns {
        telorama_scene::AgentStep::walk(&turn.steps, &mut |s| {
            if let telorama_scene::AgentStep::ToolCall(tc) = s
                && tc.is_error
            {
                tool_errors += 1;
            }
        });
    }
    (cost, hit_ratio, wall, tool_errors)
}

#[allow(clippy::too_many_arguments)]
fn build_share_markdown(
    scene: &telorama_scene::Scene,
    spans: &[telorama_scene::Span],
    stacks: &[telorama_scene::StackSample],
    run: Option<&telorama_scene::AgentRun>,
    findings: &[telorama_scene::Finding],
    prefix: &str,
    light_hash: &str,
    dark_hash: &str,
) -> String {
    let mut md = String::new();
    md.push_str(&format!("### {}\n\n", scene.headline));
    md.push_str(&format!("_{}_\n\n", scene.title));
    md.push_str("<picture>\n");
    md.push_str(&format!(
        "  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{prefix}scene-dark.svg\">\n"
    ));
    md.push_str(&format!(
        "  <img alt=\"{}\" src=\"{prefix}scene-light.svg\">\n",
        escape_html(&scene.title)
    ));
    md.push_str("</picture>\n\n");

    if !spans.is_empty() {
        let traces: std::collections::BTreeSet<&str> =
            spans.iter().map(|s| s.trace_id.as_str()).collect();
        let errors = spans.iter().filter(|s| s.is_error).count();
        let err_ratio = errors as f64 / spans.len().max(1) as f64;
        let durs: Vec<i64> = spans
            .iter()
            .map(telorama_scene::Span::duration_nanos)
            .collect();
        let p50 = telorama_scene::percentile_nanos(&durs, 50).unwrap_or(0);
        let p95 = telorama_scene::percentile_nanos(&durs, 95).unwrap_or(0);
        let p99 = telorama_scene::percentile_nanos(&durs, 99).unwrap_or(0);
        md.push_str("| Spans | Traces | Error rate | p50 | p95 | p99 |\n");
        md.push_str("|---:|---:|---:|---:|---:|---:|\n");
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n\n",
            spans.len(),
            traces.len(),
            telorama_scene::format_ratio(err_ratio),
            telorama_svg::fmt_duration(p50),
            telorama_svg::fmt_duration(p95),
            telorama_svg::fmt_duration(p99),
        ));
    } else if let Some(run) = run {
        let (cost, hit_ratio, wall, tool_errors) = run_stats(run);
        md.push_str("| Dialect | Turns | Spend | Cache hit | Wall time | Tool errors |\n");
        md.push_str("|:---|---:|---:|---:|---:|---:|\n");
        md.push_str(&format!(
            "| `{}` | {} | ${cost:.4} | {} | {} | {} |\n\n",
            run.dialect,
            run.turns.len(),
            telorama_scene::format_ratio(hit_ratio),
            telorama_svg::fmt_duration(wall),
            tool_errors,
        ));
    } else if !stacks.is_empty() {
        let total_samples: u64 = stacks.iter().map(|s| s.count).sum();
        md.push_str("| Sample type | Stacks | Total samples |\n");
        md.push_str("|:---|---:|---:|\n");
        md.push_str(&format!(
            "| `cpu` | {} | {} |\n\n",
            stacks.len(),
            total_samples
        ));
    }

    md.push_str(&format!(
        "<details open>\n<summary>Look here first ({} {})</summary>\n\n",
        findings.len(),
        if findings.len() == 1 {
            "finding"
        } else {
            "findings"
        }
    ));
    if findings.is_empty() {
        md.push_str("No anomalies or regressions crossed standing verdict thresholds.\n");
    } else {
        for f in findings {
            let exemplars = f
                .exemplars
                .iter()
                .map(|ex| format!("`{ex}`"))
                .collect::<Vec<_>>()
                .join(", ");
            if exemplars.is_empty() {
                md.push_str(&format!(
                    "- **#{} (`{}`)**: {}\n",
                    f.rank, f.kind, f.statement
                ));
            } else {
                md.push_str(&format!(
                    "- **#{} (`{}`)**: {} (exemplars: {exemplars})\n",
                    f.rank, f.kind, f.statement
                ));
            }
        }
    }
    md.push_str("\n</details>\n\n");
    md.push_str(&format!(
        "_Generated by `telorama {}` · `scene-light.svg` fnv1a64 `{light_hash}` · `scene-dark.svg` fnv1a64 `{dark_hash}`_\n",
        env!("CARGO_PKG_VERSION")
    ));
    md
}

fn cmd_share(args: &[String]) -> Result<(String, ExitCode), String> {
    let Some(input_path) = args.first().filter(|a| !a.starts_with('-')) else {
        return Err(format!("missing input file path\n{}", usage()));
    };
    let rest = &args[1..];
    check_allowed_flags(
        rest,
        "share",
        &[
            "--spans",
            "--dialect",
            "--cost-attr",
            "--prices",
            "--fail-over-usd",
            "--mode",
            "--out",
            "--base-url",
        ],
        &[],
    )?;
    let ingest_options = parse_ingest_options(rest)?;
    let fail_over_usd = parse_fail_over_usd(rest)?;
    let out_dir =
        flag(rest, "--out")?.ok_or_else(|| format!("share needs --out <dir>\n{}", usage()))?;
    let dialect = flag(rest, "--dialect")?.unwrap_or("auto");
    let spans_flag = flag(rest, "--spans")?;
    let mode = flag(rest, "--mode")?.unwrap_or("auto");
    let prefix = match flag(rest, "--base-url")? {
        Some(url) if !url.is_empty() => {
            if url.ends_with('/') {
                url.to_string()
            } else {
                format!("{url}/")
            }
        }
        _ => "./".to_string(),
    };

    let input_text = read_file(input_path)?;

    let mut owned_spans: Vec<telorama_scene::Span> = Vec::new();
    let mut owned_stacks: Vec<telorama_scene::StackSample> = Vec::new();
    let mut owned_run: Option<telorama_scene::AgentRun> = None;
    let mut session_spans: Vec<telorama_scene::Span> = Vec::new();

    let is_profile = mode == "profile"
        || (mode == "auto"
            && spans_flag.is_none()
            && dialect == "auto"
            && looks_like_profile_text(&input_text));
    let is_trace = !is_profile
        && dialect == "auto"
        && spans_flag.is_none()
        && looks_like_plain_otlp_trace(&input_text)
        && matches!(
            mode,
            "auto" | "incident" | "trace" | "map" | "sankey" | "heatmap"
        );

    let light_scene = if is_profile {
        if !matches!(mode, "auto" | "profile") {
            return Err(format!("mode {mode:?} does not apply to folded profiles"));
        }
        owned_stacks =
            telorama_ingest::parse_folded_stacks(&input_text).map_err(|e| e.to_string())?;
        telorama_scene::profile_scene(
            &owned_stacks,
            "cpu",
            "telorama-cli",
            telorama_scene::Theme::Light,
        )?
    } else if is_trace {
        owned_spans = telorama_ingest::parse_otlp_traces(&input_text).map_err(|e| e.to_string())?;
        match mode {
            "auto" | "incident" => telorama_scene::incident_scene_with_theme(
                &owned_spans,
                None,
                "telorama-cli",
                telorama_scene::Theme::Light,
            )?,
            "trace" => telorama_scene::trace_scene(
                &owned_spans,
                "telorama-cli",
                telorama_scene::Theme::Light,
            )?,
            "map" => telorama_scene::service_map_scene(
                &owned_spans,
                "telorama-cli",
                telorama_scene::Theme::Light,
            )?,
            "sankey" => telorama_scene::sankey_scene(
                &owned_spans,
                "telorama-cli",
                telorama_scene::Theme::Light,
            )?,
            "heatmap" => telorama_scene::heatmap_scene(
                &owned_spans,
                "telorama-cli",
                telorama_scene::Theme::Light,
            )?,
            other => return Err(format!("unknown trace mode {other:?}")),
        }
    } else {
        if !matches!(mode, "auto" | "agent" | "token_burn") {
            return Err(format!(
                "mode {mode:?} does not apply to agent sessions (choose auto, agent, or token_burn)"
            ));
        }
        let is_span_only = matches!(dialect, "genai" | "openinference")
            || (dialect == "auto"
                && spans_flag.is_none()
                && input_text.contains("\"resourceSpans\"")
                && !input_text.contains("\"resourceLogs\""));
        let (run, s_spans) = if is_span_only {
            parse_session(None, Some(input_path), dialect, &ingest_options)?
        } else {
            parse_session(Some(input_path), spans_flag, dialect, &ingest_options)?
        };
        let scene = if mode == "token_burn" {
            telorama_scene::token_burn_scene(&run, "telorama-cli", telorama_scene::Theme::Light)?
        } else {
            telorama_scene::agent_scene(&run, "telorama-cli", telorama_scene::Theme::Light)?
        };
        session_spans = s_spans;
        owned_run = Some(run);
        scene
    };

    let dark_scene = with_scene_theme(light_scene.clone(), telorama_scene::Theme::Dark);
    let investigation_spans = if owned_run.is_some() {
        session_spans.as_slice()
    } else {
        owned_spans.as_slice()
    };
    let findings = telorama_scene::investigate(
        investigation_spans,
        owned_run.as_ref(),
        light_scene.context.range.seconds(),
    );

    let data = telorama_svg::SceneData {
        spans: &owned_spans,
        stacks: &owned_stacks,
        agent_run: owned_run.as_ref(),
        agent_state: &[],
        findings: &findings,
    };
    let svg_light =
        telorama_svg::render_scene_with_data(&light_scene, &data).map_err(|e| e.to_string())?;
    let svg_dark =
        telorama_svg::render_scene_with_data(&dark_scene, &data).map_err(|e| e.to_string())?;
    let html_doc = telorama_svg::standalone_html_themed(
        &light_scene.title,
        &svg_light,
        &telorama_svg::palette_for(telorama_scene::Theme::Light),
    );

    let total_cost_usd = match owned_run.as_ref() {
        Some(run) => run_cost_usd(run),
        None => spans_cost_usd(&owned_spans, &ingest_options),
    };
    let findings_json = build_share_findings_json(
        &light_scene,
        owned_run.as_ref(),
        &findings,
        total_cost_usd,
    )?;

    let light_hash = telorama_scene::content_hash(svg_light.as_bytes());
    let dark_hash = telorama_scene::content_hash(svg_dark.as_bytes());
    let summary_md = build_share_markdown(
        &light_scene,
        &owned_spans,
        &owned_stacks,
        owned_run.as_ref(),
        &findings,
        &prefix,
        &light_hash,
        &dark_hash,
    );

    let dir = Path::new(out_dir);
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("cannot create output directory {}: {e}", dir.display()))?;

    let artifacts = [
        ("scene-light.svg", &svg_light),
        ("scene-dark.svg", &svg_dark),
        ("scene.html", &html_doc),
        ("summary.md", &summary_md),
        ("findings.json", &findings_json),
    ];
    let mut manifest = String::new();
    for (name, content) in artifacts {
        let dest = dir.join(name);
        std::fs::write(&dest, content)
            .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
        manifest.push_str(&format!(
            "wrote {} ({} bytes, fnv1a64 {})\n",
            dest.display(),
            content.len(),
            telorama_scene::content_hash(content.as_bytes())
        ));
    }
    let code = if let Some(ceiling) = fail_over_usd {
        let (gate_line, gate_code) = format_spend_gate(total_cost_usd, ceiling);
        manifest.push_str(&gate_line);
        gate_code
    } else {
        ExitCode::SUCCESS
    };
    Ok((manifest, code))
}

fn run() -> Result<(String, ExitCode), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("--version" | "-V") if args.len() == 1 => Ok((
            format!("telorama {}\n", env!("CARGO_PKG_VERSION")),
            ExitCode::SUCCESS,
        )),
        Some("--help" | "-h" | "help") => Ok((format!("{}\n", usage()), ExitCode::SUCCESS)),
        Some(_) if args.iter().skip(1).any(|a| a == "--help" || a == "-h") => {
            Ok((format!("{}\n", usage()), ExitCode::SUCCESS))
        }
        Some("inspect") if args.len() == 2 => cmd_inspect(&args[1]).map(|s| (s, ExitCode::SUCCESS)),
        Some("validate") if args.len() == 2 => {
            cmd_validate(&args[1]).map(|s| (s, ExitCode::SUCCESS))
        }
        Some("render") => cmd_render(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("render-html") => cmd_render_html(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("session") => cmd_session(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("frames") => cmd_frames(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("incident") => cmd_incident(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("trace") => {
            cmd_trace_oneliner(TraceKind::Trace, &args[1..]).map(|s| (s, ExitCode::SUCCESS))
        }
        Some("map") => {
            cmd_trace_oneliner(TraceKind::Map, &args[1..]).map(|s| (s, ExitCode::SUCCESS))
        }
        Some("sankey") => {
            cmd_trace_oneliner(TraceKind::Sankey, &args[1..]).map(|s| (s, ExitCode::SUCCESS))
        }
        Some("heatmap") => {
            cmd_trace_oneliner(TraceKind::Heatmap, &args[1..]).map(|s| (s, ExitCode::SUCCESS))
        }
        Some("profile") => cmd_profile(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("agent") => cmd_agent(&args[1..]),
        Some("diff") => cmd_diff(&args[1..]),
        Some("share") => cmd_share(&args[1..]),
        Some("sessions") => cmd_sessions(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("mcp-config") => cmd_mcp_config(&args[1..]).map(|s| (s, ExitCode::SUCCESS)),
        Some("schema") if args.len() == 1 => {
            Ok((telorama_scene::scene_schema_text(), ExitCode::SUCCESS))
        }
        _ => Err(usage().to_string()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok((out, code)) => {
            print!("{out}");
            code
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
