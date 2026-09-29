# GENOME DNA v1 / v2 and recipe v1

All sizes include the complete file. Integers are little endian. No external data,
compression or code execution is permitted. Maximum file: 8192 bytes in v1,
16384 in v2;
maximum canvas side: 512; maximum operations: 1024; maximum grid side: 64.
Canvas pixel count times operation count must not exceed 67,108,864; this is a
conservative decoder work cap, also enforced by the encoder.

Header (12 bytes): ASCII `GDNA`, version u8 = 1 or 2, flags u8 = 0, width u16,
height u16, background RGB565 u16. A CRC-32/ISO-HDLC u32 covers every preceding
byte and closes the file. The minimum valid file is 16 bytes. The operation
stream ends immediately before the checksum; no padding is accepted.

RGB565 expands by `(r*255+15)/31`, `(g*255+31)/63`, `(b*255+15)/31` using
integer division. Samples are gamma-encoded sRGB bytes (no linear-light or ICC
conversion). Compositing is `(src*a+dst*(255-a)+127)/255`. Geometry uses integer
pixel centers. Coordinates are normalized bytes; positions map with
`q*dimension/255`, extents map with `max(1,q*dimension/255)` and clip to canvas.

| Opcode | Bytes after opcode | Meaning |
|---|---|---|
| 1 | width u8, height u8, interpolation u8, RGB565[width*height] | Full canvas color grid. 0 nearest; 1 bilinear, aligned to first/last sample, fixed-point 16-bit weights. |
| 2 | axis u8, start RGB565, end RGB565 | Full canvas gradient. Axis 0 horizontal, 1 vertical. Endpoints at first/last pixels. |
| 3 | x,y,w,h u8, RGB565, alpha u8 | Rectangle |
| 4 | x,y,w,h u8, RGB565, alpha u8 | Ellipse inscribed in rectangle |
| 5 | x0,y0,x1,y1,x2,y2 u8, RGB565, alpha u8 | Triangle, inclusive edge tests; zero area draws nothing |
| 6 | x,y,w,h u8, scale u8, count u8, entries[count] | 4×4 Haar residual. Scale 1..64, count 1..16. Each entry: coefficient index u8, signed R/G/B i8. Sorted unique indices 0..15. |
| 7 | axis u8 | Mirror first half to second. 0 horizontal, 1 vertical. One finite canvas pass, no nested replay. |
| 8 (v2 only) | data_length u16, tree bytes[data_length] | Full canvas binary partition tree. |

Operations execute in file order. Full-canvas operations overwrite previous
pixels. Residual coefficients use separable hierarchical Haar synthesis: in each
row, `[a,b,c,d]` becomes `[a+b+c,a+b-c,a-b+d,a-b-d]`; then the same transform
on columns. Multiply stored signed coefficients by scale before synthesis.
Each output cell covers its integer nearest-neighbor subdivision of the block.
Residuals add to existing RGB and clamp once per channel to [0,255]. Forward
analysis uses pair averages/differences in f64; encoding rounds to nearest
(ties away from zero), then clamps to [-127,127]. Only the integer inverse is
normative for decoding. Missing coefficients are zero. Blocks clip at edges.

An ablation removes exactly one complete operation, then writes a new checksum.
The background and fixed header remain. No operation references another by ID;
mirror reads the already-rendered canvas, so removal always remains legal.
Checksum detects accidental damage, not malicious tampering. The decoder is
generic and independent of image loading, fonts, settings and search state.

## Version 2 partition

The encoder selects v2 only when a partition is present or the file exceeds
8192 bytes. Existing v1 decoding is unchanged; opcode 8 in v1 is rejected.
The tree uses preorder: leaf `0, RGB565:u16`; internal node `1,q:u8` splits
in X, `2,q:u8` splits in Y, followed by its lower-coordinate then higher-coordinate
child. Start with `[0,0,width,height)`. Split at `floor(q*extent/256)` relative
to that node's minimum. Empty children, unknown tags, depth greater than 64,
truncation or unused bytes are errors. The decoder uses an explicit stack and
covers each output pixel exactly once per partition operation.

## Editable GREC v1 (`.grecipe`)

This is a distinct file type, not an unversioned extension of DNA. All arithmetic
and limits are specified by `crates/genome-core/src/recipe.rs`; the independently
implemented HTML decoder is checked against its RGB output. Maximum file 8192 B;
dimensions 1..512. No original image, path, network, bitmap dictionary or model.
Integers little endian; signed fields are two's complement. Last four bytes are
CRC-32/ISO-HDLC over everything preceding them; trailing data is forbidden.

| Offset | Field | Limits |
|---:|---|---|
| 0 | `GREC`, version u8=1 | 5 bytes |
| 5 | kind u8 | 0 waves, 1 cells |
| 6 | width u16, height u16 | 1..512 |
| 10 | seed u32 | all values |
| 14 | period_ms u16 | 250..30000 |
| 16 | density u8 | 1..12 |
| 17 | shear i8 | -8..8 |
| 18 | warp u8 | 0..128 |
| 19 | gain u16 | 0..768; unity 256 |
| 21 | phase u16 | 0..1023 |
| 23 | motion i8 | -4..4 |
| 24 | shade u8 | 0..64 |
| 25 | kind-specific data | below |

Waves: mean RGB u8[3], term count u8 (1..48), then 14 bytes per term:
frequency X/Y i8 (-31..31, not both zero), cosine RGB i16[3], sine RGB i16[3]
(each -8192..8192). Complete size `33+14*n` bytes. Native amplitude unit is 1/16.

Cells: grid width/height u8 (1..64), palette length u8 (1..16), palette RGB triples,
grid indices in row order (two per byte, first low nibble), protected flags
(eight per byte, first low bit). Complete size `32+3*palette+ceil(cells/2)+ceil(cells/8)`.
Protection prevents cleanup/merge and painting of protected indices; erase a lock
before painting that cell. Palette edits deliberately recolor associated cells.
Grid indices do not move when
interior shading animates. Cell artwork can have an obvious repeated tile edge;
periodicity does not imply arbitrary cell pictures have smooth borders.

Shared normative sine table: `assets/sine1024.bin`, 1024 signed little-endian i16
samples, 2048 bytes, included in the EXE and included again in each independent
HTML player. Spatial coordinates and time use 1024 units/turn. Sample coordinates
are `floor(x*1024/width)`, likewise Y. Signed division truncates toward zero.
Coordinates wrap before transforms; `u=x*density+shear*y+warp*sin(y+t)/32767`,
`v=y*density`. Waves sum terms on this integer lattice, including a seed-derived
integer temporal frequency per term. The final channel is mean plus
`sum*gain/(32767*16*256)`, clamped to 0..255. The hash uses wrapping u32
`(seed+index*131)*1664525+1013904223`. Term phase adds
`t*motion*(hash%3+1)+(hash%1024)*phase/1024`.

PNG is the exact recipe canvas at time zero. Atlas is 16 phases, 4 by 4 frames,
with each frame's longest side at most 128 and the recipe aspect ratio preserved.
SVG emits actual cell row-run paths; it is enabled only for unwarped, unshaded
cell geometry. HTML contains its own recipe bytes, sine table and runtime.
The native recipe size is distinct from total export size: for HTML,
`total = serialized resources + runtime/markup`, with recipe payload already
included in serialized resources. Runtime and textual-array overhead are never
claimed as free. The browser itself is a platform prerequisite for HTML, not for
running the native EXE. Experimental GPKX files are research artifacts only.
