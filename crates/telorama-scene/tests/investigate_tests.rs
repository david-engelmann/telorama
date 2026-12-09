use telorama_scene::{
    AgentRun, AgentStep, AgentTurn, Coverage, ModelCall, Pricing, Span, SpanKind, SubagentRun,
    ToolCall, investigate, red_by_service,
};

fn span(
    trace: &str,
    id: &str,
    parent: Option<&str>,
    service: &str,
    start_ms: i64,
    end_ms: i64,
    error: bool,
) -> Span {
    Span {
        trace_id: trace.to_string(),
        span_id: id.to_string(),
        parent_span_id: parent.map(str::to_string),
        name: format!("{service} op"),
        kind: SpanKind::Server,
        start_unix_nano: start_ms * 1_000_000,
        end_unix_nano: end_ms * 1_000_000,
        is_error: error,
        service: service.to_string(),
        attributes: Default::default(),
    }
}

fn checkout_like_spans() -> Vec<Span> {
    vec![
        span("t1", "01", None, "web", 0, 100, false),
        span("t1", "02", Some("01"), "pay", 10, 90, true),
        span("t1", "03", Some("01"), "email", 20, 30, true),
        span("t1", "04", Some("01"), "pay", 30, 40, true),
        span("t1", "05", Some("01"), "pay", 40, 50, false),
    ]
}

#[test]
fn investigate_ranks_errors_before_latency_and_matches_red() {
    let spans = checkout_like_spans();
    let findings = investigate(&spans, None, 1.0);
    assert_eq!(findings.len(), 2);
    let errors = &findings[0];
    assert_eq!(errors.rank, 1);
    assert_eq!(errors.kind, "errors");
    assert_eq!(errors.subject, "pay");
    // INV-49: the finding's numbers are the RED derivation's numbers.
    let reds = red_by_service(&spans, 1.0);
    let pay = reds.iter().find(|r| r.service == "pay").expect("pay red");
    assert_eq!(pay.errors, 2);
    assert!(
        errors
            .statement
            .contains("pay carries 66.7% of the errors in the window, 2 of 3 errors"),
        "{}",
        errors.statement
    );
    assert!(errors.statement.contains("above the standing 5%"));
    // INV-50: the exemplars exist in the input.
    assert!(
        spans
            .iter()
            .any(|s| s.span_id == errors.exemplars[0] && s.is_error)
    );
    assert_eq!(errors.exemplars[1], "t1");
    let latency = &findings[1];
    assert_eq!(latency.rank, 2);
    assert_eq!(latency.kind, "latency");
    assert!(
        latency
            .statement
            .contains("pay op in pay holds the largest self time at 80 ms"),
        "{}",
        latency.statement
    );
    assert!(latency.statement.contains("on the critical path"));
    let latency_evidence: Vec<(&str, &str)> = latency
        .evidence
        .iter()
        .map(|e| (e.label.as_str(), e.value.as_str()))
        .collect();
    assert_eq!(latency_evidence[0], ("self_time", "80 ms"));
    assert_eq!(latency_evidence[2].0, "share");
    let errors_evidence: Vec<(&str, &str)> = errors
        .evidence
        .iter()
        .map(|e| (e.label.as_str(), e.value.as_str()))
        .collect();
    assert_eq!(errors_evidence[0], ("service_errors", "2"));
    assert_eq!(errors_evidence[2], ("error_ratio", "66.7%"));
    assert_eq!(errors_evidence[4], ("verdict_threshold", "5.0%"));
}

#[test]
fn investigate_is_deterministic_under_input_reordering() {
    let spans = checkout_like_spans();
    let mut shuffled = spans.clone();
    shuffled.reverse();
    let a = investigate(&spans, None, 1.0);
    let b = investigate(&shuffled, None, 1.0);
    assert_eq!(a, b);
}

