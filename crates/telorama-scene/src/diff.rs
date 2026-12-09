//! Deterministic comparison of two telemetry snapshots: either two
//! OpenTelemetry span exports ([`diff_traces`]) or two AI agent
//! sessions ([`diff_sessions`]).
//!
//! All latency comparisons use nearest-rank percentiles
//! ([`percentile_nanos`]) and per-service RED derivations
//! ([`red_by_service`]), never averages. Regression classification
//! uses explicit quantitative thresholds so CI gates
//! (`--fail-on-regression`) and SVG diff renders agree bit for bit.

use crate::agent::{AgentRun, AgentStep, add_costs};
use crate::derive::{RedStats, percentile_nanos, red_by_service};
use crate::field::{format_duration_nanos, format_ratio};
use crate::trace::Span;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One ranked regression discovered when comparing two traces or two
/// agent sessions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiffRegression {
    /// One-based rank in severity order.
    pub rank: usize,
    /// Finding kind: `errors`, `latency`, `tool_errors`, `cost`, `cache`,
    /// or `wall`.
    pub kind: String,
    /// What regressed: a service name, `"window"`, `"session"`, or a tool.
    pub subject: String,
    /// Human-readable one-line summary stating measured before/after
    /// evidence.
    pub statement: String,
    /// Formatted baseline value.
    pub before: String,
    /// Formatted candidate value.
    pub after: String,
    /// Formatted signed delta between baseline and candidate.
    pub delta: String,
}

/// Per-service RED and latency percentile comparison row between two
/// span exports.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ServiceDiffRow {
    /// Service name.
    pub service: String,
    /// Span count on the baseline basis (server spans if any, else all).
    pub before_calls: u64,
    /// Span count on the candidate basis.
    pub after_calls: u64,
    /// Baseline error count.
    pub before_errors: u64,
    /// Candidate error count.
    pub after_errors: u64,
    /// Baseline error ratio in `[0.0, 1.0]`.
    pub before_error_ratio: f64,
    /// Candidate error ratio in `[0.0, 1.0]`.
    pub after_error_ratio: f64,
    /// Signed error-ratio change (`after - before`).
    pub error_ratio_delta: f64,
    /// Baseline median duration in nanoseconds.
    pub before_p50_nanos: i64,
    /// Candidate median duration in nanoseconds.
    pub after_p50_nanos: i64,
    /// Baseline p95 duration in nanoseconds.
    pub before_p95_nanos: i64,
    /// Candidate p95 duration in nanoseconds.
    pub after_p95_nanos: i64,
    /// Signed p95 duration change (`after - before`) in nanoseconds.
    pub p95_delta_nanos: i64,
    /// Baseline p99 duration in nanoseconds.
    pub before_p99_nanos: i64,
    /// Candidate p99 duration in nanoseconds.
    pub after_p99_nanos: i64,
    /// Signed p99 duration change (`after - before`) in nanoseconds.
    pub p99_delta_nanos: i64,
    /// True when this service crossed a regression threshold.
    pub regressed: bool,
}

/// Deterministic comparison between two OpenTelemetry trace exports.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TraceDiff {
    /// Answer-first takeaway summarizing regressions or improvements.
    pub headline: String,
    /// True when at least one error or latency regression was detected.
    pub has_regression: bool,
    /// Total spans in the baseline export.
    pub before_spans: usize,
    /// Total spans in the candidate export.
    pub after_spans: usize,
    /// Distinct traces in the baseline export.
    pub before_traces: usize,
    /// Distinct traces in the candidate export.
    pub after_traces: usize,
    /// Baseline window-wide error ratio.
    pub before_error_ratio: f64,
    /// Candidate window-wide error ratio.
    pub after_error_ratio: f64,
    /// Signed error-ratio change (`after - before`).
    pub error_ratio_delta: f64,
    /// Baseline window p50 span duration in nanoseconds.
    pub before_p50_nanos: i64,
    /// Candidate window p50 span duration in nanoseconds.
    pub after_p50_nanos: i64,
    /// Baseline window p95 span duration in nanoseconds.
    pub before_p95_nanos: i64,
    /// Candidate window p95 span duration in nanoseconds.
    pub after_p95_nanos: i64,
    /// Signed p95 change (`after - before`) in nanoseconds.
    pub p95_delta_nanos: i64,
    /// Baseline window p99 span duration in nanoseconds.
    pub before_p99_nanos: i64,
    /// Candidate window p99 span duration in nanoseconds.
    pub after_p99_nanos: i64,
    /// Signed p99 change (`after - before`) in nanoseconds.
    pub p99_delta_nanos: i64,
    /// Per-service comparison rows in deterministic order.
    pub services: Vec<ServiceDiffRow>,
    /// Ranked regressions discovered across services or overall window.
    pub regressions: Vec<DiffRegression>,
}

