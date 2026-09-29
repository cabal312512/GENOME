"""Package self-contained exports using only Python stdlib and GENOME."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import zipfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--exe', type=Path, default=root/'dist/genome.exe')
parser.add_argument('--output', type=Path, default=root/'dist/GENOME-examples.zip')
args = parser.parse_args()
exe = args.exe.resolve()
out = root/'artifacts/example-export'
out.mkdir(parents=True, exist_ok=True)
rows, files = [], []

def run(*arguments):
    p = subprocess.run([str(exe), *map(str, arguments)], capture_output=True,
                       timeout=30, check=True)
    return p.stdout.decode('utf-8').strip()

for recipe in sorted((root/'examples/recipes').glob('*.grecipe')):
    data = recipe.read_bytes()
    verification = run('--verify-recipe', recipe)
    kinds = ['png', 'html', 'atlas']
    if data[5] == 1:
        kinds.append('palette')
        if data[16:19] == bytes([1, 0, 0]) and data[24] == 0:
            kinds.append('svg')
    row = {'name': recipe.stem, 'recipe_bytes': len(data), 'verification': verification,
           'sha256': hashlib.sha256(data).hexdigest(), 'exports': {}}
    files.append((recipe, recipe.name))
    for kind in kinds:
        suffix = {'atlas': 'atlas.png', 'palette': 'palette.txt'}.get(kind, kind)
        path = out/(recipe.stem+'.'+suffix)
        run('--recipe-export', recipe, kind, path)
        row['exports'][path.name] = path.stat().st_size
        files.append((path, path.name))
        if kind == 'html':
            html = path.read_bytes()
            match = re.search(rb'const DNA=(.*?), SIN=(.*?);', html)
            resources = len(match[1])+len(match[2])
            row['html_costs'] = {'resources': resources, 'runtime_markup': len(html)-resources,
                                 'total': len(html)}
    rows.append(row)
assert len(rows) == 8, 'Expected all eight recipes'
args.output.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(args.output, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for path, name in files:
        z.write(path, name)
    z.writestr('costs.json', json.dumps(rows, indent=2))
    z.write(root/'examples/README.md', 'README.md')
    z.write(root/'LICENSE', 'LICENSE.txt')
    z.write(root/'docs/media/examples.png', 'examples.png')
with zipfile.ZipFile(args.output) as z:
    assert z.testzip() is None
    assert sum(name.endswith('.html') for name in z.namelist()) == 8
print(f'{args.output}: {args.output.stat().st_size} bytes; 8 verified recipes')
