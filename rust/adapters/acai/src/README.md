# Acai Source

Data source:

```text
${ACAI_DATA_DIR:-~/.acai}/sessions/session-*.json
```

`ACAI_DATA_DIR` is a comma-separated list of roots. A root whose final path
component is `sessions` is read as-is; any other root is joined with `sessions`.
Only direct children named `session-*.json` are read.

Each saved session is one JSON document. The adapter reads:

- `sessionId`, falling back to the file name with its `session-` prefix and
  `.json` suffix removed
- `project`, falling back to `acai`
- `modelId`, falling back to `acai-unknown`
- `updatedAt`, then `createdAt`, then the file modification time
- `tokenUsage`

`tokenUsage` is either an object with a `total` object or an array of turn
objects. A turn object uses `inputTokens`, `outputTokens`, `totalTokens`,
`cachedInputTokens`, `reasoningTokens`, and `estimatedCost`; array turns are
summed. `cachedInputTokens` is moved into cache-read tokens, and
`reasoningTokens` is moved into extra total tokens and priced with output
tokens. A session with no usage counters is skipped.

`estimatedCost` is preserved as a recorded cost when it is positive. `auto`
uses that cost when present and otherwise prices the tokens; `display` uses
only the recorded cost; `calculate` ignores the recorded cost and prices the
tokens from the shared pricing map. A colon in `modelId` (such as
`anthropic:claude-sonnet-4-20250514`) is normalized to a provider-qualified
slash candidate for pricing. A model without known pricing remains visible
with a missing-pricing warning.

## Testing

```text
cargo test -p ccusage-adapter-acai
```

## Build layer

Built in the `adapters` Crane artifact layer.
