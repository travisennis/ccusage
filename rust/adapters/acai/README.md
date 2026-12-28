# ccusage-adapter-acai

The Acai adapter: it reads Acai saved session files as session-level usage
entries.

## Data source

- `${ACAI_DATA_DIR:-~/.acai}/sessions/session-*.json`

`ACAI_DATA_DIR` accepts a comma-separated list of roots. Each root may point at
the Acai data directory or directly at a `sessions` directory.

Record shapes, token mapping, and cost rules are documented in
[`src/README.md`](src/README.md).

## Testing

```text
cargo test -p ccusage-adapter-acai
```

## Build layer

Built in the `adapters` Crane artifact layer.