fn model_call(cost: f64) -> AgentStep {
    AgentStep::ModelCall(ModelCall {
        model: "gpt-test".to_string(),
        start_unix_nano: 0,
        end_unix_nano: 1_000_000_000,
        ttft_nanos: None,
        attempts: 1,
        is_error: false,
        input_tokens: 100,
        output_tokens: 10,
        cache_read_tokens: 0,
        cache_creation_tokens: 0,
        cost_usd: cost,
    })
}

fn tool(name: &str, wait_s: i64) -> AgentStep {
    AgentStep::ToolCall(ToolCall {
        name: name.to_string(),
        start_unix_nano: 0,
        end_unix_nano: wait_s * 1_000_000_000,
        wait_nanos: wait_s * 1_000_000_000,
        is_error: false,
        decision: None,
    })
}

fn run_with_wait_and_cost() -> AgentRun {
    AgentRun {
        session_id: "sess-test".to_string(),
        dialect: "claude_code".to_string(),
        turns: vec![
            AgentTurn {
                prompt_id: "p1".to_string(),
                start_unix_nano: 0,
                end_unix_nano: 100_000_000_000,
                steps: vec![
                    model_call(0.30),
                    tool("shell", 20),
                    AgentStep::Subagent(SubagentRun {
                        agent_id: "sub-1".to_string(),
                        start_unix_nano: 0,
                        end_unix_nano: 5_000_000_000,
                        steps: vec![tool("read", 5)],
                    }),
                ],
                input_tokens: 100,
                output_tokens: 10,
                cache_read_tokens: 0,
                cache_creation_tokens: 0,
                cost_usd: 0.50,
                coverage: Coverage::default(),
            },
            AgentTurn {
                prompt_id: "p2".to_string(),
                start_unix_nano: 100_000_000_000,
                end_unix_nano: 100_000_000_000,
                steps: vec![model_call(0.10)],
                input_tokens: 50,
                output_tokens: 5,
                cache_read_tokens: 0,
                cache_creation_tokens: 0,
                cost_usd: 0.10,
                coverage: Coverage::default(),
            },
        ],
        coverage: Coverage {
            log_events: 4,
            spans_seen: 0,
            spans_merged: 0,
        },
        pricing: None,
    }
}

#[test]
fn investigate_wait_and_cost_findings_from_a_run() {
    let run = run_with_wait_and_cost();
    let findings = investigate(&[], Some(&run), 100.0);
    assert_eq!(findings.len(), 2);
    let wait = &findings[0];
    assert_eq!(wait.kind, "wait");
    assert!(
        wait.statement
            .contains("spent 25 s waiting on the user (25.0% of the session)"),
        "{}",
        wait.statement
    );
    assert!(wait.statement.contains("longest 20 s on shell"));
    assert_eq!(wait.exemplars, vec!["p1".to_string()]);
    let wait_evidence: Vec<(&str, &str)> = wait
        .evidence
        .iter()
        .map(|e| (e.label.as_str(), e.value.as_str()))
        .collect();
    assert_eq!(
        wait_evidence,
        vec![
            ("total_wait", "25 s"),
            ("longest_wait", "20 s"),
            ("session_wall", "100 s"),
            ("share", "25.0%"),
        ]
    );
    let cost = &findings[1];
    assert_eq!(cost.kind, "cost");
    assert!(
        cost.statement.contains(
            "most expensive turn cost $0.5000 (83.3% of the session priced cost $0.6000) on gpt-test"
        ),
        "{}",
        cost.statement
    );
    assert_eq!(cost.exemplars, vec!["p1".to_string()]);
    let cost_evidence: Vec<(&str, &str)> = cost
        .evidence
        .iter()
        .map(|e| (e.label.as_str(), e.value.as_str()))
        .collect();
    assert_eq!(
        cost_evidence,
        vec![
            ("turn_cost_usd", "$0.5000"),
            ("session_cost_usd", "$0.6000"),
            ("share", "83.3%"),
            ("model", "gpt-test"),
        ]
    );
}

