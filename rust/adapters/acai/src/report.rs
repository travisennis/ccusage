#[cfg(test)]
mod tests {
    use ccusage_adapter_common::source::{EntrySource, SummaryKind};
    use ccusage_core::{
        PricingMap,
        cli::{AgentReportKind, ReportTimezone, SharedArgs, WeekDay},
    };
    use ccusage_test_support::{Environment, fs_fixture};

    use crate::paths::ACAI_DATA_DIR_ENV;
    use crate::*;

    #[test]
    fn snapshots_focused_daily_weekly_monthly_and_session_reports() {
        ccusage_test_support::install_pricing_snapshots();
        let fixture = fs_fixture!({
            "sessions/session-a.json": r#"{
                "project": "alpha",
                "sessionId": "session-a",
                "modelId": "gpt-5",
                "updatedAt": "2025-12-31T15:30:00.000Z",
                "tokenUsage": {
                    "total": {
                        "inputTokens": 1000,
                        "outputTokens": 500,
                        "totalTokens": 1500,
                        "cachedInputTokens": 200,
                        "reasoningTokens": 100,
                        "estimatedCost": 0.42
                    }
                }
            }"#,
            "sessions/session-b.json": r#"{
                "project": "beta",
                "sessionId": "session-b",
                "modelId": "acai-mystery-1",
                "updatedAt": "2026-01-01T12:00:00.000Z",
                "tokenUsage": {
                    "total": {
                        "inputTokens": 300,
                        "outputTokens": 70,
                        "totalTokens": 370
                    }
                }
            }"#,
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.root()).run(|| {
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
                    format!("focused_acai_{kind:?}_json").to_lowercase(),
                    SOURCE.report_json(&rows, kind)
                );
            }
        });
    }
}
