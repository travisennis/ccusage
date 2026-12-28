use std::{ffi::OsString, path::Path};

const SONNET: &str = "claude-sonnet-4-20250514";
const OPUS: &str = "claude-opus-4-20250514";
const HAIKU: &str = "claude-haiku-4-5-20251001";
const GPT5: &str = "gpt-5";
const UNPRICED: &str = "cake-mystery-1";

fn init(session_id: &str, invocation_id: &str, model: &str, cwd: Option<&str>) -> String {
    let cwd = cwd.map_or_else(String::new, |cwd| {
        format!(r#","working_directory":"{cwd}""#)
    });
    format!(
        r#"{{"type":"telemetry_init","session_id":"{session_id}","invocation_id":"{invocation_id}","model":"{model}"{cwd}}}"#
    )
}

fn summary(
    session_id: &str,
    invocation_id: &str,
    timestamp: &str,
    turn_count: u64,
    usage: &str,
) -> String {
    format!(
        r#"{{"type":"session_summary","session_id":"{session_id}","invocation_id":"{invocation_id}","timestamp":"{timestamp}","turn_count":{turn_count},"usage":{usage}}}"#
    )
}

pub(crate) fn seed(root: &Path) -> Vec<(&'static str, Vec<OsString>)> {
    let store = root.join("cake");
    let write = |relative: &str, lines: &[String]| {
        let path = store.join(relative);
        std::fs::create_dir_all(path.parent().expect("fixture file has a parent"))
            .expect("failed to create Cake fixture directory");
        std::fs::write(path, lines.join("\n")).expect("failed to write Cake fixture file");
    };

    write(
        "session-telemetry/day-a.ndjson",
        &[
            init("alpha", "invocation-1", SONNET, Some("/work/alpha")),
            summary(
                "alpha",
                "invocation-1",
                "2025-12-30T10:00:00.000Z",
                2,
                r#"{"input_tokens":1000,"input_tokens_details":{"cached_tokens":200},"output_tokens":300,"output_tokens_details":{"reasoning_tokens":50},"total_tokens":1300}"#,
            ),
            init("alpha", "invocation-2", HAIKU, Some("/work/alpha")),
            // A later summary for the same session and invocation replaces this one.
            summary(
                "alpha",
                "invocation-2",
                "2025-12-31T12:00:00.000Z",
                1,
                r#"{"input_tokens":100,"output_tokens":50,"total_tokens":150}"#,
            ),
            summary(
                "alpha",
                "invocation-2",
                "2025-12-31T15:30:00.000Z",
                4,
                r#"{"input_tokens":2000,"input_tokens_details":{"cached_tokens":500},"output_tokens":400,"output_tokens_details":{"reasoning_tokens":100},"total_tokens":2400}"#,
            ),
            init("beta", "invocation-3", GPT5, Some("/work/beta")),
            summary(
                "beta",
                "invocation-3",
                "2026-01-01T12:00:00.000Z",
                1,
                r#"{"input_tokens":400,"output_tokens":80,"total_tokens":480}"#,
            ),
            init("beta", "invocation-4", UNPRICED, None),
            summary(
                "beta",
                "invocation-4",
                "2026-01-01T18:00:00.000Z",
                2,
                r#"{"input_tokens":300,"output_tokens":70,"total_tokens":370}"#,
            ),
        ],
    );

    write(
        "session-telemetry/day-b.ndjson",
        &[
            // Intermediate attempts are not session summaries and must not be counted.
            r#"{"type":"api_attempt","session_id":"gamma","invocation_id":"invocation-5","timestamp":"2026-01-02T08:30:00.000Z","usage":{"input_tokens":9999,"output_tokens":9999,"total_tokens":19998}}"#.to_string(),
            init("gamma", "invocation-5", OPUS, Some("/work/gamma")),
            summary(
                "gamma",
                "invocation-5",
                "2026-01-02T09:00:00.000Z",
                2,
                r#"{"input_tokens":800,"input_tokens_details":{"cached_tokens":100},"output_tokens":200,"output_tokens_details":{"reasoning_tokens":20},"total_tokens":1000}"#,
            ),
            // Zero-usage summaries are skipped.
            r#"{"type":"session_summary","session_id":"gamma","invocation_id":"invocation-5","timestamp":"2026-01-02T09:05:00.000Z","usage":{"input_tokens":0,"output_tokens":0,"total_tokens":0}}"#.to_string(),
        ],
    );

    vec![("CAKE_DATA_DIR", vec![store.into_os_string()])]
}
