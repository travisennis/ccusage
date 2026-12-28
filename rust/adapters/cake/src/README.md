# Cake Source

Data source:

```text
${CAKE_DATA_DIR:-~/.cache/cake}/session-telemetry/**/*.ndjson
```

`CAKE_DATA_DIR` is a comma-separated list of roots. A root whose final path
component is `session-telemetry` is read as-is; any other root is joined with
`session-telemetry`. Missing roots are ignored.

Each telemetry file is newline-delimited JSON. The adapter reads two record
types:

- `telemetry_init` associates an `invocation_id` with its `model` and
  `working_directory`.
- `session_summary` carries the aggregate `usage` counters and `turn_count`
  for one invocation. Usage-less summaries are skipped, and a repeated
  `session_id:invocation_id` summary replaces the earlier one in the same file.

`session_summary` fields:

- `usage.input_tokens` includes cached input; `usage.input_tokens_details.cached_tokens`
  is moved into cache-read tokens.
- `usage.output_tokens` includes reasoning output; `usage.output_tokens_details.reasoning_tokens`
  is moved into extra total tokens and priced with output tokens.
- `usage.total_tokens` confirms whether a summary carries usage.
- `turn_count` becomes the session message count.

Entries without a matching `telemetry_init` use the `cake-unknown` model and a
`Cake` project path. A missing or unparsable record timestamp falls back to the
file modification time.

Cake telemetry records no USD cost. `auto` and `calculate` price the tokens
from the shared pricing map; `display` reports zero cost. A model ID without a
provider prefix is looked up as logged and then with an `anthropic/`, `openai/`,
or `google/` prefix according to the model family. A model without known
pricing remains visible with a missing-pricing warning.

## Testing

```text
cargo test -p ccusage-adapter-cake
```

## Build layer

Built in the `adapters` Crane artifact layer.
