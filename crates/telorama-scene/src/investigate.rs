//! The investigation layer. One pure derivation ranks where an
//! investigator should look first, from the same derived truths the
//! panels print, so the human reading the render and the agent reading
//! the payload receive the same ranking with the same evidence.
//!
//! A finding states evidence and never prescribes a remedy. Every
//! finding carries at least one exemplar that exists in the input
//! data, and a candidate with no exemplar is not emitted. At most one
//! finding per kind is emitted, in the fixed kind order errors,
//! latency, fanout, wait, cost, thrash, cache, so the list is short
//! enough to act on.

use crate::agent::{AgentRun, AgentStep};
use crate::derive::{critical_path, red_by_service, waterfall_rows};
use crate::field::{Thresholds, format_duration_nanos};
use crate::trace::{Span, SpanKind};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One evidence number behind a finding's statement, carried as
/// data so the agent reader consumes the same evidence the human
/// reads in the statement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EvidencePoint {
    /// The measure's name, such as `error_ratio`.
    pub label: String,
    /// The measured value, formatted by the field formatters.
    pub value: String,
}

fn ev(label: &str, value: String) -> EvidencePoint {
    EvidencePoint {
        label: label.to_string(),
        value,
    }
}

/// One ranked investigation marker.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    /// One-based position in the ranked list.
    pub rank: usize,
    /// One of `errors`, `latency`, `fanout`, `wait`, `cost`, `thrash`,
    /// `cache`.
    pub kind: String,
    /// What the finding is about. A service, a span, a turn, or the
    /// session, depending on the kind.
    pub subject: String,
    /// The evidence stated in one line, generated from measured
    /// values only.
    pub statement: String,
    /// The evidence numbers behind the statement, as data.
    pub evidence: Vec<EvidencePoint>,
    /// Span ids, trace ids, or prompt ids that exist in the input
    /// data and prove the statement.
    pub exemplars: Vec<String>,
}

fn pct(share: f64) -> String {
    format!("{:.1}%", share * 100.0)
}

fn errors_finding(spans: &[Span], window_seconds: f64) -> Option<Finding> {
    let reds = red_by_service(spans, window_seconds);
    let total_errors: u64 = reds.iter().map(|r| r.errors).sum();
    if total_errors == 0 {
        return None;
    }
    let mut leaders: Vec<_> = reds.iter().filter(|r| r.errors > 0).collect();
    leaders.sort_by(|a, b| {
        b.errors
            .cmp(&a.errors)
            .then_with(|| b.error_ratio.total_cmp(&a.error_ratio))
            .then_with(|| a.service.cmp(&b.service))
    });
    let leader = leaders[0];
    // The exemplar comes from the same basis RED counts on: the
    // service's server spans when it has any, all its spans when
    // it has none.
    let server_basis = spans
        .iter()
        .any(|s| s.service == leader.service && s.kind == SpanKind::Server);
    let mut error_spans: Vec<&Span> = spans
        .iter()
        .filter(|s| {
            s.service == leader.service
                && s.is_error
                && (!server_basis || s.kind == SpanKind::Server)
        })
        .collect();
    if error_spans.is_empty() {
        return None;
    }
    error_spans.sort_by(|a, b| {
        a.start_unix_nano
            .cmp(&b.start_unix_nano)
            .then_with(|| a.span_id.cmp(&b.span_id))
    });
    let exemplar = error_spans[0];
    let threshold = Thresholds::error_ratio().steps[0].above;
    let calls_word = if leader.calls == 1 { "call" } else { "calls" };
    let total_errors_word = if total_errors == 1 { "error" } else { "errors" };
    let mut statement = format!(
        "{} carries {} of the errors in the window, {} of {} {} across {} {} at {} errors",
        leader.service,
        pct(leader.errors as f64 / total_errors as f64),
        leader.errors,
        total_errors,
        total_errors_word,
        leader.calls,
        calls_word,
        pct(leader.error_ratio),
    );
    let mut evidence = vec![
        ev("service_errors", leader.errors.to_string()),
        ev("service_calls", leader.calls.to_string()),
        ev("error_ratio", pct(leader.error_ratio)),
        ev("window_errors", total_errors.to_string()),
    ];
    if leader.error_ratio >= threshold {
        statement.push_str(", above the standing 5% verdict threshold");
        evidence.push(ev("verdict_threshold", pct(threshold)));
    }
    Some(Finding {
        rank: 0,
        kind: "errors".to_string(),
        subject: leader.service.clone(),
        statement,
        evidence,
        exemplars: vec![exemplar.span_id.clone(), exemplar.trace_id.clone()],
    })
}

