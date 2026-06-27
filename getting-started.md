# Cake and Acai Manual Test Notes

## Git

Your main branch is still usable as the upstream-sync branch. Typical flow from here:

  git switch main
  git fetch upstream
  git merge upstream/main

Then keep your fork-local work current with:

  git switch travis-cake-acai-usage
  git rebase main

These notes cover how to manually verify the local ccusage build can read Cake
and Acai token usage.

## Build the Local CLI

Run this from the repository root:

```sh
cargo build --manifest-path rust/Cargo.toml -p ccusage --bin ccusage
```

The `--bin ccusage` part matters because the package has more than one binary.
Without it, `cargo run -p ccusage` cannot decide which binary to run.

## Test Cake Usage

```sh
rust/target/debug/ccusage cake daily --json --offline | jq '{days:(.daily|length), totals:.totals}'
```

Expected shape:

```json
{
  "days": 33,
  "totals": {
    "cacheCreationTokens": 0,
    "cacheReadTokens": 487880320,
    "inputTokens": 10229808,
    "outputTokens": 2384732,
    "totalCost": 0.0,
    "totalTokens": 502451355
  }
}
```

The exact numbers depend on local usage data. The important part is that
`days` and `totalTokens` are greater than zero when Cake telemetry exists.

## Test Acai Usage

```sh
rust/target/debug/ccusage acai daily --json --offline | jq '{days:(.daily|length), totals:.totals}'
```

Expected shape:

```json
{
  "days": 110,
  "totals": {
    "cacheCreationTokens": 0,
    "cacheReadTokens": 782792313,
    "inputTokens": 81864023,
    "outputTokens": 5306514,
    "totalCost": 498.75888882940006,
    "totalTokens": 871976538
  }
}
```

The exact numbers depend on local usage data. The important part is that
`days` and `totalTokens` are greater than zero when Acai sessions exist.

## Test Top-Level All-Agent Reports

Top-level report commands include all detected supported agents. There is no
`ccusage all` subcommand in this CLI shape.

```sh
rust/target/debug/ccusage daily --json --offline --since 2026-06-26 | jq '.daily[0].metadata.agents'
```

Expected output when Cake, Acai, and Codex all have matching usage on that date:

```json
[
  "acai",
  "cake",
  "codex"
]
```

Use a `--since` date that actually has local usage if this returns `null` or an
empty result.

## Valid Data Directory Overrides

Cake defaults to:

```txt
~/.cache/cake
```

Valid Cake overrides:

```sh
CAKE_DATA_DIR="$HOME/.cache/cake" rust/target/debug/ccusage cake daily --json --offline
CAKE_DATA_DIR="$HOME/.cache/cake/session-telemetry" rust/target/debug/ccusage cake daily --json --offline
```

Acai defaults to:

```txt
~/.acai
```

Valid Acai overrides:

```sh
ACAI_DATA_DIR="$HOME/.acai" rust/target/debug/ccusage acai daily --json --offline
ACAI_DATA_DIR="$HOME/.acai/sessions" rust/target/debug/ccusage acai daily --json --offline
```

Do not point these variables at the adjacent source repositories:

```sh
CAKE_DATA_DIR=../cake
ACAI_DATA_DIR=../acai-ts
```

Those paths are source repos, not runtime telemetry stores. The repo-local
`../cake/.cake` and `../acai-ts/.acai` directories contain config/plugin files,
so they correctly return zero usage.

## Cargo Run Alternative

If you prefer `cargo run`, include `--bin ccusage`:

```sh
cargo run --manifest-path rust/Cargo.toml -p ccusage --bin ccusage -- cake daily --json --offline
cargo run --manifest-path rust/Cargo.toml -p ccusage --bin ccusage -- acai daily --json --offline
```
