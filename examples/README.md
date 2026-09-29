# Editable examples

Open any file in `recipes/` with GENOME. No original image, model or remote
resource is needed. The artwork is original project material under the MIT License.

Weave, texture and hatch demonstrate periodic fitting. Weave-color recolors the
same fitted structure; weave-variant changes real coordinate and motion parameters.
Sprite, sprite-edited and sprite-loop demonstrate palette cells, saved protection
and interior animation.

Generate independent exports with Python 3 and a built EXE:

```powershell
python scripts/package_examples.py --exe dist/genome.exe
```

The ZIP includes recipes, PNGs, 4×4 atlases (16 phases from 0 through 15/16),
offline HTML players, available SVG/palettes and measured costs. Each recipe is
independently verified before packaging. HTML needs a browser; the native app
does not. The examples make no photographic-fidelity claim.
