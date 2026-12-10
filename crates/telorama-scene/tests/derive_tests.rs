use std::collections::BTreeMap;
use telorama_scene::{
    MapEdge, Span, SpanKind, StackSample, TimeRange, critical_path, dismantle_flame_tree,
    flame_from_spans, flame_tree, heatmap_grid, percentile_nanos, red_by_service, sankey_flow,
    service_graph, service_layers, waterfall_rows,
};

fn ms(v: i64) -> i64 {
    v * 1_000_000
}

fn span(
    id: &str,
    parent: Option<&str>,
    service: &str,
    kind: SpanKind,
    start: i64,
    end: i64,
    error: bool,
) -> Span {
    Span {
        trace_id: "t1".to_string(),
        span_id: id.to_string(),
        parent_span_id: parent.map(|p| p.to_string()),
        name: format!("op-{id}"),
        kind,
        start_unix_nano: ms(start),
        end_unix_nano: ms(end),
        is_error: error,
        service: service.to_string(),
        attributes: BTreeMap::new(),
    }
}

/// The checkout shape from the workspace fixture, rebuilt in code:
/// a root, a checkout span, and children including a parallel pair and a
/// short error span that finishes last.
fn checkout_spans() -> Vec<Span> {
    vec![
        span("01", None, "frontend", SpanKind::Server, 0, 420, false),
        span(
            "02",
            Some("01"),
            "checkout",
            SpanKind::Server,
            10,
            400,
            false,
        ),
        span(
            "03",
            Some("02"),
            "product-catalog",
            SpanKind::Server,
            20,
            60,
            false,
        ),
        span(
            "04",
            Some("02"),
            "currency",
            SpanKind::Server,
            65,
            85,
            false,
        ),
        span(
            "05",
            Some("02"),
            "checkout",
            SpanKind::Client,
            88,
            262,
            false,
        ),
        span(
            "06",
            Some("05"),
            "payment",
            SpanKind::Server,
            90,
            260,
            false,
        ),
        span(
            "07",
            Some("02"),
            "inventory",
            SpanKind::Server,
            100,
            180,
            false,
        ),
        span(
            "08",
            Some("02"),
            "shipping",
            SpanKind::Server,
            270,
            380,
            false,
        ),
        span("09", Some("02"), "email", SpanKind::Server, 385, 398, true),
    ]
}

#[test]
fn waterfall_rows_are_depth_first_with_depths() {
    let spans = checkout_spans();
    let rows = waterfall_rows(&spans, "t1");
    let order: Vec<&str> = rows.iter().map(|r| r.span_id.as_str()).collect();
    assert_eq!(
        order,
        vec!["01", "02", "03", "04", "05", "06", "07", "08", "09"]
    );
    let depths: Vec<usize> = rows.iter().map(|r| r.depth).collect();
    assert_eq!(depths, vec![0, 1, 2, 2, 2, 3, 2, 2, 2]);
}

#[test]
fn self_time_subtracts_children_coverage() {
    let spans = checkout_spans();
    let rows = waterfall_rows(&spans, "t1");
    let by_id: BTreeMap<&str, i64> = rows
        .iter()
        .map(|r| (r.span_id.as_str(), r.self_time_nanos))
        .collect();
    // Root: 420 minus the checkout span's 390.
    assert_eq!(by_id["01"], ms(30));
    // Checkout: 390 minus children coverage 40+20+174+110+13 = 357.
    assert_eq!(by_id["02"], ms(33));
    // A leaf keeps its whole duration.
    assert_eq!(by_id["09"], ms(13));
}

#[test]
fn critical_path_follows_the_last_finishing_child() {
    let spans = checkout_spans();
    assert_eq!(critical_path(&spans, "t1"), vec!["01", "02", "09"]);
}

#[test]
fn critical_path_of_empty_trace_is_empty() {
    assert!(critical_path(&[], "nope").is_empty());
    assert!(waterfall_rows(&[], "nope").is_empty());
}

#[test]
fn percentile_is_nearest_rank() {
    let values = vec![40, 10, 30, 20];
    assert_eq!(percentile_nanos(&values, 50), Some(20));
    assert_eq!(percentile_nanos(&values, 95), Some(40));
    assert_eq!(percentile_nanos(&values, 100), Some(40));
    assert_eq!(percentile_nanos(&[], 95), None);
}

#[test]
fn red_counts_server_spans_when_present() {
    let spans = vec![
        span("01", None, "a", SpanKind::Server, 0, 100, false),
        span("02", None, "a", SpanKind::Server, 0, 300, true),
        span("03", None, "a", SpanKind::Client, 0, 999, false),
        span("04", None, "b", SpanKind::Internal, 0, 50, false),
    ];
    let stats = red_by_service(&spans, 2.0);
    assert_eq!(stats.len(), 2);
    let a = &stats[0];
    assert_eq!(a.service, "a");
    assert_eq!(a.calls, 2, "the client span must not double the count");
    assert_eq!(a.errors, 1);
    assert_eq!(a.error_ratio, 0.5);
    assert_eq!(a.rate_per_sec, 1.0);
    assert_eq!(a.basis, "server");
    assert_eq!(a.p50_nanos, ms(100));
    assert_eq!(a.p99_nanos, ms(300));
    let b = &stats[1];
    assert_eq!(b.basis, "all");
    assert_eq!(b.calls, 1);
}

