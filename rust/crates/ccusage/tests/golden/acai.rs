use std::{ffi::OsString, path::Path};

const SONNET: &str = "anthropic:claude-sonnet-4-20250514";
const HAIKU: &str = "anthropic/claude-haiku-4-5-20251001";
const GPT5: &str = "gpt-5";
const UNPRICED: &str = "acai-mystery-1";

pub(crate) fn seed(root: &Path) -> Vec<(&'static str, Vec<OsString>)> {
    let store = root.join("acai");
    let write = |relative: &str, contents: &str| {
        let path = store.join(relative);
        std::fs::create_dir_all(path.parent().expect("fixture file has a parent"))
            .expect("failed to create Acai fixture directory");
        std::fs::write(path, contents).expect("failed to write Acai fixture file");
    };

    write(
        "sessions/session-alpha.json",
        &format!(
            r#"{{
  "project": "/work/alpha",
  "sessionId": "alpha",
  "modelId": "{GPT5}",
  "createdAt": "2025-12-30T09:55:00.000Z",
  "updatedAt": "2025-12-30T10:00:00.000Z",
  "tokenUsage": {{
    "total": {{
      "inputTokens": 1000,
      "outputTokens": 300,
      "totalTokens": 1300,
      "cachedInputTokens": 200,
      "reasoningTokens": 50,
      "estimatedCost": 0.25
    }}
  }}
}}"#
        ),
    );

    // Turn arrays are summed; colon-prefixed model IDs normalize for pricing.
    write(
        "sessions/session-beta.json",
        &format!(
            r#"{{
  "project": "/work/beta",
  "sessionId": "beta",
  "modelId": "{SONNET}",
  "createdAt": "2025-12-31T15:20:00.000Z",
  "updatedAt": "2025-12-31T15:30:00.000Z",
  "tokenUsage": [
    {{
      "inputTokens": 700,
      "outputTokens": 150,
      "totalTokens": 850,
      "cachedInputTokens": 100,
      "reasoningTokens": 20
    }},
    {{
      "inputTokens": 1300,
      "outputTokens": 250,
      "totalTokens": 1550,
      "cachedInputTokens": 200,
      "reasoningTokens": 30,
      "estimatedCost": 0.4
    }}
  ]
}}"#
        ),
    );

    // Missing identity fields fall back to the file name, Acai, and the default model.
    write(
        "sessions/session-gamma.json",
        &format!(
            r#"{{
  "modelId": "{UNPRICED}",
  "createdAt": "2026-01-01T12:00:00.000Z",
  "updatedAt": "2026-01-01T12:00:00.000Z",
  "tokenUsage": {{
    "total": {{
      "inputTokens": 300,
      "outputTokens": 70,
      "totalTokens": 370
    }}
  }}
}}"#
        ),
    );

    write(
        "sessions/session-delta.json",
        &format!(
            r#"{{
  "project": "/work/delta",
  "sessionId": "delta",
  "modelId": "{HAIKU}",
  "updatedAt": "2026-01-02T09:00:00.000Z",
  "tokenUsage": {{
    "total": {{
      "inputTokens": 800,
      "outputTokens": 200,
      "totalTokens": 1000,
      "cachedInputTokens": 100,
      "reasoningTokens": 20
    }}
  }}
}}"#
        ),
    );

    write(
        "sessions/session-zero.json",
        r#"{"sessionId":"zero","modelId":"gpt-5","updatedAt":"2026-01-02T10:00:00.000Z","tokenUsage":{"total":{"inputTokens":0,"outputTokens":0,"totalTokens":0}}}"#,
    );

    // Only direct session-*.json children are sources.
    write(
        "sessions/other.json",
        r#"{"sessionId":"other","modelId":"gpt-5","updatedAt":"2026-01-02T09:30:00.000Z","tokenUsage":{"total":{"inputTokens":9999,"outputTokens":9999,"totalTokens":19998}}}"#,
    );

    vec![("ACAI_DATA_DIR", vec![store.into_os_string()])]
}
