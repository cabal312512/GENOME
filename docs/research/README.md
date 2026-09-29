# Compact research record

`results.csv` retains all 2,652 rows from six frozen runs: exploration/holdout and
seeds 17/42/91. `summary.json` includes ablations, external-codec aggregates and
matched-quality byte/time rows. The raw matrix includes deterministic repetitions;
do not count those as independent observations.

The shared mechanisms were frozen before inspecting held-out results. Later
protected-pixel compilation uses separate line/hole/bridge fixtures. A legacy
random-schedule mistake in the exploratory prototype was corrected before the
freeze; four 64 B cases matched the preserved original EXE byte-for-byte.

Three mechanisms: actual bilinear-basis least-squares refitting, adaptive
rate-aware rectangular partitioning, and sparse periodic fitting with an
integer-decoder-aware coefficient refit. Plain sparse DFT is the reproduced
mathematical baseline; this is not a full reproduction of diffvg, COIN or the
other referenced systems. No global novelty claim is made.

To evaluate your own image directory with the same executable:

```powershell
.\dist\genome.exe --research path\to\images artifacts\run-42 200 42
```

Repeat with seeds 17 and 91. Outputs include canonical input, actual encoded
files, reconstructed PNGs and metrics. `--bench` retains the old search for
compatibility; `--research` compares the new mechanisms. Small default test
fixtures are in `tests/fixtures`; recipe examples are in `examples/recipes`.
The public repository does not bundle the entire original experimental image
set or intermediate source snapshots. Do not call a new run an exact replication
of the frozen corpus unless you reproduce its inputs as well.

Run the targeted topology probe with:

```powershell
cargo run --release -p genome-core --example pixel_probe
```

Its generated artifacts are intentionally ignored by Git. See the root
BENCHMARKS.md for failures, resource limits and what was not tested.
