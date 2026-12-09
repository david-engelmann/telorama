use telorama_scene::{
    AgentRun, AgentStep, AgentTurn, Coverage, ModelCall, Span, SpanKind, ToolCall, diff_sessions,
    diff_traces,
};

fn span(id: &str, service: &str, dur_ms: i64, error: bool) -> Span {
    Span {
        trace_id: format!("trace-{id}"),
        span_id: id.to_string(),
        parent_span_id: None,
        name: format!("{service} op"),
        kind: SpanKind::Server,
        start_unix_nano: 0,
        end_unix_nano: dur_ms * 1_000_000,
        is_error: error,
        service: service.to_string(),
        attributes: Default::default(),
    }
}

#[test]
fn diff_traces_detects_error_and_latency_regressions_deterministically() {
    let before = vec![
        span("1", "api", 20, false),
        span("2", "checkout", 40, false),
        span("3", "checkout", 45, false),
    ];
    let after = vec![
        span("1", "api", 22, false),
        span("2", "checkout", 90, true),
        span("3", "checkout", 110, false),
    ];

    let d = diff_traces(&before, &after).expect("diff_traces must succeed");
    assert!(d.has_regression);
    assert_eq!(d.regressions.len(), 2);
    assert_eq!(d.regressions[0].kind, "errors");
    assert_eq!(d.regressions[0].subject, "checkout");
    assert_eq!(d.regressions[1].kind, "latency");
    assert_eq!(d.regressions[1].subject, "checkout");

    let mut before_rev = before;
    before_rev.reverse();
    let mut after_rev = after;
    after_rev.reverse();
    assert_eq!(d, diff_traces(&before_rev, &after_rev).unwrap());
}

#[test]
fn diff_traces_recognizes_clean_improvements() {
    let before = vec![span("1", "api", 100, true), span("2", "api", 120, false)];
    let after = vec![span("1", "api", 30, false), span("2", "api", 35, false)];
    let d = diff_traces(&before, &after).unwrap();
    assert!(!d.has_regression);
    assert!(d.regressions.is_empty());
    assert!(d.headline.starts_with("Improved:"), "{}", d.headline);
}

#[test]
fn diff_traces_refuses_empty_inputs() {
    let s = vec![span("1", "api", 10, false)];
    assert!(diff_traces(&[], &s).is_err());
    assert!(diff_traces(&s, &[]).is_err());
}

#[allow(clippy::too_many_arguments)]
fn make_run(
    id: &str,
    wall_s: i64,
    input: u64,
    cache_read: u64,
    cost: f64,
    tool_errors: usize,
) -> AgentRun {
    let mut steps = vec![AgentStep::ModelCall(ModelCall {
        model: "claude-sonnet-4-5".to_string(),
        start_unix_nano: 0,
        end_unix_nano: 1_000_000_000,
        ttft_nanos: None,
        attempts: 1,
        is_error: false,
        input_tokens: input,
        output_tokens: 100,
        cache_read_tokens: cache_read,
        cache_creation_tokens: 0,
        cost_usd: cost,
    })];
    for i in 0..tool_errors {
        steps.push(AgentStep::ToolCall(ToolCall {
            name: "bash".to_string(),
            start_unix_nano: (i as i64 + 1) * 1_000_000,
            end_unix_nano: (i as i64 + 2) * 1_000_000,
            wait_nanos: 0,
            is_error: true,
            decision: None,
        }));
    }
    AgentRun {
        session_id: id.to_string(),
        dialect: "claude_code".to_string(),
        turns: vec![AgentTurn {
            prompt_id: "p1".to_string(),
            start_unix_nano: 0,
            end_unix_nano: wall_s * 1_000_000_000,
            steps,
            input_tokens: input,
            output_tokens: 100,
            cache_read_tokens: cache_read,
            cache_creation_tokens: 0,
            cost_usd: cost,
            coverage: Coverage::logs(1, 0),
        }],
        coverage: Coverage::logs(1, 0),
        pricing: None,
    }
}

#[test]
fn diff_sessions_detects_tool_cost_cache_and_wall_regressions() {
    let before = make_run("base", 10, 1_000, 9_000, 0.02, 0);
    let after = make_run("cand", 15, 9_000, 1_000, 0.08, 2);

    let d = diff_sessions(&before, &after).expect("diff_sessions must succeed");
    assert!(d.has_regression);
    let kinds: Vec<&str> = d.regressions.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds, vec!["tool_errors", "cost", "cache", "wall"]);
    assert_eq!(d.tools.len(), 1);
    assert!(d.tools[0].regressed);
}

#[test]
fn diff_sessions_clears_when_metrics_improve() {
    let before = make_run("base", 20, 8_000, 1_000, 0.10, 2);
    let after = make_run("cand", 10, 1_000, 8_000, 0.02, 0);
    let d = diff_sessions(&before, &after).unwrap();
    assert!(!d.has_regression);
    assert!(d.regressions.is_empty());
    assert!(d.headline.starts_with("Improved:"), "{}", d.headline);
}
