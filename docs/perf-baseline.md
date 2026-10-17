# Performance baseline

Reproducible baseline numbers for the fork, taken before any perf/debloat work.
Every number below has the exact command next to it; re-run the command on the
same commit to compare. All measurements were taken without a Spotify login,
without playing audio, and without touching `~/.config/spotatui`.

Machine: 12 logical CPUs, measured under concurrent unrelated load from other
agents on the same host (see "Measurement conditions" below) - treat absolute
wall-clock numbers as noisy and the per-feature-set deltas as the more
reliable signal. `rustc`/`cargo` 1.98.1. `[profile.release]` in `Cargo.toml`
is `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true` - small
binaries, slow release compiles and slow release relinks are expected by
design, not a regression.

## Measurement conditions

Build/timing numbers use a **dedicated, empty `CARGO_TARGET_DIR`**, not the
shared `$HOME/.cache/spotatui-target` other agents iterate against. Two
reasons: a "cold build" number is meaningless against a cache that already has
warm artifacts, and sharing the directory would serialize on the other agents'
build lock and skew wall-clock time. Test/clippy numbers in this doc *do* use
the shared cache, matching the day-to-day gate in `AGENTS.md`.

```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
BENCH_DIR=$HOME/.cache/spotatui-bench-target   # pick any empty, dedicated dir
```

## Build time

| Feature set | Cold (empty target dir) | Warm (no-op rebuild) | Incremental (touch `src/lib.rs`, relink) |
| --- | --- | --- | --- |
| slim (`--no-default-features --features telemetry,tui`) | 3m 53s | 0.21s | 2m 43s |
| default | 10m 10s | 0.38s | 4m 42s |

```bash
# Cold
rm -rf "$BENCH_DIR"
time cargo build --release --locked --target-dir "$BENCH_DIR" \
  --no-default-features --features telemetry,tui

# Warm no-op (immediately after, nothing changed)
time cargo build --release --locked --target-dir "$BENCH_DIR" \
  --no-default-features --features telemetry,tui

# Incremental (one crate recompiles, then the whole release/LTO binary relinks)
touch src/lib.rs
time cargo build --release --locked --target-dir "$BENCH_DIR" \
  --no-default-features --features telemetry,tui
```

Replace `--no-default-features --features telemetry,tui` with no flags at all
for the default feature set (`cargo build --release --locked --target-dir
"$BENCH_DIR"`).

The incremental numbers (2m 43s slim, 4m 42s default, to relink after
touching one line) are the headline cost of `lto = true` +
`codegen-units = 1`: changing a single line in the crate re-links the entire
release binary under LTO, and the default feature set has more code to link
through (librespot/OAuth, etc.) so its relink costs more. That is why
`AGENTS.md` points contributors at plain `cargo build`/`cargo test` (dev
profile, no LTO) for iteration and reserves `--release` for the final
artifact.

## Binary size (release, `strip = true`)

| Feature set | Binary | Size |
| --- | --- | --- |
| slim (`telemetry,tui`) | `$BENCH_DIR/release/spotatui` | 9,248,656 bytes (8.82 MiB) |
| default | `$BENCH_DIR/release/spotatui` | 19,230,272 bytes (18.34 MiB) |

```bash
ls -la "$BENCH_DIR/release/spotatui"
```

## Tests

```bash
export CARGO_TARGET_DIR=$HOME/.cache/spotatui-target   # shared cache, matches the CI gate
cargo test --no-default-features --features telemetry,tui
```

Result: **1604 passed, 1 ignored, 0 failed, finished in 3.55s** (warm, shared
cache; this run also compiled the new `#[ignore]`d baseline harness below).
The 1 ignored test is the frame-render harness itself - it is `#[ignore]`d so
collecting these numbers never slows or flakes the normal CI gate.

```bash
cargo fmt --all                                                         # clean
cargo clippy --no-default-features --features telemetry,tui -- -D warnings   # clean
```

## Startup time (`--help` / `--version`, no login, no config write)

clap handles `--help`/`--version` and exits before `boot()` runs, so neither
flag touches `~/.config/spotatui`, the network, or Spotify. Measured with the
slim release binary from the cold-build step above, 3 warm-up runs discarded,
then 20 timed runs (wall-clock process spawn-to-exit, Python
`subprocess.run`):

