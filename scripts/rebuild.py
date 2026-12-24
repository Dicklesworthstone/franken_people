"""Replay all authoring jobs twice with only the named recipes in fresh directories."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from hmac import compare_digest
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter

if __package__:
    from . import sculta_build
else:
    sys.path.insert(0,str(Path(__file__).resolve().parent))
    import sculta_build

ROOT=Path(__file__).resolve().parents[1]
RECIPES=['build_basis.py','build_atlas.py','build_portrait.py','sculpt/sections.json','sculpt/forms.py']+[
    'sculpt/'+k+'.py' for k in ('engine','join','trunk','face','extremities','skeleton',
                                'lower','pelvis','axial','solids','cranial','ocular','auricle','temple','planes','nasal','oral','dentition',
                                'upper','palm','spine','skull','viscera')]
TARGETS={'body':'build_basis.py','anatomy':'build_atlas.py','portrait':'build_portrait.py'}


def write_new(path,data):
    path.parent.mkdir(exist_ok=True,parents=True)
    with path.open('xb') as f:f.write(data)


def sha(blob):
    return sha256(blob).hexdigest()


def clean_build(dst,exe,events,receipt):
    dst.mkdir(parents=True,exist_ok=False)
    src=dst/'recipes'
    receipt.update(inputs={},outputs={},executable_sha256=sha(exe.read_bytes()))
    for name in RECIPES:
        data=(ROOT/'tools'/name).read_bytes()
        receipt['inputs'][name]=sha(data)
        write_new(src/name,data)
    env={'HOME':str(dst),'LC_ALL':'C','PATH':'/usr/bin:/bin','PYTHONHASHSEED':'0'}
    for stem,driver in TARGETS.items():
        command=[sys.executable,'-B','-S',str(src/driver),str(dst/stem),'--sculta',str(exe)]
        begin=perf_counter()
        event=subprocess.run(command,cwd=src,env=env,capture_output=True,timeout=900)
        events[stem]=dict(command=command,seconds=perf_counter()-begin,exit=event.returncode)
        write_new(dst/(stem+'.log'),event.stdout+event.stderr)
        if event.returncode:
            raise RuntimeError(f"{driver} failed, see {dst}/{stem}.log\n"
                               +event.stderr.decode(errors='replace')[-900:])
        result=json.loads((dst/stem/(stem+'.json')).read_text())
        expected=json.loads((ROOT/'assets'/(stem+'.json')).read_bytes())
        for job,files in result['jobs'].items():
            for ext,k in (('sculta','source'),('obj','obj')):
                if sha((dst/stem/(job+'.'+ext)).read_bytes())!=files[k]:
                    raise ValueError('source or assembly mismatch: '+job)
                if expected['jobs'].get(job,{}).get(k)!=files[k]:
                    raise ValueError(f'{driver} {job}.{ext} differs from assets/{stem}.json')
        for ext in ('json','fpsolid'):
            name=stem+'.'+ext
            raw=(dst/stem/name).read_bytes()
            receipt['outputs'][name]=sha(raw)
            if ext=='fpsolid' and sha(raw)!=result['sha256']:
                raise ValueError('receipt and packed geometry disagree for '+name)
            if raw!=(ROOT/'assets'/name).read_bytes():
                raise ValueError('checked-in output differs: assets/'+name)
    write_new(dst/'verification.json',json.dumps(receipt,indent=2,sort_keys=True).encode())


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory',type=Path)
    which=p.add_mutually_exclusive_group()
    which.add_argument('--sculta',type=Path,help='use a binary with its sculta-build.json receipt')
    which.add_argument('--sculta-source',type=Path,help='build from this checkout (default ../sculta)')
    p.add_argument('--compiler-cache',type=Path,help='reuse builds by revision and Rust host')
    p.add_argument('--sculta-revision',default=sculta_build.PIN)
    p.add_argument('--allow-unpinned',action='store_true',help='comparison only')
    opt=p.parse_args()
    base=opt.directory.resolve()
    base.mkdir(parents=True,exist_ok=False)
    summary=dict(command=sys.argv,passes={},exit=1)
    start=perf_counter()
    try:
        rev=subprocess.run(['git','-C',ROOT,'rev-parse','HEAD'],capture_output=True,text=True,timeout=60)
        summary['commit']=rev.stdout.strip() or None
        if rev.returncode==0:
            edits=subprocess.check_output(['git','-C',ROOT,'diff','--name-only','HEAD','--',
                                           'tools','assets'],text=True,timeout=60).splitlines()
            summary['changed_inputs']=edits
        binary=opt.sculta or (not opt.sculta_source and os.getenv('SCULTA'))
        if binary:
            compiler=sculta_build.check(binary,opt.sculta_revision,opt.allow_unpinned)
        else:
            compiler=sculta_build.build(opt.sculta_source or ROOT.parent/'sculta',
                                        opt.compiler_cache or base.parent/'sculta-builds',
                                        opt.sculta_revision,opt.allow_unpinned)
        summary['compiler']=compiler
        print('Sculta',compiler.get('revision','unverified'),compiler['executable_sha256'],
              'pinned' if compiler['pinned'] else 'comparison only',flush=True)
        def replay(name):
            report=dict(jobs={},receipt={},exit=1)
            try:
                clean_build(base/name,Path(compiler['executable']),report['jobs'],report['receipt'])
                if not compare_digest(report['receipt']['executable_sha256'],compiler['executable_sha256']):
                    raise ValueError('Sculta executable changed before replay')
                report['exit']=0
                print('ok',name,len(report['receipt']['outputs']),'outputs match',flush=True)
            except (OSError,ValueError,KeyError,RuntimeError,subprocess.SubprocessError) as exc:
                report['error']=str(exc)
                print('FAIL',name,exc,file=sys.stderr,flush=True)
            return report

        names=('first','second')
        with ThreadPoolExecutor(max_workers=2) as pool:
            summary['passes']=dict(zip(names,pool.map(replay,names),strict=True))
        a,b=summary['passes'].values()
        if a['exit'] or b['exit']:
            raise ValueError('replay failed. Changed files: '+', '.join(summary.get('changed_inputs',[])))
        if a['receipt']!=b['receipt']:
            raise ValueError('non-reproducible authoring')
        if not compare_digest(sculta_build.digest(Path(compiler['executable'])),compiler['executable_sha256']):
            raise ValueError('Sculta executable changed during replay')
        summary['exit']=0
    except (OSError,ValueError,KeyError,RuntimeError,subprocess.SubprocessError) as exc:
        summary['error']=str(exc)
        print('FAIL',exc,file=sys.stderr)
    finally:
        summary['seconds']=perf_counter()-start
        write_new(base/'summary.json',json.dumps(summary,indent=2,sort_keys=True).encode())
    return summary['exit']


if __name__=='__main__':
    sys.exit(main())
