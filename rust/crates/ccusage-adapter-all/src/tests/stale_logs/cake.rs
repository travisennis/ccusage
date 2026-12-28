use super::*;

fn write(root: &Path, logs: &[&Log]) -> Vec<(PathBuf, u64)> {
    logs.iter()
        .map(|log| {
            let mut lines = Vec::new();
            for record in &log.records {
                lines.push(
                    serde_json::json!({
                        "type": "telemetry_init",
                        "session_id": format!("session-{}", log.group),
                        "invocation_id": format!("invocation-{}", record.id),
                        "model": "claude-sonnet-4-20250514",
                        "working_directory": "/work/project",
                    })
                    .to_string(),
                );
                let mut summary = serde_json::json!({
                    "type": "session_summary",
                    "session_id": format!("session-{}", log.group),
                    "invocation_id": format!("invocation-{}", record.id),
                    "turn_count": 1,
                    "usage": {
                        "input_tokens": record.input,
                        "output_tokens": record.output,
                        "total_tokens": record.input + record.output,
                    },
                });
                if !is_untimed(record) {
                    summary["timestamp"] = when(record.at).rfc3339_millis().into();
                }
                lines.push(summary.to_string());
            }
            write_file(
                root.join(format!("session-telemetry/log-{}.ndjson", log.group)),
                &lines.join("\n"),
                log.modified,
            )
        })
        .collect()
}

const LAYOUT: Layout = Layout {
    env: "CAKE_DATA_DIR",
    roots: &["a", "b"],
    diverges_across_groups: true,
    skips_alone: true,
    write,
    reports: |shared| {
        ccusage_adapter_common::parity::every_report(&ccusage_adapter_cake::SOURCE, shared)
    },
};

stale_log_tests!(LAYOUT);
fallback_time_test!(LAYOUT);