| Command | min | median | mean | max |
| --- | --- | --- | --- | --- |
| `spotatui --version` | 6.93ms | 11.84ms | 12.46ms | 19.55ms |
| `spotatui --help` | 8.31ms | 12.83ms | 13.07ms | 20.17ms |

```bash
BIN="$BENCH_DIR/release/spotatui"
for i in 1 2 3; do "$BIN" --version >/dev/null; done   # warm-up
python3 -c '
import subprocess, time
times = []
for _ in range(20):
    t0 = time.perf_counter()
    subprocess.run(["'"$BIN"'", "--version"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    times.append((time.perf_counter() - t0) * 1000)
times.sort()
print(f"min={times[0]:.2f}ms median={times[len(times)//2]:.2f}ms max={times[-1]:.2f}ms mean={sum(times)/len(times):.2f}ms")
'
```

These numbers were taken on a host with heavy concurrent, unrelated CPU load
(see "Measurement conditions"); treat them as an upper bound, not a floor.

## Frame render time (TestBackend, no terminal, no login)

A `#[cfg(test)]` harness (`tui::ui::tests::frame_render_perf_baseline` in
`src/tui/ui/mod.rs`) builds `App::default()` (pure in-memory, no config/
network I/O - the same constructor the existing TestBackend unit tests in
this file already use), navigates to each of four main screens, and times 500
repeated calls to `draw_main_layout` against a `ratatui::backend::TestBackend`
at 160x50 (one warm-up frame first, to exclude one-time allocator/cache
costs). It is `#[ignore]`d so the normal test gate stays fast and
deterministic; run it explicitly to reproduce:

```bash
export CARGO_TARGET_DIR=$HOME/.cache/spotatui-target
cargo test --release --no-default-features --features telemetry,tui \
  frame_render_perf_baseline -- --ignored --nocapture
```

Debug-profile numbers (`cargo test` without `--release`, shared cache, same
host load as above):

| Screen | us/frame (debug) |
| --- | --- |
| Home | 6726.47 |
| TrackTable | 3401.20 |
| Search | 3615.68 |
| Stats | 4020.73 |

Release-profile numbers (what actually ships, same harness, slim release
binary, `cargo test --release`):

| Screen | us/frame (release) |
| --- | --- |
| Home | 393.49 |
| TrackTable | 206.62 |
| Search | 236.41 |
| Stats | 272.86 |

`opt-level = "s"` + LTO cuts frame time by roughly 15-17x versus the
debug-profile numbers above - expected, since debug carries no inlining and
no optimization, but it is worth having both numbers on record so a future
regression check against either profile has a real baseline.

## Idle wakeups

Not measured by actually running the UI event loop: doing so would need a live
terminal session, and the only way to reach the main screens for real is
through `boot()`, which this baseline avoids (no Spotify login, no
`~/.config/spotatui` writes). Instead, the redraw cadence is read directly from
the two knobs that drive it in `src/core/user_config.rs`:

- `DEFAULT_TICK_RATE_MILLISECONDS = 250` - the idle poll/redraw tick
  (`src/tui/runner.rs` builds `event::Events::new(tick_rate_milliseconds)`),
  i.e. **4 wakeups/second** at rest.
- `DEFAULT_ANIMATION_TICK_RATE_MILLISECONDS = 16` - the tick rate while an
  animation is active (`~60 wakeups/second`), swapped in by
  `runner.rs::current_tick_rate` only when `animation_active`.

Both are user-configurable (`tick_rate_milliseconds`, `--tick-rate` flag), so
4 Hz is the shipped default, not a hard limit.

## Open items

None - all numbers above (slim and default feature sets: cold/warm/incremental
build time, binary size, tests, startup, frame render, idle wakeups) are
filled in. This host had very heavy concurrent build load from other agents
while most of this baseline was collected (load average swung 7-28 on 12
cores, several GB of swap in use, and the host rebooted twice mid-measurement)
- treat the wall-clock numbers in this doc as upper bounds from a noisy,
shared machine, not a quiet-machine floor. The default-feature incremental
number was the exception, captured on a freshly rebooted, otherwise-idle host
(load average ~1.1).
