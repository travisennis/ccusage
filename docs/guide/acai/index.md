# Acai Data Source (Experimental)

> Acai support is experimental. Expect adjustments while Acai session persistence continues to evolve.

ccusage reads Acai saved session files and represents each saved session as one usage entry. It supports the standard daily, weekly, monthly, and session reports.

## Usage

```bash
# Daily, weekly, and monthly usage
ccusage acai daily
ccusage acai weekly
ccusage acai monthly

# Usage grouped by Acai session
ccusage acai session
```

Use `ccusage daily`, `ccusage weekly`, `ccusage monthly`, or `ccusage session` to include detected Acai data in a unified report.

## Data Locations

By default, ccusage reads Acai session files from:

```text
~/.acai/sessions/session-*.json
```

Each saved session is one JSON document. `tokenUsage` is either an object with a `total` object or an array of turn objects; turn arrays are summed. `cachedInputTokens` is moved into cache-read tokens, and `reasoningTokens` is moved into extra total tokens and priced with output tokens. Missing identity fields fall back to the file name (with the `session-` prefix and `.json` suffix removed), `acai`, and `acai-unknown`. The entry timestamp uses `updatedAt`, then `createdAt`, then the file modification time.

## Custom Data Roots

Set `ACAI_DATA_DIR` to one or more comma-separated roots. Setting it replaces the default `~/.acai` location. Each root may point at the Acai data directory or directly at a `sessions` directory; a root whose final path component is not `sessions` is joined with `sessions`. Only direct children named `session-*.json` are read. Roots that do not exist are skipped, and duplicate roots are read once.

```bash
ACAI_DATA_DIR="$HOME/.acai,/archive/acai" ccusage acai daily
```

## Supported Reports

| Command                | Description                 | Related Report                          |
| ---------------------- | --------------------------- | --------------------------------------- |
| `ccusage acai daily`   | Group usage by day          | [Daily Usage](/guide/daily-reports)     |
| `ccusage acai weekly`  | Group usage by week         | [Weekly Usage](/guide/weekly-reports)   |
| `ccusage acai monthly` | Group usage by month        | [Monthly Usage](/guide/monthly-reports) |
| `ccusage acai session` | Group usage by Acai session | [Session Usage](/guide/session-reports) |

## Token and Cost Data

`estimatedCost` is preserved as a recorded cost when it is positive. In `auto` mode, ccusage uses that cost when present and otherwise prices the tokens. `display` uses only the recorded cost and shows `$0.00` when it is missing; `calculate` ignores recorded costs and prices the tokens from the shared pricing map. A colon in `modelId` (such as `anthropic:claude-sonnet-4-20250514`) is normalized to a provider-qualified slash candidate for pricing. A model without known pricing remains visible with a missing-pricing warning. See [Cost Modes](/guide/cost-modes).

## Environment Variables

| Variable        | Description                                                                             |
| --------------- | --------------------------------------------------------------------------------------- |
| `ACAI_DATA_DIR` | Comma-separated roots containing `sessions/`; replaces the `~/.acai` default             |

## Troubleshooting

::: details No Acai usage data found
Ensure the data directory contains `sessions/session-*.json` files with `tokenUsage` totals. Set `ACAI_DATA_DIR` if your Acai data lives outside `~/.acai`.
:::
