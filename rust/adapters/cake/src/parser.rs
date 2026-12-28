use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, OnceLock},
};

use ccusage_adapter_common::{jsonl, timestamps::file_mtime, units::UnitError};
use ccusage_core::{
    Diagnostics, LoadedEntry, TimestampMs, TokenUsageRaw,
    cost::{EntryPricing, PriceTable, UsageGranularity, price_entry},
    date_at,
    fast::LinePrefilter,
    model_aliases::resolve_model_name,
    parse_ts_timestamp,
    pricing::MatchKind,
};
use jiff::tz::TimeZone as JiffTimeZone;
use serde::Deserialize;
use serde_json::Value;

const DEFAULT_MODEL: &str = "cake-unknown";

static PREFILTER: OnceLock<LinePrefilter> = OnceLock::new();

#[derive(Debug, Default, Deserialize)]
struct CakeRecord {
    #[serde(rename = "type", default, deserialize_with = "jsonl::non_empty_string")]
    record_type: Option<String>,
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    session_id: Option<String>,
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    invocation_id: Option<String>,
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    timestamp: Option<String>,
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    model: Option<String>,
    #[serde(default)]
    usage: Option<CakeUsage>,
    #[serde(
        rename = "turn_count",
        default,
        deserialize_with = "jsonl::lenient_optional_u64"
    )]
    turn_count: Option<u64>,
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    working_directory: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
struct CakeUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    total_tokens: u64,
    #[serde(default)]
    input_tokens_details: Option<CakeInputDetails>,
    #[serde(default)]
    output_tokens_details: Option<CakeOutputDetails>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
