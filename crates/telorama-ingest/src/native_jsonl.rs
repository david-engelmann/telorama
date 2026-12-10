//! Native JSONL transcript ingest for Claude Code and Codex CLI.
//!
//! Reads the raw line-delimited JSON files these harnesses write locally
//! (`~/.claude/projects/<project>/<session>.jsonl` for Claude Code and
//! `~/.codex/sessions/**/rollout-*.jsonl` for Codex) alongside OTLP JSON
//! exports, normalizing them into the same canonical [`AgentRun`] model.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use telorama_scene::{
    AgentRun, AgentStep, AgentTurn, Coverage, ModelCall, Pricing, ToolCall, add_costs,
};

use crate::IngestError;
use crate::pricing::{IngestOptions, PRICE_TABLE_AS_OF, price_call_with_table};

fn fail(message: impl Into<String>) -> IngestError {
    IngestError {
        message: message.into(),
    }
}

/// Howard Hinnant's civil-from-epoch algorithm returning days since
/// 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parse an RFC 3339 / ISO 8601 timestamp (`YYYY-MM-DDTHH:MM:SS(.frac)?(Z|+HH:MM|-HH:MM)`)
/// into Unix nanoseconds.
fn parse_rfc3339_nanos(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 20 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b't')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year: i64 = s[0..4].parse().ok()?;
    let month: i64 = s[5..7].parse().ok()?;
    let day: i64 = s[8..10].parse().ok()?;
    let hour: i64 = s[11..13].parse().ok()?;
    let minute: i64 = s[14..16].parse().ok()?;
    let second: i64 = s[17..19].parse().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }

    let mut idx = 19usize;
    let mut subsec_nanos: i64 = 0;
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        let start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == start {
            return None;
        }
        let frac_str = &s[start..idx];
        let mut digits = [b'0'; 9];
        for (slot, b) in digits.iter_mut().zip(frac_str.as_bytes().iter().take(9)) {
            *slot = *b;
        }
        subsec_nanos = std::str::from_utf8(&digits).ok()?.parse().ok()?;
    }

    let tz_offset_secs: i64 = if idx < bytes.len() {
        match bytes[idx] {
            b'Z' | b'z' if idx + 1 == bytes.len() => 0,
            sign @ (b'+' | b'-') if idx + 6 == bytes.len() && bytes[idx + 3] == b':' => {
                let tz_h: i64 = s[idx + 1..idx + 3].parse().ok()?;
                let tz_m: i64 = s[idx + 4..idx + 6].parse().ok()?;
                let mag = tz_h * 3600 + tz_m * 60;
                if sign == b'-' { -mag } else { mag }
            }
            _ => return None,
        }
    } else {
        0
    };

    let days = days_from_civil(year, month, day);
    let secs = days
        .checked_mul(86_400)?
        .checked_add(hour * 3600 + minute * 60 + second)?
        .checked_sub(tz_offset_secs)?;
    secs.checked_mul(1_000_000_000)?.checked_add(subsec_nanos)
}

fn timestamp_from_record(rec: &Value) -> Option<i64> {
    if let Some(ts_str) = rec.get("timestamp").and_then(Value::as_str)
        && let Some(ns) = parse_rfc3339_nanos(ts_str)
    {
        return Some(ns);
    }
    if let Some(ns) = rec.get("timestamp_unix_nano").and_then(Value::as_i64) {
        return Some(ns);
    }
    None
}

fn parse_jsonl_records(text: &str, label: &str) -> Result<Vec<Value>, IngestError> {
    let mut records = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: Value = serde_json::from_str(trimmed)
            .map_err(|e| fail(format!("{label} line {} is not valid JSON: {e}", idx + 1)))?;
        records.push(val);
    }
    if records.is_empty() {
        return Err(fail(format!(
            "{label} carries no JSONL records: nothing to build a run from"
        )));
    }
    Ok(records)
}

fn is_tool_result_only(content: Option<&Value>) -> bool {
    let Some(Value::Array(items)) = content else {
        return false;
    };
    !items.is_empty()
        && items
            .iter()
            .all(|item| item.get("type").and_then(Value::as_str) == Some("tool_result"))
}

