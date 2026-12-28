use super::*;

fn write(root: &Path, logs: &[&Log]) -> Vec<(PathBuf, u64)> {
    logs.iter()
        .flat_map(|log| {
            log.records.iter().map(|record| {
                let mut session = serde_json::json!({
                    "project": "/work/project",
                    "sessionId": format!("session-{}-{}", log.group, record.id),
                    "modelId": "claude-sonnet-4-20250514",
                    "tokenUsage": {
                        "total": {
                            "inputTokens": record.input,
                            "outputTokens": record.output,
                            "totalTokens": record.input + record.output,
                        }
                    },
                });
                if !is_untimed(record) {
                    session["updatedAt"] = when(record.at).rfc3339_millis().into();
                }
                write_file(
                    root.join(format!("sessions/session-{}-{}.json", log.group, record.id)),
                    &session.to_string(),
                    log.modified,
                )
            })
        })
        .collect()
}

const LAYOUT: Layout = Layout {
    env: "ACAI_DATA_DIR",
    roots: &["a", "b"],
    diverges_across_groups: true,
    skips_alone: true,
    write,
    reports: |shared| {
        ccusage_adapter_common::parity::every_report(&ccusage_adapter_acai::SOURCE, shared)
    },
};

stale_log_tests!(LAYOUT);
fallback_time_test!(LAYOUT);
