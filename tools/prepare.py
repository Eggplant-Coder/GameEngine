"""Fetch the build modules already pinned by the supplied projects.

No package scripts, npm or global installation. Verify each archive against
the local sha512 integrity BEFORE reading its allowlisted members.
"""
import base64
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from urllib.parse import urlparse

ENGINE=Path(__file__).resolve().parents[1]
REPO=ENGINE.parent
VENDOR=REPO/'practice'/'vendor'
CACHE=ENGINE/'.dev-deps'
TS=json.loads((REPO/'practice/web-lol-main/package-lock.json').read_bytes())['packages']['node_modules/typescript']
THREE=json.loads((VENDOR/'three-release.json').read_bytes())
def prepare(name,meta,files):
    target=CACHE/(name+'-'+meta['version'])
    stamp=target/'manifest.json'
    if stamp.exists() and all((target/f).is_file() for f in files):
        manifest=json.loads(stamp.read_bytes())
        if all(manifest.get(f)==hashlib.sha256((target/f).read_bytes()).hexdigest() for f in files):
            print(name,meta['version'],'verified');return
    url=meta.get('resolved') or meta['origin']
    assert urlparse(url).hostname=='registry.npmjs.org' and url.startswith('https://')
    raw=subprocess.check_output(['curl.exe','-fsS','--max-time','50','--retry','1',url])
    if 'sha512-'+base64.b64encode(hashlib.sha512(raw).digest()).decode()!=meta['integrity']:
        raise RuntimeError('archive integrity check failed for '+name)
    record={}
    with tarfile.open(fileobj=io.BytesIO(raw),mode='r:gz') as bundle:
        for relative in files:
            member=bundle.getmember('package/'+relative)
            if not member.isfile() or member.size>20_000_000:raise ValueError(relative)
            data=bundle.extractfile(member).read()
            p=target/relative
            p.parent.mkdir(parents=True,exist_ok=True)
            p.write_bytes(data)
            record[relative]=hashlib.sha256(data).hexdigest()
    stamp.write_text(json.dumps(record,indent=2),encoding='utf8')
    print(name,meta['version'],'sha512 OK')
if __name__=='__main__':
    subprocess.run([sys.executable,'-B',str(REPO/'tools/storage.py'),'--check-gb','0.25'],check=True)
    prepare('typescript',TS,['lib/typescript.js','LICENSE.txt'])
    prepare('three',THREE,['examples/jsm/loaders/GLTFLoader.js','examples/jsm/utils/SkeletonUtils.js',
        'examples/jsm/utils/BufferGeometryUtils.js','LICENSE'])