#[test]
fn derivations_do_not_depend_on_input_order() {
    let mut spans = checkout_spans();
    let rows_a = waterfall_rows(&spans, "t1");
    let path_a = critical_path(&spans, "t1");
    // Each row's index resolves to its own span in the
    // input it was derived from (INV-89).
    for row in &rows_a {
        assert_eq!(spans[row.span_index].span_id, row.span_id);
    }
    spans.reverse();
    let rows_b = waterfall_rows(&spans, "t1");
    for row in &rows_b {
        assert_eq!(spans[row.span_index].span_id, row.span_id);
    }
    // The derivation itself is the same run of rows either
    // way. The index is a join key into the caller's slice,
    // so it is the one field that follows the input order.
    let shape = |rows: &[telorama_scene::WaterfallRow]| {
        rows.iter()
            .map(|r| (r.span_id.clone(), r.depth, r.self_time_nanos))
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(&rows_a), shape(&rows_b));
    assert_eq!(path_a, critical_path(&spans, "t1"));
}

#[test]
fn heatmap_buckets_by_duration_and_start() {
    let spans = checkout_spans();
    let range = TimeRange {
        from_unix_ms: 0,
        to_unix_ms: 1000,
    };
    let grid = heatmap_grid(&spans, range, &[0.01, 0.05, 0.1, 0.25, 0.5], 24);
    let totals: Vec<u64> = grid.rows.iter().map(|r| r.total).collect();
    // Bands bottom-up: (0,10ms], (10,50ms], (50,100ms], (100,250ms],
    // (250,500ms], overflow. The 13, 20, and 40 ms spans share the
    // second band; the two payment spans and shipping share the fourth.
    assert_eq!(totals, vec![0, 3, 1, 3, 2, 0]);
    assert_eq!(grid.max_count, 2);
    assert_eq!(grid.outside_window, 0);
    // Two cells tie at two spans; the lower band wins the scan, and in
    // it the 174 ms client span beats the 170 ms server span.
    let exemplar = grid.exemplar.expect("a busy grid has an exemplar");
    assert_eq!(exemplar.span_id, "05");
    assert_eq!(exemplar.duration_nanos, ms(174));
    assert_eq!((exemplar.row, exemplar.col), (3, 2));
}

#[test]
fn heatmap_counts_spans_outside_the_window() {
    let spans = checkout_spans();
    let range = TimeRange {
        from_unix_ms: 100,
        to_unix_ms: 200,
    };
    let grid = heatmap_grid(&spans, range, &[0.01, 0.05, 0.1, 0.25, 0.5], 24);
    // Only the inventory span starts inside [100, 200).
    assert_eq!(grid.outside_window, 8);
    let total: u64 = grid.rows.iter().map(|r| r.total).sum();
    assert_eq!(total, 1);
}

fn stack(frames: &[&str], count: u64) -> StackSample {
    StackSample {
        frames: frames.iter().map(|f| f.to_string()).collect(),
        count,
    }
}

#[test]
fn flame_tree_folds_stacks_and_orders_children() {
    let stacks = vec![
        stack(&["main", "a"], 30),
        stack(&["main", "b"], 50),
        stack(&["main", "a", "c"], 20),
        stack(&["gc"], 10),
    ];
    let tree = flame_tree(&stacks);
    assert_eq!(tree.value, 110);
    assert_eq!(tree.children.len(), 2);
    assert_eq!(tree.children[0].name, "main");
    assert_eq!(tree.children[0].value, 100);
    assert_eq!(tree.children[1].name, "gc");
    assert_eq!(tree.children[1].value, 10);
    let main = &tree.children[0];
    // a carries 30 direct plus 20 through c: 50, tying b at 50, and
    // the name breaks the tie.
    assert_eq!(main.children[0].name, "a");
    assert_eq!(main.children[0].value, 50);
    assert_eq!(main.children[1].name, "b");
    assert_eq!(main.children[0].children[0].name, "c");
    assert_eq!(main.children[0].children[0].value, 20);
}

#[test]
fn flame_from_spans_weights_self_time() {
    let spans = checkout_spans();
    let tree = flame_from_spans(&spans, "t1");
    // The tree's total is the sum of every span's self time: 500 ms.
    // That is more than the 420 ms wall clock, because the inventory
    // span runs inside the payment span's window: parallel work holds
    // self time the wall clock counts once. Self time is the honest
    // weight for a span-derived flame, and the render labels it.
    assert_eq!(tree.value, ms(500) as u64);
    assert_eq!(tree.children.len(), 1);
    assert_eq!(tree.children[0].value, ms(500) as u64);
    // The checkout span: 33 ms of self time plus 437 ms of child
    // values, the children again overlapping each other.
    assert_eq!(tree.children[0].children[0].value, ms(470) as u64);
}

