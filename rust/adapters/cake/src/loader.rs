use ccusage_adapter_common::{
    flatten_and_sort_entries, source::LoadContext, units::read_document_batches,
};

use ccusage_core::{LoadedEntry, Result};

use super::{parser::read_telemetry_file, paths::discover_telemetry_files};

pub(crate) fn load_entries(cx: &LoadContext<'_>) -> Result<Vec<LoadedEntry>> {
    let mut files = discover_telemetry_files(cx.diagnostics);
    cx.stale_logs().retain_files(&mut files);
    let pricing = cx.pricing.table(cx.shared.mode);
    let tz = cx.window.timezone();
    let batches = read_document_batches(
        &files,
        cx.shared.single_thread,
        cx.diagnostics,
        |_reader, file| read_telemetry_file(file, tz, pricing, cx.diagnostics),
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

    use crate::paths::CAKE_DATA_DIR_ENV;

    fn shared(mode: CostMode) -> SharedArgs {
        SharedArgs {
            timezone: Some(ReportTimezone::UTC),
            mode,
            ..SharedArgs::default()
        }
    }

    #[test]
    fn loads_session_summary_usage_and_separates_cached_and_reasoning_tokens() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "session-telemetry/session-a.ndjson": [
                r#"{"type":"telemetry_init","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2026-06-02T01:00:00.000Z","working_directory":"/work/project","model":"claude-sonnet-4-20250514"}"#,
                r#"{"type":"api_attempt","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2026-06-02T01:01:00.000Z","usage":{"input_tokens":1,"output_tokens":1,"total_tokens":2}}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2026-06-02T01:02:03.000Z","success":true,"duration_ms":1000,"turn_count":3,"usage":{"input_tokens":1000,"input_tokens_details":{"cached_tokens":200},"output_tokens":500,"output_tokens_details":{"reasoning_tokens":100},"total_tokens":1500},"error":null}"#,
            ]
            .join("\n"),
        });
        Environment::with_var(CAKE_DATA_DIR_ENV, fixture.root()).run(|| {
            let (entries, _) = ccusage_adapter_common::testing::load_entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].date.to_string(), "2026-06-02");
            assert_eq!(entries[0].session_id.as_ref(), "session-a");
            assert_eq!(entries[0].project_path.as_ref(), "/work/project");
            assert_eq!(
                entries[0].model.as_deref(),
                Some("claude-sonnet-4-20250514")
            );
            assert_eq!(entries[0].usage.input_tokens, 800);
            assert_eq!(entries[0].usage.output_tokens, 400);
            assert_eq!(entries[0].usage.cache_read_input_tokens, 200);
            assert_eq!(entries[0].usage.cache_creation_input_tokens, 0);
            assert_eq!(entries[0].extra_total_tokens, 100);
            assert_eq!(entries[0].message_count, Some(3));
            assert_eq!(
                entries[0].message_id.as_deref(),
                Some("cake:session-a:invocation-a")
            );
            assert!(entries[0].cost > 0.0);
        });
    }

    #[test]
    fn repeated_summaries_for_one_invocation_keep_the_last_and_zero_usage_is_skipped() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "session-telemetry/session-a.ndjson": [
                r#"{"type":"telemetry_init","session_id":"session-a","invocation_id":"invocation-a","model":"gpt-5"}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2026-06-02T01:00:00.000Z","usage":{"input_tokens":100,"output_tokens":50,"total_tokens":150}}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2026-06-02T01:01:00.000Z","usage":{"input_tokens":1000,"output_tokens":500,"total_tokens":1500}}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-b","timestamp":"2026-06-02T01:02:00.000Z","usage":{"input_tokens":0,"output_tokens":0,"total_tokens":0}}"#,
            ]
            .join("\n"),
        });
        Environment::with_var(CAKE_DATA_DIR_ENV, fixture.root()).run(|| {
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].usage.input_tokens, 1000);
            assert_eq!(entries[0].usage.output_tokens, 500);
        });
    }

    #[test]
    fn missing_context_and_timestamp_fall_back_to_defaults_and_file_mtime() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "session-telemetry/session-a.ndjson": r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","usage":{"input_tokens":300,"output_tokens":70,"total_tokens":370}}"#,
        });
        let modified = instant("2026-05-01T12:00:00Z");
        set_modified(
            &fixture.path("session-telemetry/session-a.ndjson"),
            modified,
        );
        Environment::with_var(CAKE_DATA_DIR_ENV, fixture.root()).run(|| {
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].timestamp.as_millis(), modified.millis());
            assert_eq!(entries[0].model.as_deref(), Some("cake-unknown"));
            assert_eq!(entries[0].project_path.as_ref(), "Cake");
            assert_eq!(
                entries[0].missing_pricing_model.as_deref(),
                Some("cake-unknown")
            );
            assert_eq!(entries[0].cost, 0.0);
        });
    }

    #[test]
    fn cost_modes_use_pricing_only_outside_display() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "session-telemetry/session-a.ndjson": [
                r#"{"type":"telemetry_init","session_id":"session-a","invocation_id":"invocation-a","model":"gpt-5"}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2026-06-02T01:00:00.000Z","usage":{"input_tokens":1000,"output_tokens":500,"total_tokens":1500}}"#,
            ]
            .join("\n"),
        });
        Environment::with_var(CAKE_DATA_DIR_ENV, fixture.root()).run(|| {
            let load = |mode| {
                ccusage_adapter_common::testing::entries(
                    &crate::SOURCE,
                    &shared(mode),
                    SourceOptions::default(),
                    Some(&PricingMap::load_embedded()),
                )
                .unwrap()
            };
            let auto = load(CostMode::Auto);
            let calculate = load(CostMode::Calculate);
            let display = load(CostMode::Display);

            assert!(auto[0].cost > 0.0);
            assert_eq!(auto[0].cost, calculate[0].cost);
            assert_eq!(display[0].cost, 0.0);
            assert_eq!(display[0].missing_pricing_model, None);
        });
    }

    #[test]
    fn malformed_usage_summary_lines_are_diagnosed_without_dropping_other_lines() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "session-telemetry/session-a.ndjson": [
                r#"{"type":"telemetry_init","session_id":"session-a","invocation_id":"invocation-a","model":"gpt-5"}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","usage":{"input_tokens":"bad","output_tokens":1}}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-b","timestamp":"2026-06-02T01:00:00.000Z","usage":{"input_tokens":100,"output_tokens":50,"total_tokens":150}}"#,
            ]
            .join("\n"),
        });
        Environment::with_var(CAKE_DATA_DIR_ENV, fixture.root()).run(|| {
            let (entries, diagnostics) = ccusage_adapter_common::testing::load_entries(
                &crate::SOURCE,
                &shared(CostMode::Auto),
                SourceOptions::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].usage.input_tokens, 100);
            assert_eq!(diagnostics.skipped(SkipKind::InvalidData), 1);
        });
    }
}
