use std::{path::Path, sync::Arc};

use ccusage_adapter_common::{
    timestamps::file_mtime,
    units::{DocumentReader, UnitError},
};
use ccusage_core::{
    LoadedEntry, TimestampMs, TokenUsageRaw,
    cost::{
        EntryPricing, PriceTable, UsageGranularity, price_entry, recorded_cost,
        stored_cost_for_mode,
    },
    date_at,
    model_aliases::resolve_model_name,
    parse_ts_timestamp,
    pricing::MatchKind,
};
use jiff::tz::TimeZone as JiffTimeZone;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::cli::CostMode;

const DEFAULT_MODEL: &str = "acai-unknown";

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcaiSession {
    #[serde(default, deserialize_with = "non_empty_trimmed_string")]
    project: Option<String>,
    #[serde(default, deserialize_with = "non_empty_trimmed_string")]
    session_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty_trimmed_string")]
    model_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty_trimmed_string")]
    created_at: Option<String>,
    #[serde(default, deserialize_with = "non_empty_trimmed_string")]
    updated_at: Option<String>,
    token_usage: Option<Value>,
}

fn non_empty_trimmed_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty()))
}

#[derive(Clone, Copy, Default)]
struct AcaiUsage {
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: u64,
    cached_input_tokens: u64,
    reasoning_tokens: u64,
    estimated_cost: Option<f64>,
}

struct AcaiEntry {
    timestamp: TimestampMs,
    session_id: String,
    project: String,
    model: String,
    usage: TokenUsageRaw,
    reasoning_tokens: u64,
    cost_usd: Option<f64>,
}

pub(super) fn read_session_file(
    reader: &mut DocumentReader,
    path: &Path,
    tz: &JiffTimeZone,
    mode: CostMode,
    pricing: PriceTable<'_>,
) -> std::result::Result<Vec<LoadedEntry>, UnitError> {
    let session = reader.read_json::<AcaiSession>(path)?;
    let Some(entry) = parse_session(session, path) else {
        return Ok(Vec::new());
    };
    Ok(vec![to_loaded_entry(entry, tz, mode, pricing)])
}

fn parse_session(session: AcaiSession, path: &Path) -> Option<AcaiEntry> {
    let raw_usage = session.token_usage.as_ref()?;
    let usage = parse_token_usage(raw_usage);
    if usage.total_tokens == 0
        && usage.input_tokens == 0
        && usage.output_tokens == 0
        && usage.cached_input_tokens == 0
        && usage.reasoning_tokens == 0
    {
        return None;
    }
    let timestamp = session
        .updated_at
        .as_deref()
        .and_then(parse_ts_timestamp)
        .or_else(|| session.created_at.as_deref().and_then(parse_ts_timestamp))
        .or_else(|| file_mtime(path))
        .unwrap_or(TimestampMs::UNIX_EPOCH);
    let session_id = session.session_id.unwrap_or_else(|| {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.strip_prefix("session-"))
            .unwrap_or("unknown")
            .to_string()
    });
    Some(AcaiEntry {
        timestamp,
        session_id,
        project: session.project.unwrap_or_else(|| "acai".to_string()),
        model: session
            .model_id
            .unwrap_or_else(|| DEFAULT_MODEL.to_string()),
        usage: TokenUsageRaw {
            input_tokens: usage.input_tokens.saturating_sub(usage.cached_input_tokens),
            output_tokens: usage.output_tokens.saturating_sub(usage.reasoning_tokens),
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: usage.cached_input_tokens,
            speed: None,
            cache_creation: None,
        },
        reasoning_tokens: usage.reasoning_tokens,
        cost_usd: usage.estimated_cost,
    })
}

fn parse_token_usage(value: &Value) -> AcaiUsage {
    if let Some(total) = value.get("total").and_then(Value::as_object) {
        return usage_from_object(total);
    }
    let Some(turns) = value.as_array() else {
        return AcaiUsage::default();
    };
    let mut usage = AcaiUsage::default();
    for turn in turns.iter().filter_map(Value::as_object) {
        let turn = usage_from_object(turn);
        usage.input_tokens = usage.input_tokens.saturating_add(turn.input_tokens);
        usage.output_tokens = usage.output_tokens.saturating_add(turn.output_tokens);
        usage.total_tokens = usage.total_tokens.saturating_add(turn.total_tokens);
        usage.cached_input_tokens = usage
            .cached_input_tokens
            .saturating_add(turn.cached_input_tokens);
        usage.reasoning_tokens = usage.reasoning_tokens.saturating_add(turn.reasoning_tokens);
        usage.estimated_cost =
            Some(usage.estimated_cost.unwrap_or(0.0) + turn.estimated_cost.unwrap_or(0.0));
    }
    usage
}

