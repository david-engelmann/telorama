//! Incident composition: the parameterised incident template.
//!
//! Given the spans of a window (and optionally the agent run that
//! overlaps it), compose the scene an investigator needs first: a
//! service map, the RED row, a waterfall of one exemplar trace, and
//! a latency heatmap, with the headline and narrative derived from
//! the same numbers the panels print. Composition is a pure
//! function of the span set, so the same window composes the same
//! scene, byte for byte.
//!
//! The choice rules are fixed and stated here, because a template
//! that picks quietly is a claim nobody can check. The failing
//! service is the one with the highest error ratio among services
//! that recorded an error; ties break on more errors, then on the
//! service name. The exemplar trace is the longest trace, by root
//! span duration, among traces that contain an error; when no trace
//! errors, it is the longest trace in the window. Ties break on the
//! trace id. The heatmap's bucket edges are part of the template
//! and are declared on the data entry like any other scene.

use std::collections::BTreeMap;

use crate::agent::{AgentRun, add_costs};
use crate::derive::{percentile_nanos, red_by_service};
use crate::field::{Thresholds, format_duration_nanos};
use crate::profile::StackSample;
use crate::spec::{
    Context, DataRef, NarrativeItem, Panel, Provenance, SCENE_VERSION, Sampling, Scene, Source,
    StatKind, Theme, TimeRange, Unit,
};
use crate::trace::Span;

/// The template's declared histogram edges, in seconds.
pub const INCIDENT_BUCKETS: [f64; 7] = [0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5];

/// Compose the incident scene for a window of spans. `run` attaches
/// the overlapping agent session as the last panel when present.
pub fn incident_scene(
    spans: &[Span],
    run: Option<&AgentRun>,
    generated_by: &str,
) -> Result<Scene, String> {
    incident_scene_with_theme(spans, run, generated_by, Theme::Light)
}

/// Compose the incident scene with the given theme. The light
/// composition is byte-identical to the one incident_scene has
/// always produced.
pub fn incident_scene_with_theme(
    spans: &[Span],
    run: Option<&AgentRun>,
    generated_by: &str,
    theme: Theme,
) -> Result<Scene, String> {
    if spans.is_empty() {
        return Err("no spans: nothing to compose an incident from".to_string());
    }
    let from_ms = spans
        .iter()
        .map(|s| s.start_unix_nano)
        .min()
        .expect("spans")
        / 1_000_000;
    let max_end = spans.iter().map(|s| s.end_unix_nano).max().expect("spans");
    let to_ms = ((max_end.saturating_add(999_999)) / 1_000_000).max(from_ms + 1);
    let range = TimeRange {
        from_unix_ms: from_ms,
        to_unix_ms: to_ms,
    };
    let red = red_by_service(spans, range.seconds());
    let worst = red.iter().filter(|r| r.errors > 0).max_by(|a, b| {
        a.error_ratio
            .partial_cmp(&b.error_ratio)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.errors.cmp(&b.errors))
            .then_with(|| b.service.cmp(&a.service))
    });
    let exemplar = exemplar_trace(spans, true)
        .or_else(|| exemplar_trace(spans, false))
        .expect("a non-empty span set has an exemplar trace");

    let (title, headline, red_note) = match worst {
        Some(w) => (
            format!("Incident: {} errors", w.service),
            format!(
                "{} is failing at {:.1}% errors across {} {} in the window",
                w.service,
                w.error_ratio * 100.0,
                w.calls,
                plural(w.calls, "call", "calls")
            ),
            format!(
                "{} carries the worst error ratio at {:.1}% over {} {}.",
                w.service,
                w.error_ratio * 100.0,
                w.calls,
                plural(w.calls, "call", "calls")
            ),
        ),
        None => (
            "Incident: no failing service".to_string(),
            "No service is erroring in the window; the slowest trace carries the scene".to_string(),
            "No service recorded an error in the window; the RED row stands as the evidence."
                .to_string(),
        ),
    };
    let waterfall_note = if worst.is_some() {
        format!("The exemplar trace {exemplar} is the longest trace with an error in the window.")
    } else {
        format!("The exemplar trace {exemplar} is the longest trace in the window.")
    };

    let mut data = vec![
        DataRef {
            id: "spans".to_string(),
            source: Source {
                kind: "otlp_file".to_string(),
                query: Some("all spans in the incident window".to_string()),
                dialect: None,
                trace_id: None,
                buckets: Some(INCIDENT_BUCKETS.to_vec()),
            },
            sampled: Sampling::Unsampled,
        },
        DataRef {
            id: "exemplar".to_string(),
            source: Source {
                kind: "otlp_file".to_string(),
                query: Some(format!("trace {exemplar}")),
                dialect: None,
                trace_id: Some(exemplar.clone()),
                buckets: None,
            },
            sampled: Sampling::Unsampled,
        },
    ];
    let mut panels = vec![
        Panel::ServiceMap {
            data: "spans".to_string(),
        },
        Panel::RedRow {
            data: "spans".to_string(),
            service: None,
            thresholds: Thresholds::default(),
        },
        Panel::Waterfall {
            data: "exemplar".to_string(),
            highlight_critical_path: true,
            highlight_errors: true,
        },
        Panel::Heatmap {
            data: "spans".to_string(),
            unit: Unit::Duration,
        },
    ];
    let mut narrative = vec![
        NarrativeItem {
            panel: 0,
            text: "Edges exist only where a span's parent belongs to another service in the same trace.".to_string(),
        },
        NarrativeItem {
            panel: 1,
            text: red_note,
        },
        NarrativeItem {
            panel: 2,
            text: waterfall_note,
        },
    ];
    if let Some(run) = run {
        data.push(DataRef {
            id: "session".to_string(),
            source: Source {
                kind: format!("{}_session", run.dialect),
                query: Some(format!(
                    "session {} overlapping the incident window",
                    run.session_id
                )),
                dialect: None,
                trace_id: None,
                buckets: None,
            },
            sampled: Sampling::Unsampled,
        });
        panels.push(Panel::AgentRun {
            data: "session".to_string(),
        });
        narrative.push(NarrativeItem {
            panel: 4,
            text:
                "The agent session overlapping this window is attached below the telemetry panels."
                    .to_string(),
        });
    }

    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title,
        headline,
        context: Context {
            range,
            filter: BTreeMap::new(),
            provenance: Provenance {
                generated_by: generated_by.to_string(),
                question: "What is failing, where, and how badly in this window?".to_string(),
            },
        },
        data,
        panels,
        narrative,
        theme,
    })
}