#[test]
fn investigate_unpriced_only_run_names_the_models() {
    let mut run = run_with_wait_and_cost();
    for turn in &mut run.turns {
        turn.cost_usd = 0.0;
    }
    run.pricing = Some(Pricing {
        table_as_of: "2026-11-16".to_string(),
        priced_models: Vec::new(),
        unpriced_models: vec!["gpt-unknown-9".to_string()],
    });
    let findings = investigate(&[], Some(&run), 100.0);
    let cost = findings
        .iter()
        .find(|f| f.kind == "cost")
        .expect("an unpriced cost finding");
    assert!(cost.statement.contains("No priced cost in this session"));
    assert!(cost.statement.contains("gpt-unknown-9"));
}

#[test]
fn investigate_empty_input_is_empty() {
    assert!(investigate(&[], None, 60.0).is_empty());
}

#[test]
fn investigate_tolerates_a_non_finite_cost() {
    // Round 15 (INV-88): a run whose turn costs include a
    // NaN yields no cost finding and no panic, where the
    // leader selection once unwrapped a comparison that
    // NaN makes undefined.
    let mut run = run_with_wait_and_cost();
    run.turns[0].cost_usd = f64::NAN;
    let findings = investigate(&[], Some(&run), 100.0);
    assert!(findings.iter().all(|f| f.kind != "cost"));
}

#[test]
fn investigate_latency_names_the_occurrence_that_owns_the_self_time() {
    // Round 16 (INV-89): two spans share id x. The copy in
    // service slow holds the largest self time, and the
    // copy in service fast stands last in input order,
    // where a join by id alone would name it instead.
    let spans = vec![
        span("t1", "r", None, "web", 0, 100, false),
        span("t1", "x", Some("r"), "slow", 10, 90, false),
        span("t1", "x", Some("r"), "fast", 92, 96, false),
    ];
    let findings = investigate(&spans, None, 1.0);
    let latency = findings
        .iter()
        .find(|f| f.kind == "latency")
        .expect("a latency finding");
    assert!(
        latency.statement.contains("in slow holds"),
        "{}",
        latency.statement
    );
    assert!(
        !latency.statement.contains("in fast holds"),
        "{}",
        latency.statement
    );
}

#[test]
fn investigate_fanout_requires_four_calls_and_is_order_independent() {
    let three_calls = vec![
        span("t1", "root", None, "api", 0, 100, false),
        span("t1", "c1", Some("root"), "db", 10, 20, false),
        span("t1", "c2", Some("root"), "db", 20, 30, false),
        span("t1", "c3", Some("root"), "db", 30, 40, false),
    ];
    let f3 = investigate(&three_calls, None, 1.0);
    assert!(
        f3.iter().all(|f| f.kind != "fanout"),
        "three child calls must not trigger fanout: {f3:?}"
    );

    let mut four_calls = three_calls;
    four_calls.push(span("t1", "c4", Some("root"), "db", 40, 55, false));
    let f4 = investigate(&four_calls, None, 1.0);
    let fanout = f4
        .iter()
        .find(|f| f.kind == "fanout")
        .expect("four child calls to db must trigger fanout");
    assert_eq!(fanout.subject, "db");
    assert!(
        fanout.statement.contains("issued 4 calls to db"),
        "{}",
        fanout.statement
    );
    assert_eq!(fanout.exemplars, vec!["root".to_string(), "t1".to_string()]);

    let mut reversed = four_calls.clone();
    reversed.reverse();
    assert_eq!(f4, investigate(&reversed, None, 1.0));
}