fn latency_finding(spans: &[Span]) -> Option<Finding> {
    if spans.is_empty() {
        return None;
    }
    let trace_ids: BTreeSet<&str> = spans.iter().map(|s| s.trace_id.as_str()).collect();
    let mut total_self: i64 = 0;
    let mut best: Option<(&Span, i64, usize)> = None;
    for trace_id in &trace_ids {
        for row in waterfall_rows(spans, trace_id) {
            total_self = total_self.saturating_add(row.self_time_nanos);
            // The row names its own occurrence, so the
            // finding names the copy its figures came from
            // even when two spans share an id (INV-89).
            let span = &spans[row.span_index];
            let better = match best {
                None => true,
                Some((best_span, best_self, best_index)) => {
                    row.self_time_nanos > best_self
                        || (row.self_time_nanos == best_self
                            && (span.span_id.as_str(), row.span_index)
                                < (best_span.span_id.as_str(), best_index))
                }
            };
            if better {
                best = Some((span, row.self_time_nanos, row.span_index));
            }
        }
    }
    let (span, self_nanos, _) = best?;
    if total_self <= 0 || self_nanos <= 0 {
        return None;
    }
    let mut statement = format!(
        "{} in {} holds the largest self time at {} ({} of the window self time)",
        span.name,
        span.service,
        format_duration_nanos(self_nanos),
        pct(self_nanos as f64 / total_self as f64),
    );
    if critical_path(spans, &span.trace_id).contains(&span.span_id) {
        statement.push_str(", on the critical path of its trace");
    }
    Some(Finding {
        rank: 0,
        kind: "latency".to_string(),
        subject: span.name.clone(),
        statement,
        evidence: vec![
            ev("self_time", format_duration_nanos(self_nanos)),
            ev("window_self_time", format_duration_nanos(total_self)),
            ev("share", pct(self_nanos as f64 / total_self as f64)),
        ],
        exemplars: vec![span.span_id.clone(), span.trace_id.clone()],
    })
}