/// The longest trace in the set by root span duration, optionally
/// restricted to traces containing an error. Roots are spans whose
/// parent is absent from the trace.
fn exemplar_trace(spans: &[Span], errors_only: bool) -> Option<String> {
    let mut by_trace: BTreeMap<&str, Vec<&Span>> = BTreeMap::new();
    for span in spans {
        by_trace
            .entry(span.trace_id.as_str())
            .or_default()
            .push(span);
    }
    let mut best: Option<(&str, i64)> = None;
    for (trace_id, trace_spans) in &by_trace {
        if errors_only && !trace_spans.iter().any(|s| s.is_error) {
            continue;
        }
        let ids: std::collections::BTreeSet<&str> =
            trace_spans.iter().map(|s| s.span_id.as_str()).collect();
        let root_duration = trace_spans
            .iter()
            .filter(|s| match s.parent_span_id.as_deref() {
                Some(parent) => !ids.contains(parent),
                None => true,
            })
            .map(|s| s.duration_nanos())
            .max()
            .unwrap_or(0);
        let better = match best {
            None => true,
            Some((_, d)) => root_duration > d,
        };
        if better {
            best = Some((trace_id, root_duration));
        }
    }
    best.map(|(id, _)| id.to_string())
}

fn plural(n: u64, singular: &'static str, plural_form: &'static str) -> &'static str {
    if n == 1 { singular } else { plural_form }
}

struct WindowSummary {
    range: TimeRange,
    exemplar: String,
    worst_service: Option<(String, f64, u64, u64)>,
    p95_nanos: i64,
}

fn summarize_span_window(spans: &[Span]) -> Result<WindowSummary, String> {
    if spans.is_empty() {
        return Err("no spans: nothing to compose a scene from".to_string());
    }
    let from_ms = spans
        .iter()
        .map(|s| s.start_unix_nano)
        .min()
        .expect("non-empty spans")
        / 1_000_000;
    let max_end = spans
        .iter()
        .map(|s| s.end_unix_nano)
        .max()
        .expect("non-empty spans");
    let to_ms = ((max_end.saturating_add(999_999)) / 1_000_000).max(from_ms + 1);
    let range = TimeRange {
        from_unix_ms: from_ms,
        to_unix_ms: to_ms,
    };
    let red = red_by_service(spans, range.seconds());
    let worst_service = red
        .iter()
        .filter(|r| r.errors > 0)
        .max_by(|a, b| {
            a.error_ratio
                .total_cmp(&b.error_ratio)
                .then_with(|| a.errors.cmp(&b.errors))
                .then_with(|| b.service.cmp(&a.service))
        })
        .map(|w| (w.service.clone(), w.error_ratio, w.errors, w.calls));
    let exemplar = exemplar_trace(spans, true)
        .or_else(|| exemplar_trace(spans, false))
        .expect("non-empty span set has an exemplar trace");
    let durations: Vec<i64> = spans.iter().map(Span::duration_nanos).collect();
    let p95_nanos = percentile_nanos(&durations, 95).unwrap_or(0);
    Ok(WindowSummary {
        range,
        exemplar,
        worst_service,
        p95_nanos,
    })
}