/// Per-tool comparison row between two AI agent sessions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolDiffRow {
    /// Tool name.
    pub tool: String,
    /// Invocations in the baseline session.
    pub before_calls: u64,
    /// Invocations in the candidate session.
    pub after_calls: u64,
    /// Failed invocations in the baseline session.
    pub before_errors: u64,
    /// Failed invocations in the candidate session.
    pub after_errors: u64,
    /// Cumulative permission wait in nanoseconds in the baseline session.
    pub before_wait_nanos: i64,
    /// Cumulative permission wait in nanoseconds in the candidate session.
    pub after_wait_nanos: i64,
    /// True when tool errors increased or permission wait jumped sharply.
    pub regressed: bool,
}

/// Deterministic comparison between two AI agent sessions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionDiff {
    /// Answer-first takeaway summarizing regressions or improvements.
    pub headline: String,
    /// True when at least one regression threshold was crossed.
    pub has_regression: bool,
    /// Baseline session identifier.
    pub before_session_id: String,
    /// Candidate session identifier.
    pub after_session_id: String,
    /// Baseline dialect.
    pub before_dialect: String,
    /// Candidate dialect.
    pub after_dialect: String,
    /// Number of turns in the baseline session.
    pub before_turns: usize,
    /// Number of turns in the candidate session.
    pub after_turns: usize,
    /// Baseline wall-clock span in nanoseconds.
    pub before_wall_nanos: i64,
    /// Candidate wall-clock span in nanoseconds.
    pub after_wall_nanos: i64,
    /// Signed wall-clock change (`after - before`) in nanoseconds.
    pub wall_delta_nanos: i64,
    /// Baseline cumulative tool permission wait in nanoseconds.
    pub before_wait_nanos: i64,
    /// Candidate cumulative tool permission wait in nanoseconds.
    pub after_wait_nanos: i64,
    /// Signed permission wait change (`after - before`) in nanoseconds.
    pub wait_delta_nanos: i64,
    /// Baseline uncached input tokens.
    pub before_input_tokens: u64,
    /// Candidate uncached input tokens.
    pub after_input_tokens: u64,
    /// Baseline prompt-cache read tokens.
    pub before_cache_read_tokens: u64,
    /// Candidate prompt-cache read tokens.
    pub after_cache_read_tokens: u64,
    /// Baseline output tokens.
    pub before_output_tokens: u64,
    /// Candidate output tokens.
    pub after_output_tokens: u64,
    /// Baseline prompt-cache hit ratio in `[0.0, 1.0]`.
    pub before_cache_hit_ratio: f64,
    /// Candidate prompt-cache hit ratio in `[0.0, 1.0]`.
    pub after_cache_hit_ratio: f64,
    /// Baseline session USD cost.
    pub before_cost_usd: f64,
    /// Candidate session USD cost.
    pub after_cost_usd: f64,
    /// Signed USD cost change (`after - before`).
    pub cost_delta_usd: f64,
    /// Baseline failed tool invocations.
    pub before_tool_errors: u64,
    /// Candidate failed tool invocations.
    pub after_tool_errors: u64,
    /// Per-tool comparison rows sorted deterministically.
    pub tools: Vec<ToolDiffRow>,
    /// Ranked regressions discovered between the two sessions.
    pub regressions: Vec<DiffRegression>,
}

