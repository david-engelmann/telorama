//! The renderer's own token price table, shared by every dialect
//! that exports tokens but no cost, plus user-supplied price overrides
//! and ingest options. Prices are US dollars per million tokens.
//! Prices rot; the table date rides on every priced run so a reader
//! can judge the estimate.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use telorama_scene::ModelCall;

use crate::{IngestError, fail};

/// The date the built-in price table below was compiled.
pub const PRICE_TABLE_AS_OF: &str = "2026-11-25";

/// Default recorded span cost attributes checked when an export does
/// not name an override attribute via `--cost-attr`.
pub const DEFAULT_COST_ATTRIBUTES: &[&str] = &[
    "pi.cost_usd",
    "gen_ai.usage.cost_usd",
    "gen_ai.cost_usd",
];

/// One model's prices in US dollars per million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelPrice {
    /// Price in USD per million uncached input tokens.
    pub input: f64,
    /// Price in USD per million cached input read tokens.
    #[serde(default)]
    pub cached_input: f64,
    /// Price in USD per million output tokens.
    pub output: f64,
}

/// User-supplied model price table overriding or extending the built-in
/// price table (for example Cursor, GLM, and MiniMax models).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PriceTable {
    /// Optional ISO date describing when the custom table was compiled.
    pub as_of: Option<String>,
    /// Per-model prices keyed by canonical model identifier.
    pub models: BTreeMap<String, ModelPrice>,
}

#[derive(Debug, Deserialize)]
struct WrappedPriceTable {
    #[serde(default)]
    as_of: Option<String>,
    models: BTreeMap<String, ModelPrice>,
}

fn validate_model_prices(models: &BTreeMap<String, ModelPrice>) -> Result<(), IngestError> {
    for (model, price) in models {
        for (field, val) in [
            ("input", price.input),
            ("cached_input", price.cached_input),
            ("output", price.output),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(fail(format!(
                    "price table entry for {model:?} has invalid {field} rate {val}: expected finite non-negative USD per million tokens"
                )));
            }
        }
    }
    Ok(())
}

impl PriceTable {
    /// Parse a user price table JSON document.
    ///
    /// Accepts either a flat JSON object (`{"model": {"input": 1.0, "cached_input": 0.1, "output": 5.0}}`)
    /// or a wrapped object (`{"as_of": "2026-12-09", "models": {...}}`).
    pub fn from_json(text: &str) -> Result<Self, IngestError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(fail("price table JSON is empty"));
        }
        let value: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|e| fail(format!("price table is not valid JSON: {e}")))?;
        let Some(obj) = value.as_object() else {
            return Err(fail(
                "price table JSON must be an object mapping model names or holding {\"as_of\", \"models\"}",
            ));
        };
        let table = if obj.contains_key("models") {
            let wrapped: WrappedPriceTable = serde_json::from_value(value)
                .map_err(|e| fail(format!("invalid wrapped price table: {e}")))?;
            Self {
                as_of: wrapped.as_of.filter(|s| !s.trim().is_empty()),
                models: wrapped.models,
            }
        } else {
            let models: BTreeMap<String, ModelPrice> = serde_json::from_value(value)
                .map_err(|e| fail(format!("invalid price table entries: {e}")))?;
            Self {
                as_of: None,
                models,
            }
        };
        validate_model_prices(&table.models)?;
        Ok(table)
    }

    /// Return this table's declared date, falling back to the built-in
    /// table date when none was set.
    pub fn effective_as_of(&self) -> &str {
        self.as_of.as_deref().unwrap_or(PRICE_TABLE_AS_OF)
    }
}

/// Optional settings for session ingestion: recorded span cost
/// attributes and a user-supplied price table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IngestOptions {
    /// Span attribute names checked (in order) for pre-recorded USD
    /// cost before falling back to [`DEFAULT_COST_ATTRIBUTES`] and price tables.
    pub cost_attributes: Vec<String>,
    /// Custom price table checked before the built-in table.
    pub prices: Option<PriceTable>,
}