fn new_turn(prompt_id: String, start_ns: i64) -> AgentTurn {
    AgentTurn {
        prompt_id,
        start_unix_nano: start_ns,
        end_unix_nano: start_ns,
        steps: Vec::new(),
        input_tokens: 0,
        output_tokens: 0,
        cache_read_tokens: 0,
        cache_creation_tokens: 0,
        cost_usd: 0.0,
        coverage: Coverage::default(),
    }
}

/// Build the canonical [`AgentRun`] from a native Claude Code JSONL
/// session transcript (`~/.claude/projects/<project>/<session>.jsonl`).
///
/// Pairs `assistant` `tool_use` blocks with subsequent `user`
/// `tool_result` blocks by `tool_use_id`, counts model call usage,
/// respects exported `costUSD` when present, and falls back to the
/// engine's disclosed pricing table otherwise.
pub fn parse_claude_code_jsonl(text: &str) -> Result<AgentRun, IngestError> {
    parse_claude_code_jsonl_with_options(text, &IngestOptions::default())
}

/// Build the canonical [`AgentRun`] from a native Claude Code JSONL
/// session transcript with custom ingest options.
pub fn parse_claude_code_jsonl_with_options(
    text: &str,
    options: &IngestOptions,
) -> Result<AgentRun, IngestError> {
    let records = parse_jsonl_records(text, "claude_code_jsonl")?;
    let mut session_ids = BTreeSet::new();
    for rec in &records {
        if let Some(sid) = rec
            .get("sessionId")
            .or_else(|| rec.get("session_id"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            session_ids.insert(sid.to_string());
        }
    }
    let session_id = match session_ids.len() {
        0 => {
            return Err(fail(
                "no JSONL records carry a sessionId: nothing to build a run from",
            ));
        }
        1 => session_ids.into_iter().next().expect("checked len == 1"),
        n => {
            return Err(fail(format!(
                "the JSONL export carries {n} sessions: split it and adapt one session at a time"
            )));
        }
    };

    let mut turns: Vec<AgentTurn> = Vec::new();
    let mut pending_tools: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut priced_models = BTreeSet::new();
    let mut unpriced_models = BTreeSet::new();
    let mut used_table_pricing = false;
    let mut fallback_clock = 0i64;
    let mut total_events = 0u64;

    for (idx, rec) in records.iter().enumerate() {
        let ts = timestamp_from_record(rec).unwrap_or_else(|| {
            fallback_clock += 1_000_000_000;
            fallback_clock
        });
        fallback_clock = fallback_clock.max(ts);
        let rec_type = rec.get("type").and_then(Value::as_str).unwrap_or("");
        total_events += 1;

        match rec_type {
            "user" => {
                let content = rec.get("message").and_then(|m| m.get("content"));
                if is_tool_result_only(content) {
                    if turns.is_empty() {
                        turns.push(new_turn(format!("turn-{}", turns.len() + 1), ts));
                    }
                    let current = turns.last_mut().expect("at least one turn");
                    current.end_unix_nano = current.end_unix_nano.max(ts);
                    current.coverage.log_events += 1;
                    if let Some(Value::Array(items)) = content {
                        for item in items {
                            let Some(use_id) = item.get("tool_use_id").and_then(Value::as_str)
                            else {
                                continue;
                            };
                            if let Some((t_idx, s_idx)) = pending_tools.remove(use_id)
                                && let Some(AgentStep::ToolCall(tc)) =
                                    turns[t_idx].steps.get_mut(s_idx)
                            {
                                tc.end_unix_nano = tc.end_unix_nano.max(ts);
                                tc.is_error = item
                                    .get("is_error")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false);
                                turns[t_idx].end_unix_nano = turns[t_idx].end_unix_nano.max(ts);
                            }
                        }
                    }
                } else {
                    let prompt_id = rec
                        .get("uuid")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("turn-{}", turns.len() + 1));
                    let mut turn = new_turn(prompt_id, ts);
                    turn.coverage.log_events = 1;
                    turns.push(turn);
                }
            }
            "assistant" => {
                if turns.is_empty() {
                    let pid = rec
                        .get("uuid")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("promptless-{}", idx + 1));
                    turns.push(new_turn(pid, ts));
                }
                let turn_idx = turns.len() - 1;
                let msg = rec.get("message").unwrap_or(&Value::Null);
                let usage = msg.get("usage");
                let model = msg
                    .get("model")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("unknown");

                if usage.is_some() || msg.get("model").is_some() {
                    let u = usage.unwrap_or(&Value::Null);
                    let input = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                    let output = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
                    let cache_read = u
                        .get("cache_read_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let cache_creation = u
                        .get("cache_creation_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let duration_ns = rec
                        .get("durationMs")
                        .and_then(Value::as_f64)
                        .map(|ms| (ms * 1_000_000.0).round() as i64)
                        .unwrap_or(0)
                        .max(0);
                    let start_ns = (ts - duration_ns).max(turns[turn_idx].start_unix_nano);
                    let end_ns = ts.max(start_ns);
                    let mut call = ModelCall {
                        model: model.to_string(),
                        start_unix_nano: start_ns,
                        end_unix_nano: end_ns,
                        ttft_nanos: None,
                        attempts: 1,
                        is_error: rec
                            .get("isApiErrorMessage")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        input_tokens: input,
                        output_tokens: output,
                        cache_read_tokens: cache_read,
                        cache_creation_tokens: cache_creation,
                        cost_usd: 0.0,
                    };
                    if let Some(cost) = rec
                        .get("costUSD")
                        .or_else(|| rec.get("cost_usd"))
                        .and_then(Value::as_f64)
                    {
                        call.cost_usd = cost;
                        priced_models.insert(call.model.clone());
                    } else {
                        used_table_pricing = true;
                        match price_call_with_table(&call, options.prices.as_ref()) {
                            Some(cost) => {
                                call.cost_usd = cost;
                                priced_models.insert(call.model.clone());
                            }
                            None => {
                                unpriced_models.insert(call.model.clone());
                            }
                        }
                    }

                    let turn = &mut turns[turn_idx];
                    turn.input_tokens = turn.input_tokens.saturating_add(call.input_tokens);
                    turn.output_tokens = turn.output_tokens.saturating_add(call.output_tokens);
                    turn.cache_read_tokens = turn
                        .cache_read_tokens
                        .saturating_add(call.cache_read_tokens);
                    turn.cache_creation_tokens = turn
                        .cache_creation_tokens
                        .saturating_add(call.cache_creation_tokens);
                    turn.cost_usd = add_costs(turn.cost_usd, call.cost_usd);
                    turn.end_unix_nano = turn.end_unix_nano.max(call.end_unix_nano);
                    turn.steps.push(AgentStep::ModelCall(call));
                }

                if let Some(Value::Array(blocks)) = msg.get("content") {
                    for block in blocks {
                        if block.get("type").and_then(Value::as_str) != Some("tool_use") {
                            continue;
                        }
                        let tool_name = block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_string();
                        let tc = ToolCall {
                            name: tool_name,
                            start_unix_nano: ts,
                            end_unix_nano: ts,
                            wait_nanos: 0,
                            is_error: false,
                            decision: None,
                        };
                        let step_idx = turns[turn_idx].steps.len();
                        turns[turn_idx].steps.push(AgentStep::ToolCall(tc));
                        turns[turn_idx].end_unix_nano = turns[turn_idx].end_unix_nano.max(ts);
                        if let Some(id) = block.get("id").and_then(Value::as_str) {
                            pending_tools.insert(id.to_string(), (turn_idx, step_idx));
                        }
                    }
                }

                turns[turn_idx].coverage.log_events += 1;
            }
            _ => {
                if let Some(turn) = turns.last_mut() {
                    turn.coverage.log_events += 1;
                    turn.end_unix_nano = turn.end_unix_nano.max(ts);
                }
            }
        }
    }

    if turns.is_empty() {
        return Err(fail(
            "the Claude Code JSONL export has no turns: nothing to build a run from",
        ));
    }

    let table_as_of = options
        .prices
        .as_ref()
        .map(|p| p.effective_as_of().to_string())
        .unwrap_or_else(|| PRICE_TABLE_AS_OF.to_string());
    let pricing = if used_table_pricing {
        Some(Pricing {
            table_as_of,
            priced_models: priced_models.into_iter().collect(),
            unpriced_models: unpriced_models.into_iter().collect(),
        })
    } else {
        None
    };

    Ok(AgentRun {
        session_id,
        dialect: "claude_code_jsonl".to_string(),
        turns,
        coverage: Coverage {
            log_events: total_events,
            spans_seen: 0,
            spans_merged: 0,
        },
        pricing,
    })
}

