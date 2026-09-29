# Coding and search

## Canonical result

The core has no dependencies, filesystem or GUI objects. `decode(bytes)` validates
the DNA, allocates one bounded RGB canvas, then interprets a finite instruction
sequence. Every candidate is quantized, serialized, decoded through this function
and scored. The GUI displays that RGB buffer. PNG export uses the same buffer.
The original display may use linear texture magnification; decoded pixels are
available with nearest sampling and a pixel grid. Display scaling is not encoding.

## Objective

Let `M(A,T) = 100 * sum((A-T)^2)/(3*N*255^2)`. This is a normalized squared
sample error, **not a similarity percentage**. `D_n` is the documented integer
area-average resize to longest side n (at least one pixel on each axis).

```
multi = .50 M(A,T) + .10 M(D32(A),D32(T))
                    + .15 M(D64(A),D64(T)) + .25 M(D128(A),D128(T))
edge  = 100 * mean(((Tx' - Tx) - (Ax' - Ax))²) / 255²
E     = multi + .05 edge + priority * region
```

Edge uses right and down adjacent pairs on the 64-side images, three channels,
and only existing pairs. Zero pairs mean zero edge error. Region is separately
normalized by `3*sum(mask)*255²`, again multiplied by 100. Empty masks contribute
zero. Overlapping brush/rectangle strokes take their union, represented as 255;
eraser writes 0. Priority defaults to 4. Mask changes create a new objective ID
covering target pixels, dimensions, mask and priority. Prior DNA may be reused
only after decoding and scoring with the new objective.

## Proposals

- Immediate solid mean-color result, then aspect-aware RGB565 grids at several
  byte allocations, each tested with nearest and bilinear sampling.
- Least-squares horizontal and vertical gradient starts.
- A separate greedy geometric start groups coarse color bins, estimates bounded
  regions and tests rectangles, ellipses and triangles. This can compete with a
  grid without requiring every intermediate geometric program to win globally.
- Seeded xorshift64 proposals focus on high-error locations, with additional
  protection weighting. Opaque primitive colors come from the covered source.
  Geometry/grid parameter changes, whole-operation removal and new operations
  compete by canonical error and real encoded length.
- Local 4×4 integer Haar synthesis with sparse, quantized RGB coefficients. The
  encoder computes regional residual cell averages, forward Haar coefficients,
  a shared integer scale, then selects energy-ranked coefficients that fit.
- A two-byte finite mirror instruction is accepted only after actual encoding
  and rescoring. It copies existing first-half structure, never references an
  external image or hides a lookup table.

The frontier is ordered by actual DNA length and error. `best(B)` is the lowest
known error with length at most B. It may leave bytes unused. Larger selections
query a superset of the same feasible candidates. Baselines remain available
unless replaced by no-larger, no-worse results. The working frontier is capped
at 192 entries, preserving the standard budget winners; milestones at 24 and
GUI milestones at 12. This is a heuristic optimizer, not a global optimum claim.

One worker performs 3000 bounded proposal steps per GUI pass. Three of every four
steps target the requested budget; every fourth explores the other standard
budgets. Pause/continue preserves the search state; Cancel invalidates its task
generation. Continuing a completed pass starts a new seeded pass from existing
DNA. Fresh search resets those starts. A separate I/O worker handles import,
ablation and independent verification. Latest-only job/snapshot slots and task
generation checks prevent unbounded queues and stale-image publication. UI
snapshots are limited to approximately four per second. Idle/paused search waits
on a condition variable; there is no continuous repaint loop when idle.

## Attribution

An instruction is one removable unit. Header/background/checksum are shared
16-byte overhead. Removing a unit produces a fresh, legal program and checksum:
`saved = len(full) - len(without)`, `delta = E(without) - E(full)`.
The ledger shows `delta/saved`, preserving negative and zero error changes.
There are no indexed dependencies to repair. A later mirror reads the remaining
canvas. Contributions describe the current context and cannot be summed into
total image quality. Analysis is on demand in the I/O worker and is tied to the
exact candidate. A temporary preview does not alter saved DNA; explicit Remove
does, and can be undone.

## Intentional choices

No neural model, full-stream compression, genetic crossover, hidden texture
lookup, arbitrary code or incremental renderer. CPU/full-render correctness and
small distribution size take priority over a more elaborate optimizer. Input
files can be complex photos: the quantized color grid always supplies a feasible
general path. Structural and residual search can improve it, but improvements
vary with content and budget.

## 0.2 additions and research interpretation

`advanced.rs` refits the actual endpoint-aligned bilinear basis. Weighted sparse
normal equations have at most nine neighboring control coefficients per row;
24 Gauss–Seidel passes precede RGB565 quantization and canonical rescoring.
This fixes an area-average/interpolation mismatch diagnosed in the old grid seed.
Three 55/80/100% allocations compete. Least squares is established mathematics;
the contribution here is the implementation and its measured integration.

`partition.rs` uses weighted integral RGB sums and squared error, exhaustive
quantized cuts and a gain priority queue. Each binary split costs five more
bytes; leaves cover disjoint rectangles. An all-midpoint ablation isolates the
adaptive-cut benefit. Flat graphics benefit strongly; gradients expose blocking.
The production portfolio retains old candidates rather than always choosing a
tree. Final acceptance always uses the multiscale/edge objective, not its simpler
SSE split proposal score. No global optimum is claimed.

`recipe.rs` fits sparse periodic Fourier color fields. A 32-square DFT proposes
frequencies; three coordinate passes refit coefficients against the actual
integer sine basis on the canonical image, quantize to 1/16 and remove exact-zero
terms. The first prototype's straight DFT caused amplitude/phase mismatch; the
decoder-aware refit was the successful revision. This is a reproduction and
engineering combination of known ideas, not a claim of a new Fourier method.
Periodic coordinates plus integer temporal frequencies ensure a 1024-step cycle.
Seed, motion and other edits are serialized; no frame-specific hidden pixels.

Pixel compilation uses deterministic farthest-color initialization and 16
palette k-means passes. Marked source pixels are averaged separately into their
output cells before quantization, so a protected narrow connection is not diluted
by unmarked background. A packed lock map protects cells from isolated-cell
cleanup and merges that would change them. Manual painting/palette edits are
intentional overrides. There is no general topological guarantee for conflicts
within a cell or insufficient palettes. `pixel_probe` records components and
holes on three targeted structural cases, not semantic understanding.

`solve.rs` searches the standard budget ladder with real global/region/edge
predicates. These are checked separately on decoded candidates, unlike the
weighted search objective. It retains feasible results seen on the scalar
frontier, then picks the shortest. The scalar frontier and finite candidate
generation can miss other feasible solutions; "smallest found" is literal.
The fallback minimizes summed positive violations among retained candidates.
Exchange fixes the current serialized byte count as a cap, tries whole-grid/tree
refits, up to 32 unit removals and 240 proposals, and returns up to three real
encoded alternatives. Region gains can trade away global quality; both deltas
and a difference map are shown before applying. Values are never obtained by
adding independent ablation contributions.

Research evidence and limits: `BENCHMARKS.md` and the compact records in `docs/research/`; full intermediate
archives are retained locally rather than bundled in the source distribution. The 0.2
search portfolio is a useful engineering improvement over 0.1, while high-budget
PNG/WebP fidelity remains substantially stronger on this corpus.