impl IngestOptions {
    /// Return the deduplicated list of span cost attributes to check in
    /// priority order: user-supplied names first, then [`DEFAULT_COST_ATTRIBUTES`].
    pub fn effective_cost_attributes(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for attr in &self.cost_attributes {
            let trimmed = attr.trim();
            if !trimmed.is_empty() && !out.contains(&trimmed) {
                out.push(trimmed);
            }
        }
        for &default_attr in DEFAULT_COST_ATTRIBUTES {
            if !out.contains(&default_attr) {
                out.push(default_attr);
            }
        }
        out
    }
}

fn price_exact(model: &str) -> Option<ModelPrice> {
    match model {
        "gpt-5.1" | "gpt-5.1-codex" | "gpt-5.1-codex-max" | "gpt-5" | "gpt-5-codex" => {
            Some(ModelPrice {
                input: 1.25,
                cached_input: 0.125,
                output: 10.0,
            })
        }
        "gpt-5.1-mini" | "gpt-5.1-codex-mini" | "gpt-5-mini" => Some(ModelPrice {
            input: 0.25,
            cached_input: 0.025,
            output: 2.0,
        }),
        "gpt-5.2" | "gpt-5.2-codex" | "gpt-5.3-codex" => Some(ModelPrice {
            input: 1.75,
            cached_input: 0.175,
            output: 14.0,
        }),
        "gpt-5.4" => Some(ModelPrice {
            input: 2.50,
            cached_input: 0.25,
            output: 15.0,
        }),
        "gpt-5.4-mini" => Some(ModelPrice {
            input: 0.75,
            cached_input: 0.075,
            output: 4.50,
        }),
        "gpt-5.4-nano" => Some(ModelPrice {
            input: 0.20,
            cached_input: 0.02,
            output: 1.25,
        }),
        "gpt-6-astra" => Some(ModelPrice {
            input: 10.0,
            cached_input: 1.0,
            output: 50.0,
        }),
        "gpt-6.1-sol" => Some(ModelPrice {
            input: 2.0,
            cached_input: 0.10,
            output: 10.0,
        }),
        "gpt-5-nano" => Some(ModelPrice {
            input: 0.05,
            cached_input: 0.005,
            output: 0.40,
        }),
        "codex-mini-latest" => Some(ModelPrice {
            input: 1.50,
            cached_input: 0.375,
            output: 6.0,
        }),
        "claude-sonnet-5" => Some(ModelPrice {
            input: 2.0,
            cached_input: 0.20,
            output: 10.0,
        }),
        "claude-sonnet-5.5" => Some(ModelPrice {
            input: 2.0,
            cached_input: 0.10,
            output: 10.0,
        }),
        "claude-opus-5.5" => Some(ModelPrice {
            input: 4.0,
            cached_input: 0.20,
            output: 20.0,
        }),
        "claude-opus-5" | "claude-opus-4.5" | "claude-opus-4.6" | "claude-opus-4.7"
        | "claude-opus-4.8" => Some(ModelPrice {
            input: 5.0,
            cached_input: 0.50,
            output: 25.0,
        }),
        "claude-sonnet-4.5" | "claude-sonnet-4.6" => Some(ModelPrice {
            input: 3.0,
            cached_input: 0.30,
            output: 15.0,
        }),
        "claude-haiku-4.5" => Some(ModelPrice {
            input: 1.0,
            cached_input: 0.10,
            output: 5.0,
        }),
        "claude-fable-5.2" | "claude-mythos-5.2" => Some(ModelPrice {
            input: 8.0,
            cached_input: 0.20,
            output: 40.0,
        }),
        "claude-fable-5" | "claude-mythos-5" => Some(ModelPrice {
            input: 10.0,
            cached_input: 1.0,
            output: 50.0,
        }),
        "claude-fable-5.1" | "claude-mythos-5.1" => Some(ModelPrice {
            input: 10.0,
            cached_input: 0.25,
            output: 50.0,
        }),
        _ => None,
    }
}