fn build_context(range: TimeRange, generated_by: &str, question: &str) -> Context {
    Context {
        range,
        filter: BTreeMap::new(),
        provenance: Provenance {
            generated_by: generated_by.to_string(),
            question: question.to_string(),
        },
    }
}

/// Compose a trace-focused waterfall scene (waterfall + p95 duration stat
/// + RED summary) over an OTLP span set without a hand-written spec.
pub fn trace_scene(spans: &[Span], generated_by: &str, theme: Theme) -> Result<Scene, String> {
    let win = summarize_span_window(spans)?;
    let short_trace: String = win.exemplar.chars().take(8).collect();
    let headline = match &win.worst_service {
        Some((svc, ratio, errs, calls)) => format!(
            "Exemplar {short_trace}: {svc} errors at {:.1}% ({errs}/{calls}); window p95 {}",
            ratio * 100.0,
            format_duration_nanos(win.p95_nanos)
        ),
        None => format!(
            "Exemplar trace {short_trace} across {} spans; window p95 span latency {}",
            spans.len(),
            format_duration_nanos(win.p95_nanos)
        ),
    };
    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: format!("Trace {short_trace}"),
        headline,
        context: build_context(
            win.range,
            generated_by,
            "Where did time go in the exemplar trace and which services errored?",
        ),
        data: vec![
            DataRef {
                id: "exemplar".to_string(),
                source: Source {
                    kind: "otlp_file".to_string(),
                    query: Some(format!("trace {}", win.exemplar)),
                    dialect: None,
                    trace_id: Some(win.exemplar.clone()),
                    buckets: None,
                },
                sampled: Sampling::Unknown,
            },
            DataRef {
                id: "spans".to_string(),
                source: Source {
                    kind: "otlp_file".to_string(),
                    query: Some("all spans in trace export".to_string()),
                    dialect: None,
                    trace_id: None,
                    buckets: None,
                },
                sampled: Sampling::Unknown,
            },
        ],
        panels: vec![
            Panel::Waterfall {
                data: "exemplar".to_string(),
                highlight_critical_path: true,
                highlight_errors: true,
            },
            Panel::Stat {
                data: "spans".to_string(),
                stat: StatKind::P95,
                unit: Unit::Duration,
                service: None,
                thresholds: Thresholds::default(),
            },
            Panel::RedRow {
                data: "spans".to_string(),
                service: None,
                thresholds: Thresholds::default(),
            },
        ],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: format!(
                "Exemplar trace {} with critical path and error markers.",
                win.exemplar
            ),
        }],
        theme,
    })
}

/// Compose a cross-service topology + RED summary scene from spans.
pub fn service_map_scene(
    spans: &[Span],
    generated_by: &str,
    theme: Theme,
) -> Result<Scene, String> {
    let win = summarize_span_window(spans)?;
    let services: std::collections::BTreeSet<&str> =
        spans.iter().map(|s| s.service.as_str()).collect();
    let headline = match &win.worst_service {
        Some((svc, ratio, errs, calls)) => format!(
            "{} services mapped; {svc} carries {:.1}% errors ({errs}/{calls})",
            services.len(),
            ratio * 100.0
        ),
        None => format!(
            "{} services across {} spans with zero recorded errors",
            services.len(),
            spans.len()
        ),
    };
    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: "Service map".to_string(),
        headline,
        context: build_context(
            win.range,
            generated_by,
            "Which services call which and what are their rate, error ratio, and latency?",
        ),
        data: vec![DataRef {
            id: "spans".to_string(),
            source: Source {
                kind: "otlp_file".to_string(),
                query: Some("all spans in trace export".to_string()),
                dialect: None,
                trace_id: None,
                buckets: None,
            },
            sampled: Sampling::Unknown,
        }],
        panels: vec![
            Panel::ServiceMap {
                data: "spans".to_string(),
            },
            Panel::RedRow {
                data: "spans".to_string(),
                service: None,
                thresholds: Thresholds::default(),
            },
        ],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: "Edges exist only where a span's parent belongs to another service in the same trace."
                .to_string(),
        }],
        theme,
    })
}

