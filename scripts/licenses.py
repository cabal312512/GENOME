"""Collect notices from the exact Cargo lock resolution, including build tools."""
import json, subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[1]
metadata=json.loads(subprocess.check_output(['cargo','metadata','--locked','--format-version','1','--filter-platform','x86_64-pc-windows-gnu'],cwd=root))
nodes={n['id'] for n in metadata['resolve']['nodes']}
parts=['GENOME THIRD-PARTY NOTICES\n\nIncludes resolved Windows dependencies and development/build dependencies.\nSystem Windows DLLs and installed Microsoft fonts are not redistributed.\n']
for pkg in sorted(metadata['packages'],key=lambda p:p['name']):
    if pkg['id'] not in nodes or pkg['name'].startswith('genome-'):continue
    base=Path(pkg['manifest_path']).parent
    parts.append('\n'+'='*72+'\n'+pkg['name']+' '+pkg['version']+'\nLicense: '+str(pkg.get('license'))+'\nSource: '+str(pkg.get('repository') or pkg.get('source'))+'\n')
    files=sorted({p for pattern in ['**/LICENSE*','**/LICENCE*','**/COPYING*','**/NOTICE*'] for p in base.glob(pattern) if p.is_file() and p.suffix not in ['.rs','.html']})
    if pkg.get('license_file'):files.append(base/pkg['license_file'])
    for path in files:
        try:parts.append('\n--- '+str(path.relative_to(base))+' ---\n'+path.read_text(encoding='utf-8'))
        except (UnicodeError,FileNotFoundError):pass
parts.append('\nNoto UI CJK subset (renamed Genome-UI-CJK)\n'+(root/'assets/licenses/OFL-Noto.txt').read_text(encoding='utf-8'))
runtime=root/'.tools/w64devkit/COPYING.MinGW-w64-runtime.txt'
if runtime.exists():parts.append('\nMinGW-w64 runtime\n'+runtime.read_text(encoding='utf-8'))
for name in ['GCC-RUNTIME-EXCEPTION.txt','GPL-3.0.txt']:
    p=root/'assets/licenses'/name
    if p.exists():parts.append('\n'+name+'\n'+p.read_text(encoding='utf-8'))
(root/'THIRD-PARTY-NOTICES.txt').write_text('\n'.join(parts),encoding='utf-8')
print('Notice bytes:',(root/'THIRD-PARTY-NOTICES.txt').stat().st_size)