/// Strip one trailing date suffix from a model id, in either the
/// YYYYMMDD shape or the YYYY-MM-DD shape, returning the base id.
/// Anything else returns None, so only a date-shaped suffix is
/// ever stripped (INV-84). The cut is made only where the byte
/// before it is an ASCII dash, which keeps the slice on a char
/// boundary for any input.
fn strip_date_suffix(model: &str) -> Option<&str> {
    let bytes = model.as_bytes();
    let digits = |b: &[u8]| b.iter().all(|c| c.is_ascii_digit());
    if bytes.len() > 9 && bytes[bytes.len() - 9] == b'-' && digits(&bytes[bytes.len() - 8..]) {
        return Some(&model[..bytes.len() - 9]);
    }
    if bytes.len() > 11 {
        let t = &bytes[bytes.len() - 11..];
        if t[0] == b'-'
            && digits(&t[1..5])
            && t[5] == b'-'
            && digits(&t[6..8])
            && t[8] == b'-'
            && digits(&t[9..11])
        {
            return Some(&model[..bytes.len() - 11]);
        }
    }
    None
}

/// Read the dash version form of a model id as the table's dot
/// form, replacing a dash with a dot only where it sits between
/// two digits (INV-84).
fn dash_version_as_dots(model: &str) -> String {
    let chars: Vec<char> = model.chars().collect();
    let mut out = String::with_capacity(model.len());
    for (i, c) in chars.iter().enumerate() {
        if *c == '-'
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
        {
            out.push('.');
        } else {
            out.push(*c);
        }
    }
    out
}

fn price_for_custom(model: &str, table: &PriceTable) -> Option<ModelPrice> {
    if let Some(price) = table.models.get(model).copied() {
        return Some(price);
    }
    let base = strip_date_suffix(model).unwrap_or(model);
    if base != model
        && let Some(price) = table.models.get(base).copied()
    {
        return Some(price);
    }
    let dotted = dash_version_as_dots(base);
    if dotted != base {
        return table.models.get(&dotted).copied();
    }
    None
}

/// The table row for a model id, tolerating the snapshot shapes
/// real exports carry. Checks the custom table (when supplied) before
/// falling back to the built-in table (INV-84).
fn price_for_with_table(model: &str, custom: Option<&PriceTable>) -> Option<ModelPrice> {
    if let Some(table) = custom
        && let Some(price) = price_for_custom(model, table)
    {
        return Some(price);
    }
    if let Some(price) = price_exact(model) {
        return Some(price);
    }
    let base = strip_date_suffix(model).unwrap_or(model);
    if base != model
        && let Some(price) = price_exact(base)
    {
        return Some(price);
    }
    let dotted = dash_version_as_dots(base);
    if dotted != base {
        return price_exact(&dotted);
    }
    None
}

/// The priced cost of one call using an optional custom table before the
/// built-in table, or None when neither table has a row for the model.
pub(crate) fn price_call_with_table(call: &ModelCall, custom: Option<&PriceTable>) -> Option<f64> {
    let price = price_for_with_table(&call.model, custom)?;
    let per = |tokens: u64, rate: f64| tokens as f64 * rate / 1_000_000.0;
    Some(
        per(call.input_tokens, price.input)
            + per(call.cache_read_tokens, price.cached_input)
            + per(call.output_tokens, price.output),
    )
}