#[test]
fn service_graph_edges_come_from_span_parents() {
    let spans = checkout_spans();
    let graph = service_graph(&spans, 1.0);
    assert_eq!(graph.nodes.len(), 8);
    // frontend into checkout, then checkout into its six callees.
    assert_eq!(graph.edges.len(), 7);
    let entry = graph
        .edges
        .iter()
        .find(|e| e.to == "checkout")
        .expect("the entry edge exists");
    assert_eq!(entry.from, "frontend");
    assert_eq!(entry.calls, 1);
    assert_eq!(entry.p99_nanos, ms(390));
    let email = graph
        .edges
        .iter()
        .find(|e| e.to == "email")
        .expect("the email edge exists");
    assert_eq!(email.from, "checkout");
    assert_eq!(email.calls, 1);
    assert_eq!(email.errors, 1);
}

#[test]
fn sankey_stages_spans_by_depth() {
    let spans = vec![
        span("a", None, "web", SpanKind::Server, 0, 100, false),
        span("b", Some("a"), "api", SpanKind::Server, 10, 80, false),
        span("c", Some("b"), "db", SpanKind::Client, 20, 50, false),
    ];
    let flow = sankey_flow(&spans, "other");
    assert_eq!(flow.stages, 3);
    assert_eq!(flow.residual_spans, 0);
    assert_eq!(flow.nodes.len(), 3);
    assert_eq!(flow.nodes[0].stage, 0);
    assert_eq!(flow.nodes[0].service, "web");
    assert_eq!(flow.nodes[1].stage, 1);
    assert_eq!(flow.nodes[1].service, "api");
    assert_eq!(flow.nodes[2].stage, 2);
    assert_eq!(flow.nodes[2].service, "db");
    assert_eq!(flow.links.len(), 2);
    assert!(flow.links.iter().all(|l| l.value == 1 && !l.from_residual));
}

#[test]
fn sankey_same_service_steps_are_flow() {
    let spans = vec![
        span("a", None, "web", SpanKind::Server, 0, 100, false),
        span("b", Some("a"), "web", SpanKind::Internal, 10, 60, false),
    ];
    let flow = sankey_flow(&spans, "other");
    assert_eq!(flow.nodes.len(), 2);
    assert_eq!(flow.nodes[0].stage, 0);
    assert_eq!(flow.nodes[1].stage, 1);
    assert_eq!(flow.nodes[1].service, "web");
    assert_eq!(flow.links.len(), 1);
    assert_eq!(flow.links[0].from_service, "web");
    assert_eq!(flow.links[0].to_service, "web");
    assert_eq!(flow.links[0].value, 1);
}

#[test]
fn sankey_orphans_and_cycles_enter_through_the_residual() {
    // An orphan whose parent is absent, with a child beneath it.
    let spans = vec![
        span("o", Some("missing"), "api", SpanKind::Server, 0, 90, false),
        span("p", Some("o"), "db", SpanKind::Client, 10, 40, false),
    ];
    let flow = sankey_flow(&spans, "other");
    assert_eq!(flow.residual_spans, 1);
    let residual = flow
        .nodes
        .iter()
        .find(|n| n.residual)
        .expect("the residual node exists");
    assert_eq!(residual.stage, 0);
    assert_eq!(residual.service, "other");
    assert_eq!(residual.value, 1);
    let api = flow
        .nodes
        .iter()
        .find(|n| n.service == "api")
        .expect("the orphan stages under its own service");
    assert_eq!(api.stage, 1);
    let entry = flow
        .links
        .iter()
        .find(|l| l.from_residual)
        .expect("the orphan links from the residual node");
    assert_eq!(entry.to_service, "api");
    assert_eq!(entry.value, 1);
    let child = flow
        .links
        .iter()
        .find(|l| l.to_service == "db")
        .expect("the child links from the orphan's node");
    assert_eq!(child.from_service, "api");
    assert!(!child.from_residual);

    // A two-span cycle: neither side can stage the other, so both
    // enter through the residual bucket.
    let cyclic = vec![
        span("x", Some("y"), "a", SpanKind::Server, 0, 50, false),
        span("y", Some("x"), "b", SpanKind::Server, 0, 50, false),
    ];
    let flow = sankey_flow(&cyclic, "other");
    assert_eq!(flow.residual_spans, 2);
    assert!(
        flow.nodes
            .iter()
            .filter(|n| !n.residual)
            .all(|n| n.stage == 1),
        "both cycle members stage at stage one"
    );
    assert_eq!(
        flow.links.iter().filter(|l| l.from_residual).count(),
        2,
        "both cycle members link from the residual node"
    );
}