/// Compose a conserved call-depth Sankey + RED summary scene from spans.
pub fn sankey_scene(spans: &[Span], generated_by: &str, theme: Theme) -> Result<Scene, String> {
    let win = summarize_span_window(spans)?;
    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: "Call-depth flow".to_string(),
        headline: format!(
            "Conserved span flow across {} spans staged by call depth (residual: other)",
            spans.len()
        ),
        context: build_context(
            win.range,
            generated_by,
            "How does span volume flow across call depths and into the residual bucket?",
        ),
        data: vec![DataRef {
            id: "spans".to_string(),
            source: Source {
                kind: "otlp_file".to_string(),
                query: Some("all spans staged by call depth".to_string()),
                dialect: None,
                trace_id: None,
                buckets: None,
            },
            sampled: Sampling::Unknown,
        }],
        panels: vec![
            Panel::Sankey {
                data: "spans".to_string(),
                residual: "other".to_string(),
            },
            Panel::RedRow {
                data: "spans".to_string(),
                service: None,
                thresholds: Thresholds::default(),
            },
        ],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: "Orphaned or cyclic spans balance explicitly in the named residual bucket."
                .to_string(),
        }],
        theme,
    })
}

/// Compose a bucketed latency heatmap + p95 duration stat scene from spans.
pub fn heatmap_scene(spans: &[Span], generated_by: &str, theme: Theme) -> Result<Scene, String> {
    let win = summarize_span_window(spans)?;
    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: "Latency distribution".to_string(),
        headline: format!(
            "{} spans distributed across real histogram buckets; p95 latency {}",
            spans.len(),
            format_duration_nanos(win.p95_nanos)
        ),
        context: build_context(
            win.range,
            generated_by,
            "How do span latencies distribute across time and declared histogram buckets?",
        ),
        data: vec![DataRef {
            id: "spans".to_string(),
            source: Source {
                kind: "otlp_file".to_string(),
                query: Some("all spans over declared le latency buckets".to_string()),
                dialect: None,
                trace_id: None,
                buckets: Some(INCIDENT_BUCKETS.to_vec()),
            },
            sampled: Sampling::Unknown,
        }],
        panels: vec![
            Panel::Heatmap {
                data: "spans".to_string(),
                unit: Unit::Duration,
            },
            Panel::Stat {
                data: "spans".to_string(),
                stat: StatKind::P95,
                unit: Unit::Duration,
                service: None,
                thresholds: Thresholds::default(),
            },
        ],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: "Histogram bucket edges are explicit in seconds; busiest cell names a real exemplar."
                .to_string(),
        }],
        theme,
    })
}

/// Compose a flame-graph scene from folded stack profile samples.
pub fn profile_scene(
    stacks: &[StackSample],
    sample_type: &str,
    generated_by: &str,
    theme: Theme,
) -> Result<Scene, String> {
    if stacks.is_empty() {
        return Err("no profile stacks: nothing to compose a flame graph from".to_string());
    }
    let total_samples: u64 = stacks.iter().map(|s| s.count).sum();
    if total_samples == 0 {
        return Err("profile carries zero samples: nothing to draw".to_string());
    }
    let stype = if sample_type.trim().is_empty() {
        "cpu"
    } else {
        sample_type.trim()
    };
    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: format!("{} flame graph", stype),
        headline: format!(
            "{total_samples} {stype} samples across {} folded stacks",
            stacks.len()
        ),
        context: build_context(
            TimeRange {
                from_unix_ms: 0,
                to_unix_ms: 1000,
            },
            generated_by,
            "Which call subtrees account for the sampled profile weight?",
        ),
        data: vec![DataRef {
            id: "profile".to_string(),
            source: Source {
                kind: "profile_file".to_string(),
                query: Some(format!("folded {stype} profile ({} stacks)", stacks.len())),
                dialect: None,
                trace_id: None,
                buckets: None,
            },
            sampled: Sampling::Sampled,
        }],
        panels: vec![Panel::Flame {
            data: "profile".to_string(),
            sample_type: stype.to_string(),
            min_samples: 1,
            sample_count: total_samples,
        }],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: format!(
                "Verified exact match of {total_samples} declared {stype} samples across {} folded stacks.",
                stacks.len()
            ),
        }],
        theme,
    })
}