fn span_window_seconds(spans: &[Span]) -> f64 {
    let from_ms = spans.iter().map(|s| s.start_unix_nano).min().unwrap_or(0) / 1_000_000;
    let max_end = spans.iter().map(|s| s.end_unix_nano).max().unwrap_or(0);
    let to_ms = ((max_end.saturating_add(999_999)) / 1_000_000).max(from_ms + 1);
    to_ms.saturating_sub(from_ms) as f64 / 1000.0
}

/// Format a signed nanosecond delta deterministically (e.g., `+45 ms`, `-12 ms`, `0`).
pub fn format_signed_duration_delta(delta_nanos: i64) -> String {
    if delta_nanos > 0 {
        format!("+{}", format_duration_nanos(delta_nanos))
    } else if delta_nanos < 0 {
        format!("-{}", format_duration_nanos(delta_nanos.saturating_abs()))
    } else {
        "0".to_string()
    }
}

/// Format a signed percentage-point delta from a ratio difference in `[-1.0, 1.0]`.
pub fn format_signed_pp_delta(ratio_delta: f64) -> String {
    let pp = ratio_delta * 100.0;
    if pp.abs() < 0.05 {
        "0.0pp".to_string()
    } else if pp > 0.0 {
        format!("+{pp:.1}pp")
    } else {
        format!("{pp:.1}pp")
    }
}

fn is_error_regression(before_errors: u64, after_errors: u64, error_ratio_delta: f64) -> bool {
    after_errors > 0 && (error_ratio_delta >= 0.01 || before_errors == 0)
}

fn is_p95_regression(before_p95: i64, after_p95: i64, p95_delta: i64) -> bool {
    p95_delta >= 5_000_000 && (before_p95 <= 0 || after_p95 as f64 >= before_p95 as f64 * 1.10)
}

