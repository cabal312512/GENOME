# GENOME 0.2

An offline native creative tool. Single portable EXE, no model download or server.
Default English / Light; English, Chinese, Japanese and Korean; teal in both themes.

- **Rebuild:** 32 B–16 KiB real-file budgets, decoder-aware grid fitting and
  adaptive partitions alongside the original search, protected regions and
  instruction-removal ledger. Existing v1 DNA still opens.
- **Create:** fit repeated patterns into editable periodic rules; change color,
  density, slant, bend and variation. Save/reopen `.grecipe` without the source.
  Tile preview, designed exact-loop animation, PNG, 16-frame atlas and offline
  HTML player. Every export includes everything it needs.
- **Pixel art:** palette/grid limits, pre-quantization protection, cell paint and
  locks, palette edits/merge, cleanup, undo, PNG/SVG/palette/atlas output.
- **Explore:** independent numerical error constraints, smallest found feasible
  file and explicit unmet fallback; actual capped-byte reallocation with global/
  region tradeoffs, temporary preview, change map, apply and undo.

The frozen CPU research used 12 exploration images, 5 held-out images, 6 budgets,
and seeds 17/42/91. At matched 300 ms per-budget curve steps, hybrid versus legacy
had 64 wins, 3 ties and 8 losses on 75 common held-out pairs; median error ratio
was 0.684. This is a finite heuristic and the metrics are not human judgments.
At 256 B, tuned PNG/JPEG/WebP won global MSE on all five held-out images; ordinary
codecs remain better for faithful general image storage at moderate/high budgets.

All five sampled animation times match the native decoder and independently
exported JS byte-for-byte. Loop endpoints are exact, and actual Edge rendering
was checked. Small source-guided line/hole/bridge tests preserve structure that
ordinary shrinking loses. Shared-palette packing was trialed, but only saved
nine bytes on a related four-frame set and enlarged unrelated data; no unfinished
pack editor is included. Variation controls are manual, not semantic inference.

The public source includes compact benchmark records in `docs/research`, tests,
editable examples and reproduction entry points. Large experimental snapshots,
development tools and local logs are excluded. The versioned examples ZIP contains
independent works and measured export costs.

Local unit, process, format, export and native GUI checks do not substitute for
a fresh Windows VM. Fresh-machine acceptance, alternate GPU drivers and human blind quality testing
remain unverified; the public Windows workflow separately checks MSVC builds. See README for controls and FORMAT
for the serialized rules; no pixel-perfect or theoretical-minimum promise.