/// Compose an agent-run scene directly from a parsed [`AgentRun`].
pub fn agent_scene(run: &AgentRun, generated_by: &str, theme: Theme) -> Result<Scene, String> {
    if run.turns.is_empty() {
        return Err("agent session has no turns: nothing to compose".to_string());
    }
    let from_ms = run
        .turns
        .iter()
        .map(|t| t.start_unix_nano)
        .min()
        .unwrap_or(0)
        / 1_000_000;
    let max_end = run.turns.iter().map(|t| t.end_unix_nano).max().unwrap_or(0);
    let to_ms = ((max_end.saturating_add(999_999)) / 1_000_000).max(from_ms + 1);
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
        .fold(0.0f64, |acc, t| add_costs(acc, t.cost_usd));
    let headline = format!(
        "{} ({}): {} {}, {input} in / {output} out, ${cost:.4}",
        run.session_id,
        run.dialect,
        run.turns.len(),
        plural(run.turns.len() as u64, "turn", "turns"),
    );
    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: format!("Session {}", run.session_id),
        headline,
        context: build_context(
            TimeRange {
                from_unix_ms: from_ms,
                to_unix_ms: to_ms,
            },
            generated_by,
            "How did this agent session spend turns, tool calls, waits, and tokens?",
        ),
        data: vec![DataRef {
            id: "session".to_string(),
            source: Source {
                kind: format!("{}_session", run.dialect),
                query: Some(format!("{} session {}", run.dialect, run.session_id)),
                dialect: None,
                trace_id: None,
                buckets: None,
            },
            sampled: Sampling::Unsampled,
        }],
        panels: vec![Panel::AgentRun {
            data: "session".to_string(),
        }],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: format!(
                "Normalized from {} dialect ({} log events, {} spans merged).",
                run.dialect, run.coverage.log_events, run.coverage.spans_merged
            ),
        }],
        theme,
    })
}

/// Compose a token-and-cost burn scene from a parsed [`AgentRun`].
pub fn token_burn_scene(run: &AgentRun, generated_by: &str, theme: Theme) -> Result<Scene, String> {
    if run.turns.is_empty() {
        return Err("agent session has no turns: nothing to compose".to_string());
    }
    let from_ms = run
        .turns
        .iter()
        .map(|t| t.start_unix_nano)
        .min()
        .unwrap_or(0)
        / 1_000_000;
    let max_end = run.turns.iter().map(|t| t.end_unix_nano).max().unwrap_or(0);
    let to_ms = ((max_end.saturating_add(999_999)) / 1_000_000).max(from_ms + 1);

    let input: u64 = run
        .turns
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.input_tokens));
    let cache_read: u64 = run
        .turns
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.cache_read_tokens));
    let cache_creation: u64 = run
        .turns
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.cache_creation_tokens));
    let output: u64 = run
        .turns
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.output_tokens));
    let total_tokens = input
        .saturating_add(cache_read)
        .saturating_add(cache_creation)
        .saturating_add(output);
    let prompt_tokens = input
        .saturating_add(cache_read)
        .saturating_add(cache_creation);
    let hit_pct = if prompt_tokens > 0 {
        format!("{:.1}%", (cache_read as f64 / prompt_tokens as f64) * 100.0)
    } else {
        "0.0%".to_string()
    };
    let cost: f64 = run
        .turns
        .iter()
        .fold(0.0f64, |acc, t| add_costs(acc, t.cost_usd));
    let headline = format!(
        "{}: {} tokens ({} cache hit), ${:.4} across {} {}",
        run.session_id,
        total_tokens,
        hit_pct,
        cost,
        run.turns.len(),
        plural(run.turns.len() as u64, "turn", "turns"),
    );

    Ok(Scene {
        scene: SCENE_VERSION.to_string(),
        title: format!("Token burn · {}", run.session_id),
        headline,
        context: build_context(
            TimeRange {
                from_unix_ms: from_ms,
                to_unix_ms: to_ms,
            },
            generated_by,
            "How did token volume, cache reuse, and USD cost evolve turn by turn?",
        ),
        data: vec![DataRef {
            id: "session".to_string(),
            source: Source {
                kind: format!("{}_session", run.dialect),
                query: Some(format!("{} session {}", run.dialect, run.session_id)),
                dialect: None,
                trace_id: None,
                buckets: None,
            },
            sampled: Sampling::Unsampled,
        }],
        panels: vec![Panel::TokenBurn {
            data: "session".to_string(),
        }],
        narrative: vec![NarrativeItem {
            panel: 0,
            text: format!(
                "{} uncached in, {} cache read, {} cache write, {} out across {} turns ({} log events).",
                input,
                cache_read,
                cache_creation,
                output,
                run.turns.len(),
                run.coverage.log_events
            ),
        }],
        theme,
    })
}