fn fanout_finding(spans: &[Span]) -> Option<Finding> {
    if spans.len() < 5 {
        return None;
    }
    let mut sorted: Vec<&Span> = spans.iter().collect();
    sorted.sort_by(|a, b| {
        a.start_unix_nano
            .cmp(&b.start_unix_nano)
            .then_with(|| a.span_id.cmp(&b.span_id))
            .then_with(|| a.end_unix_nano.cmp(&b.end_unix_nano))
            .then_with(|| a.service.cmp(&b.service))
            .then_with(|| a.name.cmp(&b.name))
    });
    let mut parents: BTreeMap<(&str, &str), &Span> = BTreeMap::new();
    for s in &sorted {
        parents
            .entry((s.trace_id.as_str(), s.span_id.as_str()))
            .or_insert(*s);
    }

    struct Group<'a> {
        parent: &'a Span,
        count: usize,
        cumulative_nanos: i64,
        min_start: i64,
        max_end: i64,
    }

    let mut groups: BTreeMap<(&str, &str, &str), Group<'_>> = BTreeMap::new();
    for child in &sorted {
        let Some(parent_id) = child.parent_span_id.as_deref() else {
            continue;
        };
        let Some(parent) = parents.get(&(child.trace_id.as_str(), parent_id)).copied() else {
            continue;
        };
        if parent.service == child.service {
            continue;
        }
        let key = (child.trace_id.as_str(), parent_id, child.service.as_str());
        let dur = child.duration_nanos().max(0);
        groups
            .entry(key)
            .and_modify(|g| {
                g.count += 1;
                g.cumulative_nanos = g.cumulative_nanos.saturating_add(dur);
                g.min_start = g.min_start.min(child.start_unix_nano);
                g.max_end = g.max_end.max(child.end_unix_nano);
            })
            .or_insert_with(|| Group {
                parent,
                count: 1,
                cumulative_nanos: dur,
                min_start: child.start_unix_nano,
                max_end: child.end_unix_nano,
            });
    }

    let ((trace_id, parent_id, child_service), leader) = groups
        .into_iter()
        .filter(|(_, g)| g.count >= 4)
        .max_by(|(ka, ga), (kb, gb)| {
            ga.count
                .cmp(&gb.count)
                .then_with(|| ga.cumulative_nanos.cmp(&gb.cumulative_nanos))
                .then_with(|| kb.cmp(ka))
        })?;

    let elapsed_nanos = leader.max_end.saturating_sub(leader.min_start).max(0);
    Some(Finding {
        rank: 0,
        kind: "fanout".to_string(),
        subject: child_service.to_string(),
        statement: format!(
            "{} in {} issued {} calls to {} in one trace ({} cumulative across {} elapsed)",
            leader.parent.name,
            leader.parent.service,
            leader.count,
            child_service,
            format_duration_nanos(leader.cumulative_nanos),
            format_duration_nanos(elapsed_nanos),
        ),
        evidence: vec![
            ev("calls", leader.count.to_string()),
            ev("parent_service", leader.parent.service.clone()),
            ev("parent_span", parent_id.to_string()),
            ev(
                "cumulative_duration",
                format_duration_nanos(leader.cumulative_nanos),
            ),
            ev("elapsed_duration", format_duration_nanos(elapsed_nanos)),
        ],
        exemplars: vec![parent_id.to_string(), trace_id.to_string()],
    })
}

/// Every tool call in a run, subagents included, with the prompt id of
/// the turn it belongs to.
fn tool_calls(run: &AgentRun) -> Vec<(String, String, i64)> {
    let mut out = Vec::new();
    for turn in &run.turns {
        AgentStep::walk(&turn.steps, &mut |step| {
            if let AgentStep::ToolCall(tool) = step {
                out.push((turn.prompt_id.clone(), tool.name.clone(), tool.wait_nanos));
            }
        });
    }
    out
}

fn wait_finding(run: &AgentRun) -> Option<Finding> {
    let calls = tool_calls(run);
    let total_wait: i64 = calls.iter().fold(0i64, |acc, c| acc.saturating_add(c.2));
    if total_wait <= 0 || run.turns.is_empty() {
        return None;
    }
    let wall = run
        .turns
        .iter()
        .map(|t| t.end_unix_nano)
        .max()
        .unwrap_or(0)
        .saturating_sub(
            run.turns
                .iter()
                .map(|t| t.start_unix_nano)
                .min()
                .unwrap_or(0),
        );
    if wall <= 0 {
        return None;
    }
    let (prompt_id, tool, longest) = calls
        .iter()
        .filter(|c| c.2 > 0)
        .max_by(|a, b| a.2.cmp(&b.2).then_with(|| b.1.cmp(&a.1)))
        .expect("a positive total wait means a positive call");
    Some(Finding {
        rank: 0,
        kind: "wait".to_string(),
        subject: tool.clone(),
        statement: format!(
            "The agent spent {} waiting on the user ({} of the session), longest {} on {} in one turn",
            format_duration_nanos(total_wait),
            pct(total_wait as f64 / wall as f64),
            format_duration_nanos(*longest),
            tool,
        ),
        evidence: vec![
            ev("total_wait", format_duration_nanos(total_wait)),
            ev("longest_wait", format_duration_nanos(*longest)),
            ev("session_wall", format_duration_nanos(wall)),
            ev("share", pct(total_wait as f64 / wall as f64)),
        ],
        exemplars: vec![prompt_id.clone()],
    })
}

