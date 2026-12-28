# ccusage-adapter-cake

The Cake adapter: it reads Cake session telemetry sidecars and reports the
usage recorded in their `session_summary` records.

## Data source

- `${CAKE_DATA_DIR:-~/.cache/cake}/session-telemetry/**/*.ndjson`

`CAKE_DATA_DIR` accepts a comma-separated list of roots. Each root may point at
the Cake cache directory or directly at a `session-telemetry` directory.

Record shapes, token mapping, and cost rules are documented in
[`src/README.md`](src/README.md).

## Testing

```text
cargo test -p ccusage-adapter-cake
```

## Build layer

Built in the `adapters` Crane artifact layer.