#[cfg(test)]
pub(crate) fn price_call(call: &ModelCall) -> Option<f64> {
    price_call_with_table(call, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(model: &str, input: u64, cache_read: u64, output: u64) -> ModelCall {
        ModelCall {
            model: model.to_string(),
            start_unix_nano: 0,
            end_unix_nano: 0,
            ttft_nanos: None,
            attempts: 1,
            is_error: false,
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: cache_read,
            cache_creation_tokens: 0,
            cost_usd: 0.0,
        }
    }

    /// Each figure of a row is pinned on its own: one million
    /// tokens of a single class costs exactly that class's
    /// published figure. Every row in the table is pinned here,
    /// so an edit to any figure, or a swap of two figures within
    /// a row, fails a test that names the model.
    fn row(model: &str, input: f64, cached: f64, output: f64) {
        let cases = [
            (call(model, 1_000_000, 0, 0), input),
            (call(model, 0, 1_000_000, 0), cached),
            (call(model, 0, 0, 1_000_000), output),
        ];
        for (c, expected) in cases {
            let cost = price_call(&c).unwrap_or_else(|| panic!("{model} must have a price row"));
            assert!(
                (cost - expected).abs() < 1e-9,
                "{model}: {cost} != {expected}"
            );
        }
    }

    #[test]
    fn every_table_row_is_pinned() {
        row("gpt-5.1", 1.25, 0.125, 10.0);
        row("gpt-5.1-codex", 1.25, 0.125, 10.0);
        row("gpt-5.1-codex-max", 1.25, 0.125, 10.0);
        row("gpt-5", 1.25, 0.125, 10.0);
        row("gpt-5-codex", 1.25, 0.125, 10.0);
        row("gpt-5.1-mini", 0.25, 0.025, 2.0);
        row("gpt-5.1-codex-mini", 0.25, 0.025, 2.0);
        row("gpt-5-mini", 0.25, 0.025, 2.0);
        row("gpt-5.2", 1.75, 0.175, 14.0);
        row("gpt-5.2-codex", 1.75, 0.175, 14.0);
        row("gpt-5.3-codex", 1.75, 0.175, 14.0);
        row("gpt-5-nano", 0.05, 0.005, 0.40);
        row("codex-mini-latest", 1.50, 0.375, 6.0);
        row("claude-sonnet-5", 2.0, 0.20, 10.0);
        row("claude-sonnet-5.5", 2.0, 0.10, 10.0);
        row("claude-opus-5.5", 4.0, 0.20, 20.0);
        row("claude-opus-5", 5.0, 0.50, 25.0);
        row("claude-opus-4.5", 5.0, 0.50, 25.0);
        row("claude-opus-4.6", 5.0, 0.50, 25.0);
        row("claude-opus-4.7", 5.0, 0.50, 25.0);
        row("claude-opus-4.8", 5.0, 0.50, 25.0);
        row("claude-sonnet-4.5", 3.0, 0.30, 15.0);
        row("claude-sonnet-4.6", 3.0, 0.30, 15.0);
        row("claude-haiku-4.5", 1.0, 0.10, 5.0);
        row("claude-fable-5.2", 8.0, 0.20, 40.0);
        row("claude-mythos-5.2", 8.0, 0.20, 40.0);
        row("gpt-5.4", 2.50, 0.25, 15.0);
        row("gpt-5.4-mini", 0.75, 0.075, 4.50);
        row("gpt-5.4-nano", 0.20, 0.02, 1.25);
        row("gpt-6-astra", 10.0, 1.0, 50.0);
        row("gpt-6.1-sol", 2.0, 0.10, 10.0);
        row("claude-fable-5", 10.0, 1.0, 50.0);
        row("claude-mythos-5", 10.0, 1.0, 50.0);
        row("claude-fable-5.1", 10.0, 0.25, 50.0);
        row("claude-mythos-5.1", 10.0, 0.25, 50.0);
    }

    #[test]
    fn a_model_with_no_row_is_unpriced() {
        assert!(price_call(&call("gpt-6.2", 1_000, 0, 1_000)).is_none());
        assert!(price_call(&call("claude-haiku-5.5", 1_000, 0, 1_000)).is_none());
        // INV-93: gpt-5.4-pro publishes no cached input rate, and
        // the GPT-6.2 pair waits on a real Codex export naming
        // its model string, so all three stay rowless for now.
        assert!(price_call(&call("gpt-5.4-pro", 1_000, 0, 1_000)).is_none());
        assert!(price_call(&call("gpt-6.2-astra", 1_000, 0, 1_000)).is_none());
        assert!(price_call(&call("gpt-6.2-sol", 1_000, 0, 1_000)).is_none());
    }

    #[test]
    fn cache_creation_is_never_priced() {
        let mut with_creation = call("gpt-5.2", 2_000, 0, 500);
        with_creation.cache_creation_tokens = 900;
        let plain = call("gpt-5.2", 2_000, 0, 500);
        assert_eq!(price_call(&with_creation), price_call(&plain));
    }

    #[test]
    fn dated_snapshot_ids_price_by_their_base_model() {
        // INV-84: the snapshot shapes real exports carry price at
        // the base model's row, in both providers' shapes.
        assert_eq!(
            price_call(&call("claude-sonnet-4-5-20250929", 2_000, 1_000, 500)),
            price_call(&call("claude-sonnet-4.5", 2_000, 1_000, 500))
        );
        assert_eq!(
            price_call(&call("gpt-5.1-2025-11-13", 2_000, 1_000, 500)),
            price_call(&call("gpt-5.1", 2_000, 1_000, 500))
        );
        assert_eq!(
            price_call(&call("claude-sonnet-4-5", 2_000, 1_000, 500)),
            price_call(&call("claude-sonnet-4.5", 2_000, 1_000, 500))
        );
    }

    #[test]
    fn an_unknown_base_model_stays_unpriced_after_every_transform() {
        // INV-84: the transforms never invent a row.
        assert!(price_call(&call("claude-sonnet-9-9-20250101", 1_000, 0, 1_000)).is_none());
        assert!(price_call(&call("gpt-9.9-2025-01-01", 1_000, 0, 1_000)).is_none());
        assert!(price_call(&call("claude-sonnet-4-5-2025", 1_000, 0, 1_000)).is_none());
    }

    #[test]
    fn a_non_ascii_model_id_is_unpriced_not_a_panic() {
        // INV-84 on hostile input: the suffix cut must stay on a
        // char boundary, so an id whose bytes put a multi-byte
        // character at the cut point prices nothing and returns.
        assert!(price_call(&call("ab\u{00e9}20250929", 1_000, 0, 1_000)).is_none());
        assert!(
            price_call(&call(
                "\u{00e9}\u{00e9}\u{00e9}\u{00e9}\u{00e9}",
                1_000,
                0,
                1_000
            ))
            .is_none()
        );
    }

    #[test]
    fn custom_price_table_prices_unknown_models_and_overrides_builtin() {
        let json = r#"{
            "as_of": "2026-12-09",
            "models": {
                "glm-4.7": {"input": 0.50, "cached_input": 0.05, "output": 2.0},
                "minimax-m2": {"input": 0.30, "output": 1.20}
            }
        }"#;
        let table = PriceTable::from_json(json).expect("custom table parses");
        assert_eq!(table.effective_as_of(), "2026-12-09");
        let glm = call("glm-4-7-20261201", 100_000, 320_000, 10_000);
        let cost = price_call_with_table(&glm, Some(&table)).expect("glm priced");
        // 0.1M * 0.5 + 0.32M * 0.05 + 0.01M * 2.0 = 0.05 + 0.016 + 0.02 = 0.086
        assert!((cost - 0.086).abs() < 1e-9, "cost={cost}");
        let mm = call("minimax-m2", 1_000_000, 0, 500_000);
        let mm_cost = price_call_with_table(&mm, Some(&table)).expect("minimax priced");
        assert!((mm_cost - 0.90).abs() < 1e-9, "mm_cost={mm_cost}");
    }

    #[test]
    fn custom_price_table_rejects_negative_or_bad_rates() {
        let neg = r#"{"glm-4.7": {"input": -1.0, "output": 1.0}}"#;
        let err = PriceTable::from_json(neg).expect_err("negative rate rejected");
        assert!(err.message.contains("invalid input rate"));
    }
}