/// Compare two non-empty OTLP span sets and classify percentile latency
/// and error-ratio regressions deterministically.
pub fn diff_traces(before: &[Span], after: &[Span]) -> Result<TraceDiff, String> {
    if before.is_empty() {
        return Err("baseline trace export has no spans: nothing to diff".to_string());
    }
    if after.is_empty() {
        return Err("candidate trace export has no spans: nothing to diff".to_string());
    }

    let before_win_s = span_window_seconds(before);
    let after_win_s = span_window_seconds(after);
    let before_red: BTreeMap<String, RedStats> = red_by_service(before, before_win_s)
        .into_iter()
        .map(|r| (r.service.clone(), r))
        .collect();
    let after_red: BTreeMap<String, RedStats> = red_by_service(after, after_win_s)
        .into_iter()
        .map(|r| (r.service.clone(), r))
        .collect();

    let mut all_services: BTreeSet<String> = BTreeSet::new();
    all_services.extend(before_red.keys().cloned());
    all_services.extend(after_red.keys().cloned());

    let mut services = Vec::with_capacity(all_services.len());
    let mut error_regs: Vec<DiffRegression> = Vec::new();
    let mut latency_regs: Vec<DiffRegression> = Vec::new();

    for svc in all_services {
        let b = before_red.get(&svc);
        let a = after_red.get(&svc);
        let before_calls = b.map_or(0, |r| r.calls);
        let after_calls = a.map_or(0, |r| r.calls);
        let before_errors = b.map_or(0, |r| r.errors);
        let after_errors = a.map_or(0, |r| r.errors);
        let before_error_ratio = b.map_or(0.0, |r| r.error_ratio);
        let after_error_ratio = a.map_or(0.0, |r| r.error_ratio);
        let error_ratio_delta = after_error_ratio - before_error_ratio;
        let before_p50_nanos = b.map_or(0, |r| r.p50_nanos);
        let after_p50_nanos = a.map_or(0, |r| r.p50_nanos);
        let before_p95_nanos = b.map_or(0, |r| r.p95_nanos);
        let after_p95_nanos = a.map_or(0, |r| r.p95_nanos);
        let p95_delta_nanos = after_p95_nanos.saturating_sub(before_p95_nanos);
        let before_p99_nanos = b.map_or(0, |r| r.p99_nanos);
        let after_p99_nanos = a.map_or(0, |r| r.p99_nanos);
        let p99_delta_nanos = after_p99_nanos.saturating_sub(before_p99_nanos);

        let err_reg =
            after_calls > 0 && is_error_regression(before_errors, after_errors, error_ratio_delta);
        let lat_reg = after_calls > 0
            && is_p95_regression(before_p95_nanos, after_p95_nanos, p95_delta_nanos);
        let regressed = err_reg || lat_reg;

        if err_reg {
            let before_s = format_ratio(before_error_ratio);
            let after_s = format_ratio(after_error_ratio);
            let delta_s = format_signed_pp_delta(error_ratio_delta);
            error_regs.push(DiffRegression {
                rank: 0,
                kind: "errors".to_string(),
                subject: svc.clone(),
                statement: format!(
                    "{svc} error rate regressed {before_s} -> {after_s} ({delta_s}; {before_errors} -> {after_errors} errors)"
                ),
                before: before_s,
                after: after_s,
                delta: delta_s,
            });
        }
        if lat_reg {
            let before_s = if before_calls == 0 {
                "n/a".to_string()
            } else {
                format_duration_nanos(before_p95_nanos)
            };
            let after_s = format_duration_nanos(after_p95_nanos);
            let delta_s = format_signed_duration_delta(p95_delta_nanos);
            latency_regs.push(DiffRegression {
                rank: 0,
                kind: "latency".to_string(),
                subject: svc.clone(),
                statement: format!(
                    "{svc} p95 latency regressed {before_s} -> {after_s} ({delta_s})"
                ),
                before: before_s,
                after: after_s,
                delta: delta_s,
            });
        }

        services.push(ServiceDiffRow {
            service: svc,
            before_calls,
            after_calls,
            before_errors,
            after_errors,
            before_error_ratio,
            after_error_ratio,
            error_ratio_delta,
            before_p50_nanos,
            after_p50_nanos,
            before_p95_nanos,
            after_p95_nanos,
            p95_delta_nanos,
            before_p99_nanos,
            after_p99_nanos,
            p99_delta_nanos,
            regressed,
        });
    }

    services.sort_by(|a, b| {
        b.regressed
            .cmp(&a.regressed)
            .then_with(|| b.error_ratio_delta.total_cmp(&a.error_ratio_delta))
            .then_with(|| b.p95_delta_nanos.cmp(&a.p95_delta_nanos))
            .then_with(|| a.service.cmp(&b.service))
    });

    let before_traces = before
        .iter()
        .map(|s| s.trace_id.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let after_traces = after
        .iter()
        .map(|s| s.trace_id.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let before_err_count = before.iter().filter(|s| s.is_error).count() as u64;
    let after_err_count = after.iter().filter(|s| s.is_error).count() as u64;
    let before_error_ratio = before_err_count as f64 / before.len() as f64;
    let after_error_ratio = after_err_count as f64 / after.len() as f64;
    let error_ratio_delta = after_error_ratio - before_error_ratio;

    let before_durs: Vec<i64> = before.iter().map(Span::duration_nanos).collect();
    let after_durs: Vec<i64> = after.iter().map(Span::duration_nanos).collect();
    let before_p50_nanos = percentile_nanos(&before_durs, 50).unwrap_or(0);
    let after_p50_nanos = percentile_nanos(&after_durs, 50).unwrap_or(0);
    let before_p95_nanos = percentile_nanos(&before_durs, 95).unwrap_or(0);
    let after_p95_nanos = percentile_nanos(&after_durs, 95).unwrap_or(0);
    let p95_delta_nanos = after_p95_nanos.saturating_sub(before_p95_nanos);
    let before_p99_nanos = percentile_nanos(&before_durs, 99).unwrap_or(0);
    let after_p99_nanos = percentile_nanos(&after_durs, 99).unwrap_or(0);
    let p99_delta_nanos = after_p99_nanos.saturating_sub(before_p99_nanos);

    if error_regs.is_empty()
        && is_error_regression(before_err_count, after_err_count, error_ratio_delta)
    {
        let before_s = format_ratio(before_error_ratio);
        let after_s = format_ratio(after_error_ratio);
        let delta_s = format_signed_pp_delta(error_ratio_delta);
        error_regs.push(DiffRegression {
            rank: 0,
            kind: "errors".to_string(),
            subject: "window".to_string(),
            statement: format!("Window error rate regressed {before_s} -> {after_s} ({delta_s})"),
            before: before_s,
            after: after_s,
            delta: delta_s,
        });
    }
    if latency_regs.is_empty()
        && is_p95_regression(before_p95_nanos, after_p95_nanos, p95_delta_nanos)
    {
        let before_s = format_duration_nanos(before_p95_nanos);
        let after_s = format_duration_nanos(after_p95_nanos);
        let delta_s = format_signed_duration_delta(p95_delta_nanos);
        latency_regs.push(DiffRegression {
            rank: 0,
            kind: "latency".to_string(),
            subject: "window".to_string(),
            statement: format!("Window p95 latency regressed {before_s} -> {after_s} ({delta_s})"),
            before: before_s,
            after: after_s,
            delta: delta_s,
        });
    }

    let mut regressions = Vec::with_capacity(error_regs.len() + latency_regs.len());
    regressions.extend(error_regs);
    regressions.extend(latency_regs);
    for (idx, reg) in regressions.iter_mut().enumerate() {
        reg.rank = idx + 1;
    }

    let has_regression = !regressions.is_empty();
    let headline = if let Some(first) = regressions.first() {
        if regressions.len() == 1 {
            first.statement.clone()
        } else {
            format!(
                "{} regressions detected; #1 {}",
                regressions.len(),
                first.statement
            )
        }
    } else if error_ratio_delta <= -0.01 || p95_delta_nanos <= -5_000_000 {
        format!(
            "Improved: error rate {} ({}) · p95 {} ({})",
            format_ratio(after_error_ratio),
            format_signed_pp_delta(error_ratio_delta),
            format_duration_nanos(after_p95_nanos),
            format_signed_duration_delta(p95_delta_nanos),
        )
    } else {
        format!(
            "No regression across {} services: error rate {}, p95 {}",
            services.len(),
            format_ratio(after_error_ratio),
            format_duration_nanos(after_p95_nanos),
        )
    };

    Ok(TraceDiff {
        headline,
        has_regression,
        before_spans: before.len(),
        after_spans: after.len(),
        before_traces,
        after_traces,
        before_error_ratio,
        after_error_ratio,
        error_ratio_delta,
        before_p50_nanos,
        after_p50_nanos,
        before_p95_nanos,
        after_p95_nanos,
        p95_delta_nanos,
        before_p99_nanos,
        after_p99_nanos,
        p99_delta_nanos,
        services,
        regressions,
    })
}

struct SessionStats {
    wall_nanos: i64,
    wait_nanos: i64,
    input_tokens: u64,
    cache_read_tokens: u64,
    output_tokens: u64,
    cache_hit_ratio: f64,
    cost_usd: f64,
    has_unpriced: bool,
    tool_errors: u64,
    tools: BTreeMap<String, (u64, u64, i64)>,
}

fn summarize_run(run: &AgentRun) -> SessionStats {
    let min_start = run
        .turns
        .iter()
        .map(|t| t.start_unix_nano)
        .min()
        .unwrap_or(0);
    let max_end = run.turns.iter().map(|t| t.end_unix_nano).max().unwrap_or(0);
    let wall_nanos = max_end.saturating_sub(min_start).max(0);

    let mut wait_nanos: i64 = 0;
    let mut input_tokens: u64 = 0;
    let mut cache_read_tokens: u64 = 0;
    let mut cache_creation_tokens: u64 = 0;
    let mut output_tokens: u64 = 0;
    let mut cost_usd: f64 = 0.0;
    let mut tool_errors: u64 = 0;
    let mut tools: BTreeMap<String, (u64, u64, i64)> = BTreeMap::new();

    for turn in &run.turns {
        input_tokens = input_tokens.saturating_add(turn.input_tokens);
        cache_read_tokens = cache_read_tokens.saturating_add(turn.cache_read_tokens);
        cache_creation_tokens = cache_creation_tokens.saturating_add(turn.cache_creation_tokens);
        output_tokens = output_tokens.saturating_add(turn.output_tokens);
        cost_usd = add_costs(cost_usd, turn.cost_usd.max(0.0));
        AgentStep::walk(&turn.steps, &mut |step| {
            if let AgentStep::ToolCall(tc) = step {
                wait_nanos = wait_nanos.saturating_add(tc.wait_nanos.max(0));
                if tc.is_error {
                    tool_errors += 1;
                }
                let entry = tools.entry(tc.name.clone()).or_insert((0, 0, 0));
                entry.0 += 1;
                if tc.is_error {
                    entry.1 += 1;
                }
                entry.2 = entry.2.saturating_add(tc.wait_nanos.max(0));
            }
        });
    }

    let prompt_tokens = input_tokens
        .saturating_add(cache_read_tokens)
        .saturating_add(cache_creation_tokens);
    let cache_hit_ratio = if prompt_tokens > 0 {
        cache_read_tokens as f64 / prompt_tokens as f64
    } else {
        0.0
    };
    let has_unpriced = run
        .pricing
        .as_ref()
        .is_some_and(|p| !p.unpriced_models.is_empty());

    SessionStats {
        wall_nanos,
        wait_nanos,
        input_tokens,
        cache_read_tokens,
        output_tokens,
        cache_hit_ratio,
        cost_usd,
        has_unpriced,
        tool_errors,
        tools,
    }
}

/// Compare two non-empty AI agent sessions and detect tool-error,
/// cost, cache-hit, and wall-time regressions deterministically.
pub fn diff_sessions(before: &AgentRun, after: &AgentRun) -> Result<SessionDiff, String> {
    if before.turns.is_empty() {
        return Err("baseline session has no turns: nothing to diff".to_string());
    }
    if after.turns.is_empty() {
        return Err("candidate session has no turns: nothing to diff".to_string());
    }

    let b = summarize_run(before);
    let a = summarize_run(after);
    let wall_delta_nanos = a.wall_nanos.saturating_sub(b.wall_nanos);
    let wait_delta_nanos = a.wait_nanos.saturating_sub(b.wait_nanos);
    let cost_delta_usd = a.cost_usd - b.cost_usd;

    let mut all_tools: BTreeSet<String> = BTreeSet::new();
    all_tools.extend(b.tools.keys().cloned());
    all_tools.extend(a.tools.keys().cloned());
    let mut tools = Vec::with_capacity(all_tools.len());
    for tool in all_tools {
        let (bc, be, bw) = b.tools.get(&tool).copied().unwrap_or((0, 0, 0));
        let (ac, ae, aw) = a.tools.get(&tool).copied().unwrap_or((0, 0, 0));
        let regressed = ae > be;
        tools.push(ToolDiffRow {
            tool,
            before_calls: bc,
            after_calls: ac,
            before_errors: be,
            after_errors: ae,
            before_wait_nanos: bw,
            after_wait_nanos: aw,
            regressed,
        });
    }
    tools.sort_by(|x, y| {
        y.regressed
            .cmp(&x.regressed)
            .then_with(|| {
                y.after_errors
                    .saturating_sub(y.before_errors)
                    .cmp(&x.after_errors.saturating_sub(x.before_errors))
            })
            .then_with(|| y.after_calls.cmp(&x.after_calls))
            .then_with(|| x.tool.cmp(&y.tool))
    });

    let mut regressions: Vec<DiffRegression> = Vec::new();
    if a.tool_errors > b.tool_errors {
        let delta = a.tool_errors - b.tool_errors;
        regressions.push(DiffRegression {
            rank: 0,
            kind: "tool_errors".to_string(),
            subject: "session".to_string(),
            statement: format!(
                "Tool errors increased {} -> {} (+{delta})",
                b.tool_errors, a.tool_errors
            ),
            before: b.tool_errors.to_string(),
            after: a.tool_errors.to_string(),
            delta: format!("+{delta}"),
        });
    }

    let cost_comparable = b.has_unpriced == a.has_unpriced;
    let cost_regressed = cost_comparable
        && cost_delta_usd >= 0.005
        && (b.cost_usd <= 0.0 || a.cost_usd >= b.cost_usd * 1.15);
    if cost_regressed {
        regressions.push(DiffRegression {
            rank: 0,
            kind: "cost".to_string(),
            subject: "session".to_string(),
            statement: format!(
                "Session spend regressed ${:.4} -> ${:.4} (+${:.4})",
                b.cost_usd, a.cost_usd, cost_delta_usd
            ),
            before: format!("${:.4}", b.cost_usd),
            after: format!("${:.4}", a.cost_usd),
            delta: format!("+${cost_delta_usd:.4}"),
        });
    }

    let cache_delta = a.cache_hit_ratio - b.cache_hit_ratio;
    if a.input_tokens >= 5_000 && cache_delta <= -0.15 {
        let before_s = format_ratio(b.cache_hit_ratio);
        let after_s = format_ratio(a.cache_hit_ratio);
        let delta_s = format_signed_pp_delta(cache_delta);
        regressions.push(DiffRegression {
            rank: 0,
            kind: "cache".to_string(),
            subject: "session".to_string(),
            statement: format!(
                "Prompt cache hit rate dropped {before_s} -> {after_s} ({delta_s}; {} uncached in)",
                a.input_tokens
            ),
            before: before_s,
            after: after_s,
            delta: delta_s,
        });
    }

    if wall_delta_nanos >= 1_000_000_000
        && (b.wall_nanos <= 0 || a.wall_nanos as f64 >= b.wall_nanos as f64 * 1.20)
    {
        let before_s = format_duration_nanos(b.wall_nanos);
        let after_s = format_duration_nanos(a.wall_nanos);
        let delta_s = format_signed_duration_delta(wall_delta_nanos);
        regressions.push(DiffRegression {
            rank: 0,
            kind: "wall".to_string(),
            subject: "session".to_string(),
            statement: format!("Session wall time regressed {before_s} -> {after_s} ({delta_s})"),
            before: before_s,
            after: after_s,
            delta: delta_s,
        });
    }

    for (idx, reg) in regressions.iter_mut().enumerate() {
        reg.rank = idx + 1;
    }

    let has_regression = !regressions.is_empty();
    let headline = if let Some(first) = regressions.first() {
        if regressions.len() == 1 {
            first.statement.clone()
        } else {
            format!(
                "{} session regressions detected; #1 {}",
                regressions.len(),
                first.statement
            )
        }
    } else if cost_delta_usd <= -0.005 || wall_delta_nanos <= -1_000_000_000 {
        format!(
            "Improved: ${:.4} -> ${:.4}, wall {} ({})",
            b.cost_usd,
            a.cost_usd,
            format_duration_nanos(a.wall_nanos),
            format_signed_duration_delta(wall_delta_nanos),
        )
    } else {
        format!(
            "No regression across {} turns: ${:.4}, wall {}, {} tool errors",
            after.turns.len(),
            a.cost_usd,
            format_duration_nanos(a.wall_nanos),
            a.tool_errors,
        )
    };

    Ok(SessionDiff {
        headline,
        has_regression,
        before_session_id: before.session_id.clone(),
        after_session_id: after.session_id.clone(),
        before_dialect: before.dialect.clone(),
        after_dialect: after.dialect.clone(),
        before_turns: before.turns.len(),
        after_turns: after.turns.len(),
        before_wall_nanos: b.wall_nanos,
        after_wall_nanos: a.wall_nanos,
        wall_delta_nanos,
        before_wait_nanos: b.wait_nanos,
        after_wait_nanos: a.wait_nanos,
        wait_delta_nanos,
        before_input_tokens: b.input_tokens,
        after_input_tokens: a.input_tokens,
        before_cache_read_tokens: b.cache_read_tokens,
        after_cache_read_tokens: a.cache_read_tokens,
        before_output_tokens: b.output_tokens,
        after_output_tokens: a.output_tokens,
        before_cache_hit_ratio: b.cache_hit_ratio,
        after_cache_hit_ratio: a.cache_hit_ratio,
        before_cost_usd: b.cost_usd,
        after_cost_usd: a.cost_usd,
        cost_delta_usd,
        before_tool_errors: b.tool_errors,
        after_tool_errors: a.tool_errors,
        tools,
        regressions,
    })
}
