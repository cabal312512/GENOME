# Measurements and limits

Local research on 2026-09-29: Windows 11 x64, Intel i7-13650HX, 24 GB RAM,
Rust 1.98.1 GNU. Fitting/decoding ran on CPU. Public CI builds use MSVC, so exact
binary sizes and timings differ. Release asset sizes and checksums are authoritative.

## Frozen comparison

12 exploration and 5 held-out images; longest side 256; full-file budgets
64/128/256/1024/4096/16384 B. Seeds 17/42/91. Global normalized RGB MSE,
multiscale+edge objective E, actual bytes and wall time are recorded separately.
The prior format cannot encode above 8192 B. No human blind-quality study.

| Method / old search | Exploration wins / ties / losses | Holdout wins / ties / losses | Median E ratio (exploration / holdout) |
|---|---:|---:|---:|
| Refit grid alone | 104 / 0 / 76 | 43 / 0 / 32 | .976 / .907 |
| Adaptive tree alone | 109 / 0 / 71 | 49 / 0 / 26 | .904 / .912 |
| Additive portfolio | 154 / 26 / 0 | 62 / 13 / 0 | .655 / .684 |
| Matched-time portfolio | 157 / 11 / 12 | 64 / 3 / 8 | .658 / .684 |

The additive portfolio retains old candidates and does extra work. The matched-time
protocol instead gives both methods 300 ms per ascending budget, including starts;
previous budget winners can be carried forward in both. This is a curve protocol,
not six independent runs. Maximum observed common-budget step: 304.247 ms.
Timed worst-case E ratios were 1.146 exploration and 1.084 held-out. Deterministic
methods repeated across seeds are not independent samples.

Adaptive-vs-midpoint ablation median E ratio: .666/.641. Refitted periodic versus
plain sparse Fourier: .983/.984, with 9 exploration and 3 held-out losses.
All six matrix runs together took about 319 s; largest observed working set was
35,241,984 B. Candidate counts are not treated as a speed metric.

## External codecs and failures

A separate real encoder sweep searched 16 sizes, true-color and palette PNG,
10 JPEG/WebP qualities and lossless WebP. Complete files plus a four-byte canvas
metadata sidecar were charged; valid files were decoded and resized for measurement.
This is a quality-tuned comparison, not equal codec runtime.

At 64/128/256/1024/4096/16384 B, hybrid global-MSE wins against the best external
codec were 11/6/1/0/1/0 of 12 exploration images, and 5/1/0/0/0/0 of 5 held-out images.
External codecs often reconstruct exactly at higher budgets. GENOME does not
replace general-purpose PNG/WebP compression.

Trees introduce blocking on gradients. Sparse periodic fields blur hard stripes,
lose irregular details and fail on photos/noise. The revised periodic prototype
reduced three pattern payloads from 481 B each to 61/103/173 B, but the independent
HTML player is about 13 KiB because it includes table, data and runtime.

At fixed 252 B, one protected-photo exchange reduced region MSE from 2.544444 to
1.056907 while worsening global MSE from 3.106100 to 3.952734. Both are shown to users.
Marked line/hole/bridge probes preserved structures that plain shrinking lost;
that is user-guided preservation, not a general topology/semantic guarantee.
A shared-palette pack trial saved only nine bytes on four related frames and grew
unrelated files by 51 B. No unfinished pack-compression feature is shipped.

## Evidence and acceptance

[Raw compact matrix](docs/research/results.csv), [summary](docs/research/summary.json),
[protocol and reproduction](docs/research/README.md), [primary references](docs/research/RELATED_WORK.md).
Large binaries, full experiment archives and original environment logs remain
outside the source repository. The original old executable/source were preserved locally.

28 local release tests pass. Rust and exported JS match five frame times exactly;
loop endpoints, serialized locks, budgets, constraints and malformed data are checked.
Actual Edge rendering, local native UI, four languages and minimum-size layouts were
inspected. Some scripted GUI clicks were focus-sensitive; a fully automated native
file-dialog/paint/undo end-to-end test is not claimed. Fresh Windows VM, alternative
GPU drivers and human visual-quality studies remain unverified.