fn cost_finding(run: &AgentRun) -> Option<Finding> {
    if run.turns.is_empty() {
        return None;
    }
    let total: f64 = run.turns.iter().map(|t| t.cost_usd).sum();
    if !total.is_finite() {
        return None;
    }
    let unpriced: &[String] = run
        .pricing
        .as_ref()
        .map(|p| p.unpriced_models.as_slice())
        .unwrap_or(&[]);
    if total <= 0.0 && unpriced.is_empty() {
        return None;
    }
    if total <= 0.0 {
        return Some(Finding {
            rank: 0,
            kind: "cost".to_string(),
            subject: "session".to_string(),
            statement: format!(
                "No priced cost in this session. Unpriced models in use, {}",
                unpriced.join(", "),
            ),
            evidence: vec![ev("unpriced_models", unpriced.join(", "))],
            exemplars: vec![run.turns[0].prompt_id.clone()],
        });
    }
    let leader = run
        .turns
        .iter()
        .max_by(|a, b| {
            a.cost_usd
                .total_cmp(&b.cost_usd)
                .then_with(|| b.prompt_id.cmp(&a.prompt_id))
        })
        .expect("a non-empty run has a costliest turn");
    let mut models: BTreeSet<String> = BTreeSet::new();
    AgentStep::walk(&leader.steps, &mut |step| {
        if let AgentStep::ModelCall(call) = step {
            models.insert(call.model.clone());
        }
    });
    let models: Vec<String> = models.into_iter().collect();
    let mut statement = format!(
        "The most expensive turn cost ${:.4} ({} of the session priced cost ${:.4})",
        leader.cost_usd,
        pct(leader.cost_usd / total),
        total,
    );
    if !models.is_empty() {
        statement.push_str(&format!(" on {}", models.join(", ")));
    }
    let mut evidence = vec![
        ev("turn_cost_usd", format!("${:.4}", leader.cost_usd)),
        ev("session_cost_usd", format!("${:.4}", total)),
        ev("share", pct(leader.cost_usd / total)),
    ];
    if !models.is_empty() {
        evidence.push(ev("model", models.join(", ")));
    }
    if !unpriced.is_empty() {
        statement.push_str(&format!(
            ". Priced cost excludes unpriced models, {}",
            unpriced.join(", ")
        ));
        evidence.push(ev("unpriced_models", unpriced.join(", ")));
    }
    Some(Finding {
        rank: 0,
        kind: "cost".to_string(),
        subject: leader.prompt_id.clone(),
        statement,
        evidence,
        exemplars: vec![leader.prompt_id.clone()],
    })
}

fn thrash_finding(run: &AgentRun) -> Option<Finding> {
    let mut events: Vec<(String, String, bool)> = Vec::new();
    for turn in &run.turns {
        AgentStep::walk(&turn.steps, &mut |step| {
            if let AgentStep::ToolCall(tool) = step {
                events.push((turn.prompt_id.clone(), tool.name.clone(), tool.is_error));
            }
        });
    }
    let total_tool_errors = events.iter().filter(|(_, _, err)| *err).count();
    if total_tool_errors < 3 {
        return None;
    }

    struct Streak {
        tool: String,
        len: usize,
        prompts: Vec<String>,
    }

    let mut best: Option<Streak> = None;
    let mut current: Option<Streak> = None;

    let flush = |cand: Option<Streak>, best: &mut Option<Streak>| {
        let Some(c) = cand else {
            return;
        };
        if c.len < 3 {
            return;
        }
        let better = match best {
            None => true,
            Some(b) => {
                c.len > b.len
                    || (c.len == b.len
                        && (
                            c.tool.as_str(),
                            c.prompts.first().map(String::as_str).unwrap_or(""),
                        ) < (
                            b.tool.as_str(),
                            b.prompts.first().map(String::as_str).unwrap_or(""),
                        ))
            }
        };
        if better {
            *best = Some(c);
        }
    };

    for (prompt_id, tool_name, is_error) in events {
        if !is_error {
            flush(current.take(), &mut best);
            continue;
        }
        match &mut current {
            Some(s) if s.tool == tool_name => {
                s.len += 1;
                if !s.prompts.contains(&prompt_id) {
                    s.prompts.push(prompt_id);
                }
            }
            _ => {
                flush(current.take(), &mut best);
                current = Some(Streak {
                    tool: tool_name,
                    len: 1,
                    prompts: vec![prompt_id],
                });
            }
        }
    }
    flush(current.take(), &mut best);

    let winner = best?;
    let turns_n = winner.prompts.len();
    let turn_word = if turns_n == 1 { "turn" } else { "turns" };
    Some(Finding {
        rank: 0,
        kind: "thrash".to_string(),
        subject: winner.tool.clone(),
        statement: format!(
            "{} failed {} consecutive times across {} {} ({} total tool errors in session)",
            winner.tool, winner.len, turns_n, turn_word, total_tool_errors,
        ),
        evidence: vec![
            ev("consecutive_failures", winner.len.to_string()),
            ev("tool", winner.tool),
            ev("total_tool_errors", total_tool_errors.to_string()),
            ev("turns_affected", turns_n.to_string()),
        ],
        exemplars: winner.prompts,
    })
}

