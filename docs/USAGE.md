# GENOME guide

## Start

Run `genome.exe` from a writable folder. Settings remain beside it. First launch
is English/light; the top-right settings offer English, Chinese, Japanese and
Korean. The moon/sun switches themes. No account, server or runtime downloads.

Drop an image or open it with Ctrl+O. PNG/JPEG/WebP/BMP/GIF (first frame), DNA
and GRECIPE are supported. Images are read, not overwritten. Alpha inputs ask
for an RGB background. Reconstruction uses a 256-pixel longest side.

## Rebuild

Choose a budget using the lower rail or byte field. The number counts the entire
DNA file, including its header and checksum. Lower budgets deliberately discard
detail. Space pauses or continues; the circular arrow starts a fresh search.

The lock tool selects a source rectangle or brush area. Priority reallocates
the same budget; it is not a pixel-perfect promise. The ledger evaluates actual
instruction removals, their saved bytes and error changes. Preview is temporary;
Remove applies a valid encoded edit. Ctrl+Z restores the previous edit.

Verify DNA starts a clean decoder subprocess with only the DNA and compares RGB.
This is independence testing, not an OS security sandbox. Export reconstructed
PNG or a solved-budget sheet using the toolbar menu.

## Create

Choose Pattern and Fit from image. A marked source region limits pattern fitting
to its bounding box. Base color, amplitude, density, slant, bend and variants
change the serialized rules. Coordinates and loop settings fold away.

Use 3×3 tiles and Play loop to inspect repetition. Save GRECIPE and reopen without
the source. The export menu offers PNG, 16-frame atlas and independent HTML.
HTML contains its table, encoded data and runtime, so its total size is larger
than the native recipe. The animation is designed motion, not inferred physics.

Pixel art supports 16/32/64 grids and 4/8/16-color limits. Source marks influence
protected output cells before quantization. Palette buttons edit colors; choose
a palette index and Paint to correct cells. Lock cells prevents painting, cleanup
or merging those indices; Erase removes locks. Cleanup and edits can be undone.
Interior texture animates shading without moving the cell geometry. Unwarped,
unshaded cells can export SVG paths and palette text.

Incompatible small-grid features cannot always be preserved. Periodic rules can
blur hard edges and fail on noise/photos. Error is not a similarity percentage.

## Explore

Set independent maximum global, protected-region and edge errors, then Find
smallest. The footer sets the maximum tested budget. Results show tested budgets
and the smallest feasible candidate found by a finite heuristic. If none meets
all requirements, an unmet fallback is explicitly labelled before applying.

Reallocate holds the current file's actual byte count fixed. Alternatives include
full representation refits and byte reallocation. Region improvement may worsen
global quality; both deltas are shown. Preview, change map, Apply and Undo remain
separate. Teal indicates improvement in the change map; red indicates regression.

## Shortcuts and CLI

Ctrl+O open; Ctrl+S save DNA/recipe; Space pause/play; Ctrl+Z undo; Esc dismiss.
Run `genome.exe --help` for all commands. Representative commands:

```powershell
.\genome.exe --encode photo.jpg memory.dna 256 1200
.\genome.exe --decode memory.dna restored.png
.\genome.exe --verify memory.dna
.\genome.exe --fit pattern.png pattern.grecipe waves 32
.\genome.exe --recipe-export pattern.grecipe html pattern.html
.\genome.exe --verify-recipe pattern.grecipe
.\genome.exe --fit sprite.png sprite.grecipe cells 32 8
.\genome.exe --inverse photo.jpg result.dna 1.5 1.2 2 4096 .32 .08 .70 .45
.\genome.exe --exchange photo.jpg memory.dna revised.dna .32 .08 .70 .45
```

Input caps: 32 MiB, 16 million source pixels, 8192 pixels/side; standard canvas
256, format maximum 512. Eight-bit sRGB sample arithmetic; no ICC/HDR conversion.
EXIF orientation is applied. DNA stores reconstruction; GRECIPE stores editable
rules, loop settings and cell locks. Source masks and undo history are session state.
Windows/driver caches are managed by the OS; GENOME itself performs no network,
telemetry, registry/PATH changes or installation. A fresh Windows VM is not part
of the claimed local acceptance.
