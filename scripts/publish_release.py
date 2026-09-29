"""Publish only the verified artifact set from the successful main-branch run."""
import hashlib,json,os,re,sys,time,urllib.error,urllib.parse,urllib.request
from pathlib import Path

root=Path(__file__).resolve().parents[1]
manifest=json.loads((root/'.github/release.json').read_text())
version=manifest['version'];tag='v'+version
assert re.fullmatch(r'\d+\.\d+\.\d+',version)
repo=os.environ['GITHUB_REPOSITORY'];sha=os.environ['GITHUB_SHA']
assert repo=='cabal312512/GENOME' and os.environ['GITHUB_REF']=='refs/heads/main'
if not manifest.get('publish'):sys.exit('Release manifest is disabled')
token=os.environ['GITHUB_TOKEN'];base='https://api.github.com/repos/'+repo
folder=Path(sys.argv[1]);expected=[f'GENOME-{version}-windows-x64.exe',f'GENOME-{version}-windows-x64.zip',f'GENOME-{version}-windows-x64-compact.zip',f'GENOME-{version}-examples.zip','SHA256SUMS.txt']
assert sorted(p.name for p in folder.iterdir())==sorted(expected),'Unexpected or missing release assets'
assert f'version = "{version}"' in (root/'Cargo.toml').read_text()
hashes={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.iterdir()}
for line in (folder/'SHA256SUMS.txt').read_text().splitlines():
    digest,name=line.split('  ',1);assert hashes[name]==digest

def request(method,url,data=None,raw=False):
    assert urllib.parse.urlsplit(url).hostname in ['api.github.com','uploads.github.com']
    body=data if raw else json.dumps(data).encode() if data is not None else None
    headers={'Authorization':'Bearer '+token,'Accept':'application/vnd.github+json','User-Agent':'GENOME-release','X-GitHub-Api-Version':'2022-11-28'}
    if body is not None:headers['Content-Type']='application/octet-stream' if raw else 'application/json'
    with urllib.request.urlopen(urllib.request.Request(url,data=body,headers=headers,method=method),timeout=90) as response:
        return json.load(response)

try:release=request('GET',base+'/releases/tags/'+tag)
except urllib.error.HTTPError as e:
    if e.code!=404:raise
    release=None
if release and not release['draft']:
    print('Published release already exists; not modifying '+release['html_url']);sys.exit(0)
if release:
    assert release['target_commitish']==sha,'Existing draft targets another commit'
else:
    notes=(root/manifest['notes']).read_text(encoding='utf-8')
    release=request('POST',base+'/releases',{'tag_name':tag,'target_commitish':sha,'name':'GENOME '+version,'body':notes,'draft':True,'prerelease':False})
existing={a['name']:a for a in release['assets']}
upload=release['upload_url'].split('{',1)[0]
for name in expected:
    path=folder/name
    if name in existing:
        asset=existing[name]
    else:
        asset=request('POST',upload+'?name='+urllib.parse.quote(name),path.read_bytes(),raw=True)
    assert asset['size']==path.stat().st_size and asset['state']=='uploaded',name
    # GitHub's server-calculated digest checks actual uploaded content.
    for _ in range(5):
        asset=request('GET',base+'/releases/assets/'+str(asset['id']))
        if asset.get('digest'):break
        time.sleep(1)
    assert asset.get('digest')=='sha256:'+hashes[name],name+' digest mismatch/unavailable'
release=request('PATCH',base+'/releases/'+str(release['id']),{'draft':False,'make_latest':'true'})
print('Published '+release['html_url'])