struct CakeInputDetails {
    #[serde(default)]
    cached_tokens: u64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
struct CakeOutputDetails {
    #[serde(default)]
    reasoning_tokens: u64,
}

struct CakeContext {
    invocation_id: String,
    model: String,
    working_directory: Option<String>,
}

impl CakeContext {
    fn from_record(record: &CakeRecord) -> Option<Self> {
        Some(Self {
            invocation_id: record.invocation_id.clone()?,
            model: record
                .model
                .clone()
                .unwrap_or_else(|| DEFAULT_MODEL.to_string()),
            working_directory: record.working_directory.clone(),
        })
    }
}

struct CakeSummary {
    timestamp: TimestampMs,
    session_id: String,
    invocation_id: String,
    project_path: String,
    model: String,
    usage: TokenUsageRaw,
    reasoning_tokens: u64,
    message_count: Option<u64>,
}

pub(super) fn read_telemetry_file(
    path: &Path,
    tz: &JiffTimeZone,
    pricing: PriceTable<'_>,
    diagnostics: &Diagnostics,
) -> std::result::Result<Vec<LoadedEntry>, UnitError> {
    let fallback_timestamp = file_mtime(path).unwrap_or(TimestampMs::UNIX_EPOCH);
    let mut contexts = BTreeMap::<String, CakeContext>::new();
    let mut summaries = BTreeMap::<String, CakeSummary>::new();
    let prefilter =
        PREFILTER.get_or_init(|| LinePrefilter::any(&[b"telemetry_init", b"session_summary"]));
    jsonl::read_records::<CakeRecord>(
        path,
        Some(prefilter),
        diagnostics,
        is_cake_usage,
        |_number, record, _diagnostics| match record.record_type.as_deref() {
            Some("telemetry_init") => {
                if let Some(context) = CakeContext::from_record(&record) {
                    contexts.insert(context.invocation_id.clone(), context);
                }
            }
            Some("session_summary") => {
                if let Some((key, summary)) =
                    summary_from_record(record, &contexts, fallback_timestamp)
                {
                    summaries.insert(key, summary);
                }
            }
            _ => {}
        },
    )?;
    Ok(summaries
        .into_values()
        .map(|summary| to_loaded_entry(summary, tz, pricing))
        .collect())
}

fn is_cake_usage(value: &Value) -> bool {
    value.get("type").and_then(Value::as_str) == Some("session_summary")
        && value.get("usage").is_some()
}

fn summary_from_record(
    record: CakeRecord,
    contexts: &BTreeMap<String, CakeContext>,
    fallback_timestamp: TimestampMs,
) -> Option<(String, CakeSummary)> {
    let usage = record.usage?;
    let cached_tokens = usage
        .input_tokens_details
        .map_or(0, |details| details.cached_tokens);
    let reasoning_tokens = usage
        .output_tokens_details
        .map_or(0, |details| details.reasoning_tokens);
    if usage.total_tokens == 0
        && usage.input_tokens == 0
        && usage.output_tokens == 0
        && cached_tokens == 0
        && reasoning_tokens == 0
    {
        return None;
    }
    let session_id = record.session_id?;
    let invocation_id = record.invocation_id?;
    let context = contexts.get(&invocation_id);
    let timestamp = record
        .timestamp
        .as_deref()
        .and_then(parse_ts_timestamp)
        .unwrap_or(fallback_timestamp);
    let summary = CakeSummary {
        timestamp,
        project_path: context
            .and_then(|context| context.working_directory.clone())
            .unwrap_or_else(|| "Cake".to_string()),
        model: context
            .map(|context| context.model.clone())
            .unwrap_or_else(|| DEFAULT_MODEL.to_string()),
        usage: TokenUsageRaw {
            input_tokens: usage.input_tokens.saturating_sub(cached_tokens),
            output_tokens: usage.output_tokens.saturating_sub(reasoning_tokens),
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: cached_tokens,
            speed: None,
            cache_creation: None,
        },
        reasoning_tokens,
        message_count: record.turn_count,
        session_id: session_id.clone(),
        invocation_id: invocation_id.clone(),
    };
    Some((format!("{session_id}:{invocation_id}"), summary))
}

fn to_loaded_entry(
    summary: CakeSummary,
    tz: &JiffTimeZone,
    pricing: PriceTable<'_>,
) -> LoadedEntry {
    let (cost, missing_pricing_model, estimated_pricing) = {
        let candidates = model_candidates(&summary.model);
        let candidate_refs: Vec<_> = candidates
            .iter()
            .map(|(name, kind)| (name.as_str(), *kind))
            .collect();
        let priced = price_entry(
            EntryPricing {
                usage: summary.usage,
                granularity: UsageGranularity::Aggregate,
                reasoning_tokens: summary.reasoning_tokens,
                reported_model: Some(&summary.model),
                candidates: &candidate_refs,
                stored_cost: None,
                timestamp: Some(summary.timestamp),
            },
            pricing,
        );
        let missing = priced
            .missing_pricing
            .then(|| resolve_model_name(&summary.model).into_owned());
        (priced.cost, missing, priced.estimated)
    };
    LoadedEntry {
        usage: summary.usage,
        message_id: Some(format!(
            "cake:{}:{}",
            summary.session_id, summary.invocation_id
        )),
        version: None,
        recorded_cost: None,
        timestamp: summary.timestamp,
        date: date_at(summary.timestamp, tz),
        project: Arc::from("cake"),
        session_id: Arc::from(summary.session_id.as_str()),
        project_path: Arc::from(summary.project_path.as_str()),
        cost,
        extra_total_tokens: summary.reasoning_tokens,
        credits: None,
        message_count: summary.message_count,
        model: Some(summary.model),
        usage_limit_reset_time: None,
        missing_pricing_model,
        estimated_pricing,
        stored_cost: None,
    }
}

fn model_candidates(model: &str) -> Vec<(String, MatchKind)> {
    let mut candidates = vec![(model.to_string(), MatchKind::Fuzzy)];
    if model.contains('/') {
        return candidates;
    }
    let provider = if model.starts_with("claude-") {
        Some("anthropic")
    } else if model.starts_with("gpt-") || model.starts_with("o1") || model.starts_with("o3") {
        Some("openai")
    } else if model.starts_with("gemini-") {
        Some("google")
    } else {
        None
    };
    if let Some(provider) = provider {
        candidates.push((format!("{provider}/{model}"), MatchKind::Exact));
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_logged_models_to_provider_qualified_pricing_candidates() {
        assert_eq!(
            model_candidates("claude-sonnet-4-20250514"),
            [
                ("claude-sonnet-4-20250514".to_string(), MatchKind::Fuzzy),
                (
                    "anthropic/claude-sonnet-4-20250514".to_string(),
                    MatchKind::Exact
                ),
            ]
        );
        assert_eq!(
            model_candidates("gpt-5"),
            [
                ("gpt-5".to_string(), MatchKind::Fuzzy),
                ("openai/gpt-5".to_string(), MatchKind::Exact),
            ]
        );
        assert_eq!(
            model_candidates("gemini-2.5-flash"),
            [
                ("gemini-2.5-flash".to_string(), MatchKind::Fuzzy),
                ("google/gemini-2.5-flash".to_string(), MatchKind::Exact),
            ]
        );
        assert_eq!(
            model_candidates("openrouter/gpt-5"),
            [("openrouter/gpt-5".to_string(), MatchKind::Fuzzy)]
        );
        assert_eq!(
            model_candidates("cake-mystery-1"),
            [("cake-mystery-1".to_string(), MatchKind::Fuzzy)]
        );
    }
}