#[test]
fn sankey_flow_conserves_on_the_fixtures() {
    let spans = vec![
        span("a", None, "web", SpanKind::Server, 0, 100, false),
        span("b", Some("a"), "api", SpanKind::Server, 10, 80, false),
        span("c", Some("a"), "api", SpanKind::Server, 15, 60, false),
        span("d", Some("b"), "db", SpanKind::Client, 20, 50, false),
        span("o", Some("missing"), "api", SpanKind::Server, 0, 30, false),
    ];
    let flow = sankey_flow(&spans, "other");
    // Every span is counted exactly once across the real nodes.
    let counted: u64 = flow
        .nodes
        .iter()
        .filter(|n| !n.residual)
        .map(|n| n.value)
        .sum();
    assert_eq!(counted, spans.len() as u64);
    // Per node: total inflow (parent links plus residual entries)
    // plus the root spans staged there equals the span count
    // exactly. Fan-out lives in the outflow figure, checked node by
    // node against the fixture: the web root parents two spans, the
    // api node parents one, the db node none.
    for node in flow.nodes.iter().filter(|n| !n.residual) {
        let inflow: u64 = flow
            .links
            .iter()
            .filter(|l| l.to_stage == node.stage && l.to_service == node.service)
            .map(|l| l.value)
            .sum();
        let roots = spans
            .iter()
            .filter(|s| s.parent_span_id.is_none() && s.service == node.service && node.stage == 0)
            .count() as u64;
        assert_eq!(
            inflow + roots,
            node.value,
            "node {} at stage {} must account for every staged span",
            node.service,
            node.stage
        );
    }
    let node = |stage: usize, service: &str| {
        flow.nodes
            .iter()
            .find(|n| n.stage == stage && n.service == service && !n.residual)
            .unwrap_or_else(|| panic!("node {service} at stage {stage} exists"))
    };
    assert_eq!(node(0, "web").outflow, 2, "the root fans out to two");
    assert_eq!(node(1, "api").outflow, 1);
    assert_eq!(node(2, "db").outflow, 0);
    // Total real outflow equals the number of spans whose parent is
    // in the set: three in this fixture.
    let total_out: u64 = flow
        .nodes
        .iter()
        .filter(|n| !n.residual)
        .map(|n| n.outflow)
        .sum();
    assert_eq!(total_out, 3);
    // The residual node's outflow is exactly the orphan count.
    let residual_out: u64 = flow
        .links
        .iter()
        .filter(|l| l.from_residual)
        .map(|l| l.value)
        .sum();
    assert_eq!(residual_out, flow.residual_spans);
    assert_eq!(flow.residual_spans, 1);
}

#[test]
fn sankey_duplicate_span_ids_stage_deterministically() {
    // Malformed telemetry: one id, two copies, one parented and
    // one a root. The canonical copy (the root, since a missing
    // parent sorts first) drives the staging walk; the parented
    // copy stages beneath its own parent. Nothing panics, every
    // copy is counted, and the flow is identical with the input
    // reversed.
    let spans = vec![
        span("x", Some("r"), "api", SpanKind::Server, 10, 50, false),
        span("r", None, "web", SpanKind::Server, 0, 100, false),
        span("x", None, "api", SpanKind::Server, 0, 90, false),
    ];
    let flow = sankey_flow(&spans, "other");
    let mut reversed = spans.clone();
    reversed.reverse();
    assert_eq!(flow, sankey_flow(&reversed, "other"));
    assert_eq!(flow.residual_spans, 0);
    let counted: u64 = flow
        .nodes
        .iter()
        .filter(|n| !n.residual)
        .map(|n| n.value)
        .sum();
    assert_eq!(counted, 3, "every copy is counted exactly once");
    let node = |stage: usize, service: &str| {
        flow.nodes
            .iter()
            .find(|n| n.stage == stage && n.service == service && !n.residual)
            .unwrap_or_else(|| panic!("node {service} at stage {stage} exists"))
    };
    assert_eq!(node(0, "web").value, 1);
    assert_eq!(
        node(0, "api").value,
        1,
        "the canonical root copy stages at zero"
    );
    assert_eq!(
        node(1, "api").value,
        1,
        "the parented copy stages beneath its parent"
    );
    assert_eq!(node(0, "web").outflow, 1);
}

#[test]
fn sankey_edge_cases_hold() {
    // A span that is its own parent cycles on itself and enters
    // through the residual.
    let selfish = vec![span("s", Some("s"), "api", SpanKind::Server, 0, 10, false)];
    let flow = sankey_flow(&selfish, "other");
    assert_eq!(flow.residual_spans, 1);
    assert_eq!(flow.stages, 2);
    // A tail hanging into a cycle stages beneath the cycle member
    // it hangs from; only the cycle members enter through the
    // residual.
    let spans = vec![
        span("x", Some("y"), "api", SpanKind::Server, 0, 50, false),
        span("y", Some("x"), "db", SpanKind::Server, 0, 50, false),
        span("z", Some("x"), "web", SpanKind::Client, 10, 20, false),
    ];
    let flow = sankey_flow(&spans, "other");
    assert_eq!(flow.residual_spans, 2);
    let z = flow
        .nodes
        .iter()
        .find(|n| n.service == "web")
        .expect("the tail stages");
    assert_eq!(z.stage, 2);
    // Span ids shared across traces stage independently: the same
    // id is a root in both traces and parents a child in one.
    let mut t2_root = span("a", None, "web", SpanKind::Server, 0, 100, false);
    t2_root.trace_id = "t2".to_string();
    let mut t2_child = span("b", Some("a"), "api", SpanKind::Server, 10, 50, false);
    t2_child.trace_id = "t2".to_string();
    let spans = vec![
        span("a", None, "web", SpanKind::Server, 0, 100, false),
        t2_root,
        t2_child,
    ];
    let flow = sankey_flow(&spans, "other");
    let web = flow
        .nodes
        .iter()
        .find(|n| n.service == "web" && n.stage == 0)
        .expect("the roots stage");
    assert_eq!(web.value, 2);
    assert_eq!(web.outflow, 1);
    // Empty input is an empty flow.
    let flow = sankey_flow(&[], "other");
    assert_eq!(flow.stages, 0);
    assert!(flow.nodes.is_empty());
    assert_eq!(flow.residual_spans, 0);
}