fn cache_finding(run: &AgentRun) -> Option<Finding> {
    if run.turns.len() < 2 {
        return None;
    }
    let mut total_input: u64 = 0;
    let mut total_cache_read: u64 = 0;
    let mut total_cache_write: u64 = 0;
    for turn in &run.turns {
        total_input = total_input.saturating_add(turn.input_tokens);
        total_cache_read = total_cache_read.saturating_add(turn.cache_read_tokens);
        total_cache_write = total_cache_write.saturating_add(turn.cache_creation_tokens);
    }
    let total_prompt = total_input
        .saturating_add(total_cache_read)
        .saturating_add(total_cache_write);
    if total_input < 10_000 || total_prompt == 0 {
        return None;
    }
    let hit_ratio = total_cache_read as f64 / total_prompt as f64;
    if hit_ratio >= 0.25 {
        return None;
    }
    let leader = run
        .turns
        .iter()
        .max_by(|a, b| {
            a.input_tokens
                .cmp(&b.input_tokens)
                .then_with(|| b.prompt_id.cmp(&a.prompt_id))
        })
        .expect("a multi-turn run has a peak uncached turn");
    Some(Finding {
        rank: 0,
        kind: "cache".to_string(),
        subject: leader.prompt_id.clone(),
        statement: format!(
            "Prompt cache hit rate is {} ({} cache read vs {} uncached input across {} turns); peak miss in {} ({} uncached)",
            pct(hit_ratio),
            total_cache_read,
            total_input,
            run.turns.len(),
            leader.prompt_id,
            leader.input_tokens,
        ),
        evidence: vec![
            ev("cache_hit_ratio", pct(hit_ratio)),
            ev("uncached_input_tokens", total_input.to_string()),
            ev("cache_read_tokens", total_cache_read.to_string()),
            ev("cache_creation_tokens", total_cache_write.to_string()),
            ev("peak_turn_uncached", leader.input_tokens.to_string()),
        ],
        exemplars: vec![leader.prompt_id.clone()],
    })
}

/// Rank where an investigator should look first over a span set and
/// an optional attached run. Pure and deterministic. Empty input
/// yields an empty list, never an error.
pub fn investigate(spans: &[Span], run: Option<&AgentRun>, window_seconds: f64) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(f) = errors_finding(spans, window_seconds) {
        out.push(f);
    }
    if let Some(f) = latency_finding(spans) {
        out.push(f);
    }
    if let Some(f) = fanout_finding(spans) {
        out.push(f);
    }
    if let Some(run) = run {
        if let Some(f) = wait_finding(run) {
            out.push(f);
        }
        if let Some(f) = cost_finding(run) {
            out.push(f);
        }
        if let Some(f) = thrash_finding(run) {
            out.push(f);
        }
        if let Some(f) = cache_finding(run) {
            out.push(f);
        }
    }
    for (i, finding) in out.iter_mut().enumerate() {
        finding.rank = i + 1;
    }
    out
}
