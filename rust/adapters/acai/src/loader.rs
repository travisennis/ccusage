use ccusage_adapter_common::{
    flatten_and_sort_entries, source::LoadContext, units::read_document_batches,
};

use ccusage_core::{LoadedEntry, Result};

use super::{parser::read_session_file, paths::discover_session_files};

pub(crate) fn load_entries(cx: &LoadContext<'_>) -> Result<Vec<LoadedEntry>> {
    let mut files = discover_session_files(cx.diagnostics);
    cx.stale_logs().retain_files(&mut files);
    let pricing = cx.pricing.table(cx.shared.mode);
    let tz = cx.window.timezone();
    let batches = read_document_batches(
        &files,
        cx.shared.single_thread,
        cx.diagnostics,
        |reader, file| read_session_file(reader, file, tz, cx.shared.mode, pricing),
    );
    Ok(flatten_and_sort_entries(batches, cx.shared.single_thread))
}

#[cfg(test)]
mod tests {
    use ccusage_adapter_common::source::SourceOptions;
    use ccusage_core::{
        PricingMap, SkipKind,
        cli::{CostMode, ReportTimezone, SharedArgs},
    };
    use ccusage_test_support::{Environment, fs_fixture, instant, set_modified};

    use crate::paths::ACAI_DATA_DIR_ENV;

    fn shared(mode: CostMode) -> SharedArgs {
        SharedArgs {
            timezone: Some(ReportTimezone::UTC),
            mode,
            ..SharedArgs::default()
        }
    }

