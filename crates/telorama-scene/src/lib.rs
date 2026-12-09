//! telorama-scene: the scene spec, its schema, the honesty validator, and
//! the pure derivations that turn spans into panel-ready facts.
//!
//! Correctness lives in this crate. It performs no I/O and renders
//! nothing; every public function is a deterministic function of its
//! inputs.
//!
//! # Example
//!
//! Parse a scene spec from its JSON text. The same call validates
//! it against the schema and the honesty rules, so a scene that
//! parses is a scene that may be rendered.
//!
//! ```rust
//! let text = r#"{
//!     "scene": "0.1",
//!     "title": "One request",
//!     "headline": "The request answered in 500 ms",
//!     "context": {
//!         "range": {"from_unix_ms": 0, "to_unix_ms": 1000},
//!         "provenance": {"generated_by": "agent", "question": "How long did it take?"}
//!     },
//!     "data": [{
//!         "id": "trace",
//!         "sampled": "unknown",
//!         "source": {"kind": "otlp_file", "trace_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
//!     }],
//!     "panels": [{"type": "waterfall", "data": "trace"}]
//! }"#;
//! let scene = telorama_scene::parse_scene(text).expect("the scene must validate");
//! assert_eq!(scene.title, "One request");
//! ```

#![deny(missing_docs)]

pub mod agent;
pub mod compose;
pub mod derive;
pub mod diff;
pub mod field;
pub mod frames;
pub mod investigate;
pub mod profile;
pub mod schema;
pub mod spec;
pub mod trace;
pub mod validate;

pub use agent::{
    AgentRun, AgentStateEntry, AgentStep, AgentTurn, Coverage, MAX_AGENT_NESTING, ModelCall,
    Pricing, SubagentRun, ToolCall, add_costs,
};
pub use compose::{
    agent_scene, heatmap_scene, incident_scene, incident_scene_with_theme, profile_scene,
    sankey_scene, service_map_scene, token_burn_scene, trace_scene,
};
pub use derive::{
    Exemplar, FlameNode, HeatmapGrid, HeatmapRow, MapEdge, RedStats, SankeyFlow, SankeyLink,
    SankeyNode, ServiceGraph, WaterfallRow, adopting_copy_indices, content_hash, critical_path,
    dismantle_flame_tree, flame_from_spans, flame_tree, heatmap_grid, percentile_nanos,
    red_by_service, sankey_flow, service_graph, service_layers, waterfall_rows,
};
pub use diff::{
    DiffRegression, ServiceDiffRow, SessionDiff, ToolDiffRow, TraceDiff, diff_sessions,
    diff_traces, format_signed_duration_delta, format_signed_pp_delta,
};
pub use field::{
    ThresholdStep, Thresholds, format_bytes, format_duration_nanos, format_number, format_ratio,
    format_value,
};
pub use frames::{Frame, session_frames, session_frames_with_theme};
pub use investigate::{EvidencePoint, Finding, investigate};
pub use profile::StackSample;
pub use schema::{scene_schema, scene_schema_text};
pub use spec::{
    Context, DataRef, NarrativeItem, Panel, Provenance, SCENE_VERSION, Sampling, Scene, Source,
    StatKind, Theme, TimeRange, Unit,
};
pub use trace::{Span, SpanKind, unique_spans};
pub use validate::{ValidationError, parse_scene, validate_scene_json};