/// Build the canonical [`AgentRun`] from a native Codex CLI JSONL
/// rollout file (`~/.codex/sessions/**/rollout-*.jsonl`).
///
/// Normalizes Codex's gross `input_tokens` (which includes cached input)
/// by subtracting `cached_input_tokens`, pairs `function_call` /
/// `custom_tool_call` with its `*_output` by `call_id`, and prices calls
/// using the engine's disclosed price table.
pub fn parse_codex_jsonl(text: &str) -> Result<AgentRun, IngestError> {
    parse_codex_jsonl_with_options(text, &IngestOptions::default())
}

/// Build the canonical [`AgentRun`] from a native Codex CLI JSONL
/// rollout file with custom ingest options.
pub fn parse_codex_jsonl_with_options(
    text: &str,
    options: &IngestOptions,
) -> Result<AgentRun, IngestError> {
    let records = parse_jsonl_records(text, "codex_jsonl")?;
    let mut session_ids = BTreeSet::new();
    for rec in &records {
        let rec_type = rec.get("type").and_then(Value::as_str).unwrap_or("");
        if rec_type == "session_meta"
            && let Some(sid) = rec
                .get("payload")
                .and_then(|p| p.get("id"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        {
            session_ids.insert(sid.to_string());
        } else if let Some(sid) = rec
            .get("conversation_id")
            .or_else(|| rec.get("session_id"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            session_ids.insert(sid.to_string());
        }
    }
    let session_id = match session_ids.len() {
        0 => {
            return Err(fail(
                "no rollout records carry a session_meta.payload.id: nothing to build a run from",
            ));
        }
        1 => session_ids.into_iter().next().expect("checked len == 1"),
        n => {
            return Err(fail(format!(
                "the Codex rollout export carries {n} sessions: split it and adapt one session at a time"
            )));
        }
    };

    let mut turns: Vec<AgentTurn> = Vec::new();
    let mut pending_calls: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut current_model = "gpt-5.1-codex".to_string();
    let mut priced_models = BTreeSet::new();
    let mut unpriced_models = BTreeSet::new();
    let mut fallback_clock = 0i64;
    let mut total_events = 0u64;

    for (idx, rec) in records.iter().enumerate() {
        let ts = timestamp_from_record(rec).unwrap_or_else(|| {
            fallback_clock += 1_000_000_000;
            fallback_clock
        });
        fallback_clock = fallback_clock.max(ts);
        let rec_type = rec.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = rec.get("payload").unwrap_or(&Value::Null);
        let ptype = payload.get("type").and_then(Value::as_str).unwrap_or("");
        total_events += 1;

        match rec_type {
            "session_meta" | "turn_context" => {
                if let Some(m) = payload
                    .get("model")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    current_model = m.to_string();
                }
                if let Some(turn) = turns.last_mut() {
                    turn.coverage.log_events += 1;
                }
            }
            "event_msg" => match ptype {
                "user_message" => {
                    let mut turn = new_turn(format!("turn-{}", turns.len() + 1), ts);
                    turn.coverage.log_events = 1;
                    turns.push(turn);
                }
                "token_count" => {
                    if turns.is_empty() {
                        turns.push(new_turn(format!("promptless-{}", idx + 1), ts));
                    }
                    let turn = turns.last_mut().expect("at least one turn");
                    turn.coverage.log_events += 1;
                    turn.end_unix_nano = turn.end_unix_nano.max(ts);
                    if let Some(usage) = payload
                        .get("info")
                        .and_then(|info| info.get("last_token_usage"))
                    {
                        let gross_input = usage
                            .get("input_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        let cached = usage
                            .get("cached_input_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        let input = gross_input.saturating_sub(cached);
                        let output = usage
                            .get("output_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        let start_ns = turn
                            .steps
                            .last()
                            .map(AgentStep::end_unix_nano)
                            .unwrap_or(turn.start_unix_nano)
                            .min(ts);
                        let mut call = ModelCall {
                            model: current_model.clone(),
                            start_unix_nano: start_ns,
                            end_unix_nano: ts,
                            ttft_nanos: None,
                            attempts: 1,
                            is_error: false,
                            input_tokens: input,
                            output_tokens: output,
                            cache_read_tokens: cached,
                            cache_creation_tokens: 0,
                            cost_usd: 0.0,
                        };
                        match price_call_with_table(&call, options.prices.as_ref()) {
                            Some(cost) => {
                                call.cost_usd = cost;
                                priced_models.insert(call.model.clone());
                            }
                            None => {
                                unpriced_models.insert(call.model.clone());
                            }
                        }
                        turn.input_tokens = turn.input_tokens.saturating_add(call.input_tokens);
                        turn.output_tokens = turn.output_tokens.saturating_add(call.output_tokens);
                        turn.cache_read_tokens = turn
                            .cache_read_tokens
                            .saturating_add(call.cache_read_tokens);
                        turn.cost_usd = add_costs(turn.cost_usd, call.cost_usd);
                        turn.steps.push(AgentStep::ModelCall(call));
                    }
                }
                _ => {
                    if let Some(turn) = turns.last_mut() {
                        turn.coverage.log_events += 1;
                        turn.end_unix_nano = turn.end_unix_nano.max(ts);
                    }
                }
            },
            "response_item" => match ptype {
                "function_call" | "custom_tool_call" => {
                    if turns.is_empty() {
                        turns.push(new_turn(format!("promptless-{}", idx + 1), ts));
                    }
                    let turn_idx = turns.len() - 1;
                    let name = payload
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                        .to_string();
                    let tc = ToolCall {
                        name,
                        start_unix_nano: ts,
                        end_unix_nano: ts,
                        wait_nanos: 0,
                        is_error: false,
                        decision: None,
                    };
                    let step_idx = turns[turn_idx].steps.len();
                    turns[turn_idx].steps.push(AgentStep::ToolCall(tc));
                    turns[turn_idx].end_unix_nano = turns[turn_idx].end_unix_nano.max(ts);
                    turns[turn_idx].coverage.log_events += 1;
                    if let Some(cid) = payload.get("call_id").and_then(Value::as_str) {
                        pending_calls.insert(cid.to_string(), (turn_idx, step_idx));
                    }
                }
                "function_call_output" | "custom_tool_call_output" => {
                    if turns.is_empty() {
                        turns.push(new_turn(format!("promptless-{}", idx + 1), ts));
                    }
                    let current = turns.last_mut().expect("at least one turn");
                    current.end_unix_nano = current.end_unix_nano.max(ts);
                    current.coverage.log_events += 1;
                    if let Some(cid) = payload.get("call_id").and_then(Value::as_str)
                        && let Some((t_idx, s_idx)) = pending_calls.remove(cid)
                        && let Some(AgentStep::ToolCall(tc)) = turns[t_idx].steps.get_mut(s_idx)
                    {
                        tc.end_unix_nano = tc.end_unix_nano.max(ts);
                        let is_err = payload
                            .get("is_error")
                            .and_then(Value::as_bool)
                            .unwrap_or_else(|| {
                                payload
                                    .get("output")
                                    .and_then(Value::as_str)
                                    .is_some_and(|out| {
                                        out.contains("Process exited with code ")
                                            && !out.contains("Process exited with code 0")
                                    })
                            });
                        tc.is_error = is_err;
                        turns[t_idx].end_unix_nano = turns[t_idx].end_unix_nano.max(ts);
                    }
                }
                _ => {
                    if let Some(turn) = turns.last_mut() {
                        turn.coverage.log_events += 1;
                        turn.end_unix_nano = turn.end_unix_nano.max(ts);
                    }
                }
            },
            _ => {
                if let Some(turn) = turns.last_mut() {
                    turn.coverage.log_events += 1;
                    turn.end_unix_nano = turn.end_unix_nano.max(ts);
                }
            }
        }
    }

    if turns.is_empty() {
        return Err(fail(
            "the Codex rollout export has no turns: nothing to build a run from",
        ));
    }

    Ok(AgentRun {
        session_id,
        dialect: "codex_jsonl".to_string(),
        turns,
        coverage: Coverage {
            log_events: total_events,
            spans_seen: 0,
            spans_merged: 0,
        },
        pricing: Some(Pricing {
            table_as_of: options
                .prices
                .as_ref()
                .map(|p| p.effective_as_of().to_string())
                .unwrap_or_else(|| PRICE_TABLE_AS_OF.to_string()),
            priced_models: priced_models.into_iter().collect(),
            unpriced_models: unpriced_models.into_iter().collect(),
        }),
    })
}

/// Detect which supported agent session dialect an input export carries.
///
/// Inspects `logs_text` (OTLP `resourceLogs` for `claude_code` / `codex`,
/// or native JSONL transcripts for `claude_code_jsonl` / `codex_jsonl`)
/// before falling back to `spans_text` (`openinference` or `genai`).
pub fn detect_session_dialect(
    logs_text: Option<&str>,
    spans_text: Option<&str>,
) -> Result<&'static str, IngestError> {
    if let Some(text) = logs_text {
        let trimmed = text.trim_start();
        if trimmed.contains("\"resourceLogs\"") {
            if trimmed.contains("\"conversation.id\"") || trimmed.contains("\"codex.") {
                return Ok("codex");
            }
            return Ok("claude_code");
        }
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<Value>(line) {
                let rec_type = val.get("type").and_then(Value::as_str).unwrap_or("");
                if matches!(
                    rec_type,
                    "session_meta" | "response_item" | "event_msg" | "turn_context"
                ) {
                    return Ok("codex_jsonl");
                }
                if val.get("sessionId").is_some()
                    || (matches!(rec_type, "user" | "assistant") && val.get("message").is_some())
                {
                    return Ok("claude_code_jsonl");
                }
            }
        }
        return Err(fail(
            "could not auto-detect session log dialect: expected OTLP resourceLogs or Claude Code / Codex JSONL",
        ));
    }
    if let Some(spans) = spans_text {
        if spans.contains("openinference.span.kind") || spans.contains("llm.model_name") {
            return Ok("openinference");
        }
        return Ok("genai");
    }
    Err(fail(
        "could not auto-detect session dialect: supply logs or spans",
    ))
}

/// Parse an agent session export automatically by detecting its dialect
/// across all six supported shapes (`claude_code`, `codex`,
/// `claude_code_jsonl`, `codex_jsonl`, `genai`, and `openinference`).
pub fn parse_session_auto(
    logs_text: Option<&str>,
    spans_text: Option<&str>,
    spans: &[telorama_scene::Span],
) -> Result<AgentRun, IngestError> {
    parse_session_auto_with_options(logs_text, spans_text, spans, &IngestOptions::default())
}

/// Parse an agent session export automatically with custom ingest
/// options (recorded cost attribute overrides and user price tables).
pub fn parse_session_auto_with_options(
    logs_text: Option<&str>,
    spans_text: Option<&str>,
    spans: &[telorama_scene::Span],
    options: &IngestOptions,
) -> Result<AgentRun, IngestError> {
    let dialect = if logs_text.is_some() || spans_text.is_some() {
        detect_session_dialect(logs_text, spans_text)?
    } else if spans.iter().any(|s| {
        s.attributes.contains_key("openinference.span.kind")
            || s.attributes.contains_key("llm.model_name")
    }) {
        "openinference"
    } else {
        "genai"
    };
    match dialect {
        "claude_code" => crate::parse_claude_code_session(
            logs_text.ok_or_else(|| fail("claude_code dialect requires logs"))?,
            spans,
        ),
        "codex" => crate::parse_codex_session_with_options(
            logs_text.ok_or_else(|| fail("codex dialect requires logs"))?,
            spans,
            options,
        ),
        "claude_code_jsonl" => parse_claude_code_jsonl_with_options(
            logs_text.ok_or_else(|| fail("claude_code_jsonl dialect requires logs"))?,
            options,
        ),
        "codex_jsonl" => parse_codex_jsonl_with_options(
            logs_text.ok_or_else(|| fail("codex_jsonl dialect requires logs"))?,
            options,
        ),
        "openinference" => crate::parse_openinference_session_with_options(spans, options),
        _ => crate::parse_genai_session_with_options(spans, options),
    }
}