// ----------------------------------------------------------------
// Round 4 scale proof. The recipes are fixed arithmetic, so the
// shapes below are the same on every run and every machine.
// Each ceiling is ten times the first hosted run's measured
// figure, rounded up to the nearest hundred milliseconds,
// per INV-70.

const SCALE_SERVICES: [&str; 8] = [
    "web", "api", "db", "cache", "queue", "worker", "auth", "search",
];

/// Ten thousand spans in one trace. A chain one thousand deep,
/// one hundred hub roots with eighty children each, and nine
/// hundred orphans naming a parent the data does not contain.
fn scale_spans_single_trace() -> Vec<Span> {
    let mut spans = Vec::with_capacity(10_000);
    for i in 0..1000 {
        let parent = (i > 0).then(|| format!("c{:04}", i - 1));
        spans.push(span(
            &format!("c{i:04}"),
            parent.as_deref(),
            SCALE_SERVICES[i % 8],
            SpanKind::Server,
            i as i64,
            i as i64 + 5,
            false,
        ));
    }
    for h in 0..100 {
        let hub = format!("h{h:03}");
        spans.push(span(
            &hub,
            None,
            SCALE_SERVICES[h % 8],
            SpanKind::Server,
            0,
            500,
            false,
        ));
        for j in 0..80 {
            spans.push(span(
                &format!("k{h:03}-{j:02}"),
                Some(&hub),
                SCALE_SERVICES[(h + j) % 8],
                SpanKind::Client,
                j as i64,
                j as i64 + 3,
                false,
            ));
        }
    }
    for o in 0..900 {
        spans.push(span(
            &format!("o{o:03}"),
            Some("absent"),
            SCALE_SERVICES[o % 8],
            SpanKind::Server,
            0,
            2,
            false,
        ));
    }
    assert_eq!(spans.len(), 10_000);
    spans
}

#[test]
fn sankey_flow_conserves_at_ten_thousand_spans() {
    let spans = scale_spans_single_trace();
    let started = std::time::Instant::now();
    let flow = sankey_flow(&spans, "other");
    // Measured at 102 milliseconds on the first hosted run
    // of the final code. The ceiling is ten times that,
    // rounded up to the nearest hundred milliseconds, enforced in
    // release builds so parallel debug runs stay reliable under load.
    #[cfg(not(debug_assertions))]
    assert!(
        started.elapsed() < std::time::Duration::from_millis(1100),
        "sankey at scale took {:?}",
        started.elapsed()
    );
    eprintln!("scale sankey single trace {:?}", started.elapsed());
    // The chain stages one thousand deep, and every span is
    // counted exactly once across the real nodes.
    assert_eq!(flow.stages, 1000);
    let counted: u64 = flow
        .nodes
        .iter()
        .filter(|n| !n.residual)
        .map(|n| n.value)
        .sum();
    assert_eq!(counted, 10_000);
    // The nine hundred orphans enter through the residual.
    assert_eq!(flow.residual_spans, 900);
    // Total inflow plus staged roots equals the span count.
    let inflow: u64 = flow.links.iter().map(|l| l.value).sum();
    let roots = spans.iter().filter(|s| s.parent_span_id.is_none()).count() as u64;
    assert_eq!(inflow + roots, 10_000);
    // The per-node identity of INV-59, checked at scale. For
    // every node, inflow plus the roots staged there equals
    // the node's count exactly.
    for node in flow.nodes.iter().filter(|n| !n.residual) {
        let node_inflow: u64 = flow
            .links
            .iter()
            .filter(|l| l.to_stage == node.stage && l.to_service == node.service)
            .map(|l| l.value)
            .sum();
        let node_roots = spans
            .iter()
            .filter(|s| s.parent_span_id.is_none() && s.service == node.service && node.stage == 0)
            .count() as u64;
        assert_eq!(
            node_inflow + node_roots,
            node.value,
            "node {} at stage {} must account for every staged span",
            node.service,
            node.stage
        );
    }
    // The residual node's outflow is exactly the orphan count.
    let residual_out: u64 = flow
        .links
        .iter()
        .filter(|l| l.from_residual)
        .map(|l| l.value)
        .sum();
    assert_eq!(residual_out, flow.residual_spans);
}