fn usage_from_object(record: &Map<String, Value>) -> AcaiUsage {
    AcaiUsage {
        input_tokens: u64_field(record, "inputTokens"),
        output_tokens: u64_field(record, "outputTokens"),
        total_tokens: u64_field(record, "totalTokens"),
        cached_input_tokens: u64_field(record, "cachedInputTokens"),
        reasoning_tokens: u64_field(record, "reasoningTokens"),
        estimated_cost: f64_field(record, "estimatedCost"),
    }
}

fn u64_field(record: &Map<String, Value>, key: &str) -> u64 {
    record
        .get(key)
        .and_then(|value| {
            value.as_u64().or_else(|| {
                value
                    .as_f64()
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .map(|value| value.trunc() as u64)
            })
        })
        .unwrap_or(0)
}

fn f64_field(record: &Map<String, Value>, key: &str) -> Option<f64> {
    record
        .get(key)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn to_loaded_entry(
    entry: AcaiEntry,
    tz: &JiffTimeZone,
    mode: CostMode,
    pricing: PriceTable<'_>,
) -> LoadedEntry {
    let (cost, missing_pricing_model, estimated_pricing) = {
        let candidates = model_candidates(&entry.model);
        let candidate_refs: Vec<_> = candidates
            .iter()
            .map(|(name, kind)| (name.as_str(), *kind))
            .collect();
        let priced = price_entry(
            EntryPricing {
                usage: entry.usage,
                granularity: UsageGranularity::Aggregate,
                reasoning_tokens: entry.reasoning_tokens,
                reported_model: Some(&entry.model),
                candidates: &candidate_refs,
                stored_cost: entry.cost_usd,
                timestamp: Some(entry.timestamp),
            },
            pricing,
        );
        let missing = priced
            .missing_pricing
            .then(|| resolve_model_name(&entry.model).into_owned());
        (priced.cost, missing, priced.estimated)
    };
    LoadedEntry {
        usage: entry.usage,
        message_id: Some(format!("acai:{}", entry.session_id)),
        version: None,
        recorded_cost: entry.cost_usd,
        timestamp: entry.timestamp,
        date: date_at(entry.timestamp, tz),
        project: Arc::from("acai"),
        session_id: Arc::from(entry.session_id.as_str()),
        project_path: Arc::from(entry.project.as_str()),
        cost,
        extra_total_tokens: entry.reasoning_tokens,
        credits: None,
        message_count: None,
        model: Some(entry.model),
        usage_limit_reset_time: None,
        missing_pricing_model,
        estimated_pricing,
        stored_cost: stored_cost_for_mode(recorded_cost(entry.cost_usd), mode),
    }
}

fn model_candidates(model: &str) -> Vec<(String, MatchKind)> {
    let normalized = model.replace(':', "/");
    if normalized == model {
        return vec![(model.to_string(), MatchKind::Fuzzy)];
    }
    vec![
        (model.to_string(), MatchKind::Exact),
        (normalized, MatchKind::Fuzzy),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_colon_provider_prefixes_into_fuzzy_pricing_candidates() {
        assert_eq!(
            model_candidates("anthropic:claude-sonnet-4-20250514"),
            [
                (
                    "anthropic:claude-sonnet-4-20250514".to_string(),
                    MatchKind::Exact
                ),
                (
                    "anthropic/claude-sonnet-4-20250514".to_string(),
                    MatchKind::Fuzzy
                ),
            ]
        );
        assert_eq!(
            model_candidates("claude-sonnet-4-20250514"),
            [("claude-sonnet-4-20250514".to_string(), MatchKind::Fuzzy)]
        );
    }

    #[test]
    fn numeric_usage_fields_accept_integers_and_truncate_positive_floats() {
        let usage = parse_token_usage(&serde_json::json!({
            "total": {
                "inputTokens": 1200.9,
                "outputTokens": "bad",
                "totalTokens": 1500,
                "cachedInputTokens": -5,
                "reasoningTokens": 10.75,
                "estimatedCost": 0.25
            }
        }));

        assert_eq!(usage.input_tokens, 1200);
        assert_eq!(usage.output_tokens, 0);
        assert_eq!(usage.total_tokens, 1500);
        assert_eq!(usage.cached_input_tokens, 0);
        assert_eq!(usage.reasoning_tokens, 10);
        assert_eq!(usage.estimated_cost, Some(0.25));
    }
}
