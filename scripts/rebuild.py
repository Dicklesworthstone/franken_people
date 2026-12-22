"""Replay all authoring jobs twice with only the named recipes in fresh directories."""
from hashlib import sha256
import argparse
import json
import os
from pathlib import Path
from shutil import which
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[1]
RECIPES=['build_basis.py','build_atlas.py','build_portrait.py','sculpt/sections.json','sculpt/forms.py']+[
    'sculpt/'+k+'.py' for k in ('engine','join','trunk','face','extremities','skeleton',
                                'lower','pelvis','axial','solids','cranial','ocular','auricle','temple','planes','nasal','oral','dentition')]
TARGETS={'body':'build_basis.py','anatomy':'build_atlas.py','portrait':'build_portrait.py'}


def write_new(path,data):
    path.parent.mkdir(exist_ok=True,parents=True)
    with path.open('xb') as f:f.write(data)


def sha(blob):
    return sha256(blob).hexdigest()


def clean_build(dst,exe):
    dst.mkdir(parents=True,exist_ok=False)
    src=dst/'recipes'
    receipt={'inputs':{},'outputs':{},'executable_sha256':sha(exe.read_bytes())}
    for name in RECIPES:
        data=(ROOT/'tools'/name).read_bytes()
        receipt['inputs'][name]=sha(data)
        write_new(src/name,data)
    env={'HOME':str(dst),'LC_ALL':'C','PATH':'/usr/bin:/bin','PYTHONHASHSEED':'0'}
    for stem,driver in TARGETS.items():
        event=subprocess.run([sys.executable,'-B','-S',src/driver,dst/stem,'--sculta',exe],
                             cwd=src,env=env,capture_output=True,timeout=480)
        write_new(dst/(stem+'.log'),event.stdout+event.stderr)
        if event.returncode: raise RuntimeError(event.stderr.decode()[-900:])
        result=json.loads((dst/stem/(stem+'.json')).read_text())
        for job,files in result['jobs'].items():
            for ext,k in (('sculta','source'),('obj','obj')):
                if sha((dst/stem/(job+'.'+ext)).read_bytes())!=files[k]:
                    raise ValueError('source or assembly mismatch: '+job)
        for ext in ('json','fpsolid'):
            name=stem+'.'+ext
            raw=(dst/stem/name).read_bytes()
            if ext=='fpsolid' and sha(raw)!=result['sha256']:
                raise ValueError('receipt and packed geometry disagree')
            if raw!=(ROOT/'assets'/name).read_bytes():
                raise ValueError('checked-in output differs: '+name)
            receipt['outputs'][name]=sha(raw)
    write_new(dst/'verification.json',json.dumps(receipt,indent=2,sort_keys=True).encode())
    return receipt


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory',type=Path)
    p.add_argument('--sculta',type=Path,default=os.getenv('SCULTA') or which('sculta') or
                   '/dp/sculta/target/release/sculta')
    opt=p.parse_args()
    exe=opt.sculta.resolve(strict=True)
    base=opt.directory.resolve()
    base.mkdir(parents=True,exist_ok=False)
    a,b=[clean_build(base/pass_name,exe) for pass_name in ['first','second']]
    if a!=b:raise ValueError('non-reproducible authoring')
    print(json.dumps(dict(passes=2,inputs=len(a['inputs']),outputs=a['outputs'])))