#[test]
fn sankey_flow_holds_across_a_thousand_traces() {
    // The same span count spread over one thousand traces, the
    // shape that convicts or clears the staging walk's per-trace
    // index rebuild named in docs/SCALE-DESIGN.md.
    let mut spans = Vec::with_capacity(10_000);
    for t in 0..1000 {
        let trace = format!("mt{t:04}");
        for i in 0..10 {
            let mut s = span(
                &format!("s{i}"),
                (i > 0).then(|| format!("s{}", i - 1)).as_deref(),
                SCALE_SERVICES[(t + i) % 8],
                SpanKind::Server,
                i as i64,
                i as i64 + 2,
                false,
            );
            s.trace_id = trace.clone();
            spans.push(s);
        }
    }
    assert_eq!(spans.len(), 10_000);
    let started = std::time::Instant::now();
    let flow = sankey_flow(&spans, "other");
    // The pre-fix code measured 717 milliseconds here. The
    // fixed code measures 82, and the ceiling is ten times
    // that, enforced in release builds so parallel debug test runs
    // do not flake on a loaded machine.
    #[cfg(not(debug_assertions))]
    assert!(
        started.elapsed() < std::time::Duration::from_millis(900),
        "many-trace sankey took {:?}",
        started.elapsed()
    );
    eprintln!("scale sankey many traces {:?}", started.elapsed());
    let counted: u64 = flow
        .nodes
        .iter()
        .filter(|n| !n.residual)
        .map(|n| n.value)
        .sum();
    assert_eq!(counted, 10_000);
    assert_eq!(flow.residual_spans, 0);
    assert_eq!(flow.stages, 10);
}

#[test]
fn profile_holds_at_a_hundred_thousand_samples() {
    // Two hundred stacks whose counts sum to exactly one
    // hundred thousand samples, the last stack taking the
    // remainder so the total is exact by construction.
    let mut stacks: Vec<StackSample> = Vec::new();
    let mut assigned: u64 = 0;
    for i in 0..199 {
        let count = (i * 37 % 400) + 100;
        assigned += count;
        stacks.push(StackSample {
            frames: vec![
                "root".to_string(),
                format!("svc-{}", i % 10),
                format!("fn-{i}"),
            ],
            count,
        });
    }
    stacks.push(StackSample {
        frames: vec![
            "root".to_string(),
            "svc-0".to_string(),
            "fn-last".to_string(),
        ],
        count: 100_000 - assigned,
    });
    let started = std::time::Instant::now();
    let tree = flame_tree(&stacks);
    assert_eq!(tree.value, 100_000);
    // The heatmap over the trace fixture accounts for every
    // span, in a bucket or in the outside count.
    let spans = scale_spans_single_trace();
    let grid = heatmap_grid(
        &spans,
        TimeRange {
            from_unix_ms: 0,
            to_unix_ms: 20_000,
        },
        &[0.001, 0.005, 0.010],
        10,
    );
    let bucketed: u64 = grid.rows.iter().map(|r| r.total).sum();
    assert_eq!(bucketed + grid.outside_window as u64, 10_000);
    assert_eq!(grid.outside_window, 0);
    // Measured at 16 milliseconds on the first hosted run
    // of the final code. The ceiling is ten times that,
    // rounded up to the nearest hundred milliseconds, enforced in
    // release builds.
    #[cfg(not(debug_assertions))]
    assert!(
        started.elapsed() < std::time::Duration::from_millis(200),
        "profile at scale took {:?}",
        started.elapsed()
    );
    eprintln!("scale profile {:?}", started.elapsed());
}

/// The cyclic shape a malformed export produces through a
/// repeated span id: a, then b, then c, then b again under c, so
/// the children of b include c and the children of c include b.
fn cyclic_spans() -> Vec<Span> {
    vec![
        span("a", None, "web", SpanKind::Server, 0, 100, false),
        span("b", Some("a"), "api", SpanKind::Server, 10, 90, false),
        span("c", Some("b"), "db", SpanKind::Server, 20, 80, false),
        span("b", Some("c"), "api", SpanKind::Server, 30, 70, false),
    ]
}

#[test]
fn waterfall_rows_terminate_on_a_cyclic_trace() {
    // INV-82 and INV-89: every occurrence is emitted once
    // and the children of b hang from its first occurrence,
    // so the second b carries no children and the walk stops
    // instead of following the b-c cycle forever.
    let rows = waterfall_rows(&cyclic_spans(), "t1");
    let ids: Vec<&str> = rows.iter().map(|r| r.span_id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "c", "b"]);
    let depths: Vec<usize> = rows.iter().map(|r| r.depth).collect();
    assert_eq!(depths, [0, 1, 2, 3]);
}

#[test]
fn critical_path_stops_at_the_first_repeated_span() {
    // INV-82: the walk follows the latest-finishing child until
    // that choice would revisit a span already on the path.
    let path = critical_path(&cyclic_spans(), "t1");
    assert_eq!(path, ["a", "b", "c"]);
}

#[test]
fn flame_from_spans_terminates_on_a_cyclic_trace() {
    // INV-82 and INV-89: the recursive builder used to
    // recurse forever on this shape. Every occurrence builds
    // once and the children of b hang from its first
    // occurrence, so the tree is the a-b-c-b chain and the
    // repeated b builds as a leaf.
    let tree = flame_from_spans(&cyclic_spans(), "t1");
    assert_eq!(tree.children.len(), 1);
    let a = &tree.children[0];
    assert_eq!(a.children.len(), 1);
    let b = &a.children[0];
    assert_eq!(b.children.len(), 1);
    let c = &b.children[0];
    assert_eq!(c.children.len(), 1);
    let repeated_b = &c.children[0];
    assert!(repeated_b.children.is_empty());
}

