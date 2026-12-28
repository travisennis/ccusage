#[cfg(test)]
mod tests {
    use ccusage_adapter_common::source::{EntrySource, SummaryKind};
    use ccusage_core::{
        PricingMap,
        cli::{AgentReportKind, ReportTimezone, SharedArgs, WeekDay},
    };
    use ccusage_test_support::{Environment, fs_fixture};

    use crate::paths::CAKE_DATA_DIR_ENV;
    use crate::*;

    #[test]
    fn snapshots_focused_daily_weekly_monthly_and_session_reports() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "session-telemetry/session-a.ndjson": [
                r#"{"type":"telemetry_init","session_id":"session-a","invocation_id":"invocation-a","working_directory":"/work/project","model":"claude-sonnet-4-20250514"}"#,
                r#"{"type":"session_summary","session_id":"session-a","invocation_id":"invocation-a","timestamp":"2025-12-31T15:30:00.000Z","turn_count":3,"usage":{"input_tokens":1000,"input_tokens_details":{"cached_tokens":200},"output_tokens":500,"output_tokens_details":{"reasoning_tokens":100},"total_tokens":1500}}"#,
                r#"{"type":"telemetry_init","session_id":"session-b","invocation_id":"invocation-b","model":"cake-mystery-1"}"#,
                r#"{"type":"session_summary","session_id":"session-b","invocation_id":"invocation-b","timestamp":"2026-01-01T12:00:00.000Z","usage":{"input_tokens":300,"output_tokens":70,"total_tokens":370}}"#,
            ]
            .join("\n"),
        });
        Environment::with_var(CAKE_DATA_DIR_ENV, fixture.root()).run(|| {
            let shared = SharedArgs {
                timezone: Some(ReportTimezone::UTC),
                offline: true,
                ..SharedArgs::default()
            };
            let (entries, _) = ccusage_adapter_common::testing::load_entries(
                &crate::SOURCE,
                &shared,
                Default::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            for kind in [
                AgentReportKind::Daily,
                AgentReportKind::Weekly,
                AgentReportKind::Monthly,
                AgentReportKind::Session,
            ] {
                let rows = SOURCE
                    .summarize(&entries, SummaryKind::for_report(kind, WeekDay::Monday))
                    .unwrap();
                insta::assert_json_snapshot!(
                    format!("focused_cake_{kind:?}_json").to_lowercase(),
                    SOURCE.report_json(&rows, kind)
                );
            }
        });
    }
}
