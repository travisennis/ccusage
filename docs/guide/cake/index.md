# Cake Data Source (Experimental)

> Cake support is experimental. Expect adjustments while Cake telemetry continues to evolve.

ccusage reads Cake session telemetry sidecars and reports the usage recorded in their `session_summary` records. It supports the standard daily, weekly, monthly, and session reports.

## Usage

```bash
# Daily, weekly, and monthly usage
ccusage cake daily
ccusage cake weekly
ccusage cake monthly

# Usage grouped by Cake session
ccusage cake session
```

Use `ccusage daily`, `ccusage weekly`, `ccusage monthly`, or `ccusage session` to include detected Cake data in a unified report.

## Data Locations

By default, ccusage reads Cake telemetry files from:

```text
~/.cache/cake/session-telemetry/**/*.ndjson
```

Each telemetry file is newline-delimited JSON. `telemetry_init` records associate an `invocation_id` with its `model` and `working_directory`; `session_summary` records carry the aggregate `usage` counters and `turn_count`. When the same `session_id` and `invocation_id` have more than one summary in a file, the last one wins. Summaries with no usage are skipped. Entries without a matching `telemetry_init` record use the `cake-unknown` model and a `Cake` project path, and a missing or unparsable timestamp falls back to the file modification time.

## Custom Data Roots

Set `CAKE_DATA_DIR` to one or more comma-separated roots. Setting it replaces the default `~/.cache/cake` location. Each root may point at the Cake cache directory or directly at a `session-telemetry` directory; a root whose final path component is not `session-telemetry` is joined with `session-telemetry`. Roots that do not exist are skipped, and duplicate roots are read once.

```bash
CAKE_DATA_DIR="$HOME/.cache/cake,/archive/cake" ccusage cake daily
```

## Supported Reports

| Command                | Description                 | Related Report                          |
| ---------------------- | --------------------------- | --------------------------------------- |
| `ccusage cake daily`   | Group usage by day          | [Daily Usage](/guide/daily-reports)     |
| `ccusage cake weekly`  | Group usage by week         | [Weekly Usage](/guide/weekly-reports)   |
| `ccusage cake monthly` | Group usage by month        | [Monthly Usage](/guide/monthly-reports) |
| `ccusage cake session` | Group usage by Cake session | [Session Usage](/guide/session-reports) |

## Token and Cost Data

`session_summary.usage.input_tokens` includes cached input, so ccusage moves `usage.input_tokens_details.cached_tokens` into cache-read tokens. `usage.output_tokens` includes reasoning output, so `usage.output_tokens_details.reasoning_tokens` is reported as extra total tokens and priced at the output rate. `turn_count` becomes the session message count, and rows group by the telemetry `session_id`.

Cake telemetry does not record USD cost. `auto` and `calculate` price the token counts from the shared pricing map, and `display` shows `$0.00`. A model ID without a provider prefix is looked up as logged and then with an `anthropic/`, `openai/`, or `google/` prefix according to the model family. A model without known pricing remains visible with a missing-pricing warning. See [Cost Modes](/guide/cost-modes).

## Environment Variables

| Variable        | Description                                                                                  |
| --------------- | -------------------------------------------------------------------------------------------- |
| `CAKE_DATA_DIR` | Comma-separated roots containing `session-telemetry/`; replaces the `~/.cache/cake` default |

## Troubleshooting

::: details No Cake usage data found
Ensure the data directory contains `session-telemetry/**/*.ndjson` files with `session_summary` records. Set `CAKE_DATA_DIR` if your Cake cache lives outside `~/.cache/cake`.
:::