#[test]
fn service_layers_collapse_a_cycle_to_one_layer() {
    // INV-82: api and db call each other, so they share a layer;
    // the feeder and the exit keep their longest-path layers.
    let spans = vec![
        span("s1", None, "web", SpanKind::Server, 0, 100, false),
        span("s2", Some("s1"), "api", SpanKind::Client, 10, 90, false),
        span("s3", Some("s2"), "db", SpanKind::Client, 20, 80, false),
        span("s4", Some("s3"), "api", SpanKind::Client, 30, 70, false),
        span("s5", Some("s3"), "cache", SpanKind::Client, 30, 60, false),
    ];
    let graph = service_graph(&spans, 10.0);
    let layers = service_layers(&graph);
    assert_eq!(layers["web"], 0);
    assert_eq!(layers["api"], 1);
    assert_eq!(layers["db"], 1);
    assert_eq!(layers["cache"], 2);
    assert_eq!(layers.len(), 4);
}

#[test]
fn service_layers_ignore_edges_that_name_an_absent_service() {
    // INV-86: a hand-built graph whose edges name a service
    // outside its nodes layers its named services and does not
    // panic.
    let spans = vec![
        span("s1", None, "web", SpanKind::Server, 0, 100, false),
        span("s2", Some("s1"), "api", SpanKind::Client, 10, 90, false),
    ];
    let mut graph = service_graph(&spans, 10.0);
    graph.edges.push(MapEdge {
        from: "web".to_string(),
        to: "ghost".to_string(),
        calls: 1,
        errors: 0,
        p50_nanos: 0,
        p99_nanos: 0,
    });
    graph.edges.push(MapEdge {
        from: "ghost".to_string(),
        to: "api".to_string(),
        calls: 1,
        errors: 0,
        p50_nanos: 0,
        p99_nanos: 0,
    });
    let layers = service_layers(&graph);
    assert_eq!(layers.len(), 2);
    assert_eq!(layers["web"], 0);
    assert_eq!(layers["api"], 1);
}

#[test]
fn flame_from_spans_builds_a_very_deep_chain() {
    // INV-86: the iterative builder assembles a chain far
    // deeper than a call stack survives, with the root value
    // the recursion produced where it survived.
    let depth: i64 = 50_000;
    let mut spans = Vec::new();
    for i in 0..depth {
        let id = format!("s{i}");
        let parent = (i > 0).then(|| format!("s{}", i - 1));
        spans.push(span(
            &id,
            parent.as_deref(),
            "svc",
            SpanKind::Server,
            i,
            2 * depth - i,
            false,
        ));
    }
    let root = flame_from_spans(&spans, "t1");
    assert_eq!(root.value, (2 * depth) as u64 * 1_000_000);
    let mut levels = 0usize;
    let mut node = &root;
    while let Some(child) = node.children.first() {
        levels += 1;
        node = child;
    }
    assert_eq!(levels, depth as usize);
    // Dismantle iteratively. Dropping a tree this deep would
    // recurse through the drop glue, the caller's side of the
    // same depth law the builder now obeys.
    let mut pending = vec![root];
    while let Some(mut node) = pending.pop() {
        pending.append(&mut node.children);
    }
}

#[test]
fn flame_tree_folds_a_very_deep_stack() {
    // INV-87: insert and freeze iterate, so one stack of
    // fifty thousand frames folds into a tree of that depth
    // with its count intact.
    let depth = 50_000usize;
    let frames: Vec<String> = (0..depth).map(|i| format!("f{i}")).collect();
    let stacks = vec![StackSample { frames, count: 7 }];
    let mut root = flame_tree(&stacks);
    assert_eq!(root.value, 7);
    let mut levels = 0usize;
    let mut node = &root;
    while let Some(child) = node.children.first() {
        levels += 1;
        node = child;
    }
    assert_eq!(levels, depth);
    dismantle_flame_tree(&mut root);
}

#[test]
fn extreme_timestamps_saturate_instead_of_overflowing() {
    // Round 15 (INV-88): spans and ranges at the edges of
    // i64 produce defined figures, never an overflow.
    let mut wide = span("a", None, "web", SpanKind::Server, 0, 1, false);
    wide.start_unix_nano = i64::MIN;
    wide.end_unix_nano = i64::MAX;
    assert_eq!(wide.duration_nanos(), i64::MAX);
    let mut backwards = span("b", None, "web", SpanKind::Server, 0, 1, false);
    backwards.start_unix_nano = i64::MAX;
    backwards.end_unix_nano = i64::MIN;
    assert_eq!(backwards.duration_nanos(), 0);
    let range = TimeRange {
        from_unix_ms: i64::MIN,
        to_unix_ms: i64::MAX,
    };
    assert!(range.seconds().is_finite());
    let grid = heatmap_grid(&[wide.clone(), backwards.clone()], range, &[1.0], 24);
    assert_eq!(grid.rows.len(), 2);
    // The self-time interval merge over a child clipped to
    // the parent's full span saturates too.
    let mut child = span("c", Some("a"), "api", SpanKind::Internal, 0, 1, false);
    child.start_unix_nano = i64::MIN;
    child.end_unix_nano = i64::MAX;
    let rows = waterfall_rows(&[wide.clone(), child], "t1");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].self_time_nanos, 0);
    let incident = telorama_scene::incident_scene(&[wide, backwards], None, "sweep test")
        .expect("an incident composes over extreme spans");
    assert!(incident.context.range.to_unix_ms >= incident.context.range.from_unix_ms);
}