    #[test]
    fn loads_acai_session_totals_from_saved_sessions() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-abc.json": r#"{
                "project": "ccusage",
                "sessionId": "abc",
                "modelId": "anthropic:sonnet",
                "createdAt": "2026-06-01T01:00:00.000Z",
                "updatedAt": "2026-06-01T01:02:03.000Z",
                "messages": [],
                "tokenUsage": {
                    "total": {
                        "inputTokens": 1000,
                        "outputTokens": 500,
                        "totalTokens": 1500,
                        "cachedInputTokens": 200,
                        "reasoningTokens": 100,
                        "estimatedCost": 0.42
                    },
                    "lastTurn": {
                        "inputTokens": 100,
                        "outputTokens": 50,
                        "totalTokens": 150,
                        "cachedInputTokens": 20,
                        "reasoningTokens": 10,
                        "estimatedCost": 0.04
                    }
                }
            }"#,
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
            let (entries, _) = ccusage_adapter_common::testing::load_entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].date.to_string(), "2026-06-01");
            assert_eq!(entries[0].session_id.as_ref(), "abc");
            assert_eq!(entries[0].project_path.as_ref(), "ccusage");
            assert_eq!(entries[0].usage.input_tokens, 800);
            assert_eq!(entries[0].usage.output_tokens, 400);
            assert_eq!(entries[0].usage.cache_read_input_tokens, 200);
            assert_eq!(entries[0].usage.cache_creation_input_tokens, 0);
            assert_eq!(entries[0].extra_total_tokens, 100);
            assert_eq!(entries[0].cost, 0.42);
            assert_eq!(entries[0].recorded_cost, Some(0.42));
            assert_eq!(entries[0].stored_cost, Some(0.42));
            assert_eq!(entries[0].message_id.as_deref(), Some("acai:abc"));
        });
    }

    #[test]
    fn sums_array_turns_and_preserves_the_combined_estimated_cost() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-turns.json": r#"{
                "project": "ccusage",
                "sessionId": "turns",
                "modelId": "gpt-5",
                "updatedAt": "2026-06-01T01:02:03.000Z",
                "tokenUsage": [
                    {"inputTokens": 700, "outputTokens": 200, "totalTokens": 900, "cachedInputTokens": 100, "reasoningTokens": 50, "estimatedCost": 0.1},
                    {"inputTokens": 300, "outputTokens": 100, "totalTokens": 400, "cachedInputTokens": 50, "reasoningTokens": 30, "estimatedCost": 0.025}
                ]
            }"#,
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].usage.input_tokens, 850);
            assert_eq!(entries[0].usage.output_tokens, 220);
            assert_eq!(entries[0].usage.cache_read_input_tokens, 150);
            assert_eq!(entries[0].extra_total_tokens, 80);
            assert!((entries[0].cost - 0.125).abs() < 1e-12);
        });
    }

    #[test]
    fn calculate_mode_ignores_acai_estimated_cost_for_missing_pricing() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-missing.json": r#"{
                "project": "ccusage",
                "sessionId": "missing",
                "modelId": "missing-acai-model",
                "updatedAt": "2026-06-01T01:02:03.000Z",
                "messages": [],
                "tokenUsage": {
                    "total": {
                        "inputTokens": 100,
                        "outputTokens": 50,
                        "totalTokens": 150,
                        "cachedInputTokens": 0,
                        "reasoningTokens": 0,
                        "estimatedCost": 0.42
                    }
                }
            }"#,
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared(CostMode::Calculate),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].cost, 0.0);
            assert_eq!(entries[0].recorded_cost, Some(0.42));
            assert_eq!(entries[0].stored_cost, None);
            assert_eq!(
                entries[0].missing_pricing_model.as_deref(),
                Some("missing-acai-model")
            );
        });
    }

    #[test]
    fn display_mode_uses_recorded_cost_only() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-priced.json": r#"{
                "sessionId": "priced",
                "modelId": "gpt-5",
                "updatedAt": "2026-06-01T01:02:03.000Z",
                "tokenUsage": {"total": {"inputTokens": 1000, "outputTokens": 500, "totalTokens": 1500, "estimatedCost": 0.42}}
            }"#,
            "sessions/session-unpriced.json": r#"{
                "sessionId": "unpriced",
                "modelId": "missing-acai-model",
                "updatedAt": "2026-06-01T01:02:03.000Z",
                "tokenUsage": {"total": {"inputTokens": 100, "outputTokens": 50, "totalTokens": 150}}
            }"#,
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared(CostMode::Display),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 2);
            assert_eq!(entries[0].session_id.as_ref(), "priced");
            assert_eq!(entries[0].cost, 0.42);
            assert_eq!(entries[0].stored_cost, None);
            assert_eq!(entries[1].session_id.as_ref(), "unpriced");
            assert_eq!(entries[1].cost, 0.0);
            assert_eq!(entries[1].missing_pricing_model, None);
        });
    }

    #[test]
    fn falls_back_to_file_name_project_model_and_mtime() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-named.json": r#"{
                "tokenUsage": {"total": {"inputTokens": 100, "outputTokens": 50, "totalTokens": 150}}
            }"#,
        });
        let modified = instant("2026-05-01T12:00:00Z");
        set_modified(&fixture.path("sessions/session-named.json"), modified);
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].session_id.as_ref(), "named");
            assert_eq!(entries[0].project_path.as_ref(), "acai");
            assert_eq!(entries[0].model.as_deref(), Some("acai-unknown"));
            assert_eq!(entries[0].timestamp.as_millis(), modified.millis());
            assert_eq!(
                entries[0].missing_pricing_model.as_deref(),
                Some("acai-unknown")
            );
        });
    }

    #[test]
    fn zero_usage_and_malformed_sessions_are_skipped_with_diagnostics() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-zero.json": r#"{"sessionId":"zero","tokenUsage":{"total":{"inputTokens":0,"outputTokens":0,"totalTokens":0}}}"#,
            "sessions/session-broken.json": r#"{"sessionId":"broken","tokenUsage":"#,
            "sessions/session-ok.json": r#"{"sessionId":"ok","modelId":"gpt-5","updatedAt":"2026-06-01T01:02:03.000Z","tokenUsage":{"total":{"inputTokens":100,"outputTokens":50,"totalTokens":150}}}"#,
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
            let (entries, diagnostics) = ccusage_adapter_common::testing::load_entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].session_id.as_ref(), "ok");
            assert_eq!(diagnostics.skipped(SkipKind::InvalidData), 1);
        });
    }
}
