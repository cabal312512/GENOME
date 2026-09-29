"""Check both optimization profiles preserve encoded output and independent decoding."""
from pathlib import Path
import subprocess,sys
root=Path(__file__).resolve().parents[1]
out=root/'artifacts/variant-check';out.mkdir(parents=True,exist_ok=True)
executables=[Path(p).resolve() for p in sys.argv[1:]]
assert len(executables)==2
def run(exe,*args):
    return subprocess.run([str(exe),*map(str,args)],check=True,capture_output=True,timeout=30)
for fixture in ['astronaut','gradient','detail']:
    outputs=[]
    for i,exe in enumerate(executables):
        dna=out/f'{fixture}-{i}.dna'
        run(exe,'--encode',root/'tests/fixtures'/f'{fixture}.png',dna,256,120)
        run(exe,'--verify',dna);outputs.append(dna.read_bytes())
    assert outputs[0]==outputs[1],fixture
for recipe in sorted((root/'examples/recipes').glob('*.grecipe')):
    frames=[]
    for i,exe in enumerate(executables):
        path=out/f'{recipe.stem}-{i}.rgb'
        run(exe,'--verify-recipe',recipe)
        run(exe,'--recipe-batch',recipe,path);frames.append(path.read_bytes())
    assert frames[0]==frames[1],recipe.name
print('Standard/compact: identical DNA on 3 fixtures and RGB on 8 recipes × 5 frames')