#[test]
fn duplicate_span_ids_each_get_their_own_row() {
    // Round 16 (INV-89): two spans share id x under one
    // root, the client and server copies of one call. Each
    // copy gets its own row with its own self time, and the
    // child naming x hangs from the first copy in canonical
    // order.
    let root = span("r", None, "web", SpanKind::Server, 0, 100, false);
    let client = span("x", Some("r"), "client", SpanKind::Client, 10, 40, false);
    let child = span("c", Some("x"), "db", SpanKind::Client, 12, 20, false);
    let server = span("x", Some("r"), "server", SpanKind::Server, 50, 90, false);
    let spans = vec![root, client, child, server];
    let rows = waterfall_rows(&spans, "t1");
    assert_eq!(rows.len(), 4);
    let order: Vec<(&str, usize)> = rows
        .iter()
        .map(|r| (r.span_id.as_str(), r.span_index))
        .collect();
    assert_eq!(order, vec![("r", 0), ("x", 1), ("c", 2), ("x", 3)]);
    // The client copy carries the child, so its self time
    // is its 30 minus the child's 8. The server copy keeps
    // its whole 40.
    assert_eq!(rows[1].self_time_nanos, ms(22));
    assert_eq!(rows[1].depth, 1);
    assert_eq!(rows[2].depth, 2);
    assert_eq!(rows[3].self_time_nanos, ms(40));
    assert_eq!(rows[3].depth, 1);
    // The flame tree counts both copies too.
    let flame = flame_from_spans(&spans, "t1");
    assert_eq!(flame.value, ms(100) as u64);
}

#[test]
fn service_graph_resolves_a_shared_parent_id_to_the_first_copy() {
    // Round 16 (INV-89): a child naming a shared parent id
    // takes its caller from the first copy in canonical
    // order, not from whichever copy arrived last. The
    // svc-b copy arrives first in the input, so an
    // arrival-order resolution would pick it.
    let spans = vec![
        span("r", None, "web", SpanKind::Server, 0, 100, false),
        span("x", Some("r"), "svc-b", SpanKind::Server, 50, 90, false),
        span("x", Some("r"), "svc-a", SpanKind::Client, 10, 40, false),
        span("c", Some("x"), "db", SpanKind::Client, 12, 20, false),
    ];
    let graph = service_graph(&spans, 100.0);
    let pairs: Vec<(&str, &str)> = graph
        .edges
        .iter()
        .map(|e| (e.from.as_str(), e.to.as_str()))
        .collect();
    assert!(pairs.contains(&("svc-a", "db")), "{pairs:?}");
    assert!(!pairs.contains(&("svc-b", "db")), "{pairs:?}");
}

#[test]
fn children_of_a_shared_id_follow_the_reached_copy() {
    // Round 16 (INV-89): the first copy of a in canonical
    // order sits inside a parent cycle with b, and the
    // second copy hangs from the root. The reached copy
    // adopts the children of a, the cycle breaks at the
    // adoption seam, and every span in the trace gets a row.
    let spans = vec![
        span("r", None, "web", SpanKind::Server, 0, 100, false),
        span("a", Some("b"), "api", SpanKind::Server, 10, 90, false),
        span("b", Some("a"), "db", SpanKind::Server, 20, 50, false),
        span("a", Some("r"), "api", SpanKind::Server, 30, 70, false),
        span("c", Some("a"), "db", SpanKind::Client, 40, 60, false),
    ];
    let rows = waterfall_rows(&spans, "t1");
    let order: Vec<(&str, usize, usize)> = rows
        .iter()
        .map(|r| (r.span_id.as_str(), r.span_index, r.depth))
        .collect();
    assert_eq!(
        order,
        vec![
            ("r", 0, 0),
            ("a", 3, 1),
            ("b", 2, 2),
            ("a", 1, 3),
            ("c", 4, 2),
        ]
    );
    // The cycled copy keeps its whole interval as self
    // time, because the children of a hang from the
    // reached copy, not from it.
    assert_eq!(rows[3].self_time_nanos, ms(80));
    // The flame tree builds every copy too, and its root
    // value is the sum of every self time in the trace.
    let flame = flame_from_spans(&spans, "t1");
    assert_eq!(flame.value, ms(170) as u64);
}

#[test]
fn unique_spans_drops_redeliveries_and_keeps_distinct_copies() {
    // Round 16 (INV-86 and INV-89): the shared boundary
    // dedup compares whole span values, so the same span
    // delivered twice enters once and two different spans
    // under one id both enter.
    let one = span("x", Some("r"), "api", SpanKind::Client, 10, 40, false);
    let two = span("x", Some("r"), "api", SpanKind::Server, 50, 90, false);
    let out = telorama_scene::unique_spans(vec![one.clone(), one, two]);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].kind, SpanKind::Client);
    assert_eq!(out[1].kind, SpanKind::Server);
}