#[test]
fn investigate_thrash_detects_consecutive_tool_failures() {
    fn tool_err(name: &str, is_error: bool) -> AgentStep {
        AgentStep::ToolCall(ToolCall {
            name: name.to_string(),
            start_unix_nano: 0,
            end_unix_nano: 1_000_000,
            wait_nanos: 0,
            is_error,
            decision: None,
        })
    }
    let two_err_run = AgentRun {
        session_id: "s-thrash".to_string(),
        dialect: "claude_code".to_string(),
        turns: vec![AgentTurn {
            prompt_id: "p1".to_string(),
            start_unix_nano: 0,
            end_unix_nano: 10_000_000,
            steps: vec![
                tool_err("bash", true),
                model_call(0.01),
                tool_err("bash", true),
                tool_err("bash", false),
                tool_err("bash", true),
            ],
            input_tokens: 100,
            output_tokens: 10,
            cache_read_tokens: 0,
            cache_creation_tokens: 0,
            cost_usd: 0.01,
            coverage: Coverage::default(),
        }],
        coverage: Coverage::default(),
        pricing: None,
    };
    assert!(
        investigate(&[], Some(&two_err_run), 1.0)
            .iter()
            .all(|f| f.kind != "thrash")
    );

    let three_err_run = AgentRun {
        session_id: "s-thrash".to_string(),
        dialect: "claude_code".to_string(),
        turns: vec![
            AgentTurn {
                prompt_id: "p1".to_string(),
                start_unix_nano: 0,
                end_unix_nano: 10_000_000,
                steps: vec![
                    tool_err("bash", true),
                    model_call(0.01),
                    tool_err("bash", true),
                ],
                input_tokens: 100,
                output_tokens: 10,
                cache_read_tokens: 0,
                cache_creation_tokens: 0,
                cost_usd: 0.01,
                coverage: Coverage::default(),
            },
            AgentTurn {
                prompt_id: "p2".to_string(),
                start_unix_nano: 10_000_000,
                end_unix_nano: 20_000_000,
                steps: vec![tool_err("bash", true)],
                input_tokens: 100,
                output_tokens: 10,
                cache_read_tokens: 0,
                cache_creation_tokens: 0,
                cost_usd: 0.01,
                coverage: Coverage::default(),
            },
        ],
        coverage: Coverage::default(),
        pricing: None,
    };
    let findings = investigate(&[], Some(&three_err_run), 1.0);
    let thrash = findings
        .iter()
        .find(|f| f.kind == "thrash")
        .expect("three consecutive failing bash calls must trigger thrash");
    assert_eq!(thrash.subject, "bash");
    assert!(
        thrash
            .statement
            .contains("bash failed 3 consecutive times across 2 turns")
    );
    assert_eq!(thrash.exemplars, vec!["p1".to_string(), "p2".to_string()]);
}

#[test]
fn investigate_cache_checks_multi_turn_threshold_and_hit_ratio() {
    let mut single_turn = AgentRun {
        session_id: "s-cache".to_string(),
        dialect: "claude_code".to_string(),
        turns: vec![AgentTurn {
            prompt_id: "p1".to_string(),
            start_unix_nano: 0,
            end_unix_nano: 1_000_000,
            steps: vec![model_call(0.1)],
            input_tokens: 15_000,
            output_tokens: 100,
            cache_read_tokens: 0,
            cache_creation_tokens: 0,
            cost_usd: 0.1,
            coverage: Coverage::default(),
        }],
        coverage: Coverage::default(),
        pricing: None,
    };
    assert!(
        investigate(&[], Some(&single_turn), 1.0)
            .iter()
            .all(|f| f.kind != "cache")
    );

    single_turn.turns.push(AgentTurn {
        prompt_id: "p2".to_string(),
        start_unix_nano: 1_000_000,
        end_unix_nano: 2_000_000,
        steps: vec![model_call(0.1)],
        input_tokens: 5_000,
        output_tokens: 100,
        cache_read_tokens: 2_000,
        cache_creation_tokens: 0,
        cost_usd: 0.1,
        coverage: Coverage::default(),
    });
    let findings = investigate(&[], Some(&single_turn), 1.0);
    let cache = findings
        .iter()
        .find(|f| f.kind == "cache")
        .expect("low cache hit across >=2 turns with >=10k uncached input must trigger cache");
    assert_eq!(cache.subject, "p1");
    assert!(cache.statement.contains("9.1%"), "{}", cache.statement);
    assert_eq!(cache.exemplars, vec!["p1".to_string()]);

    // Healthy cache hit >= 25% must not fire.
    single_turn.turns[1].cache_read_tokens = 20_000;
    assert!(
        investigate(&[], Some(&single_turn), 1.0)
            .iter()
            .all(|f| f.kind != "cache")
    );
}
