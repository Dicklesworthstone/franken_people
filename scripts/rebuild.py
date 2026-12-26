"""Replay all authoring jobs twice with only the named recipes in fresh directories."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from hmac import compare_digest
import argparse
import json
import os
import re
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


def read_receipt(path):
    raw = path.read_bytes()
    try:
        result = json.loads(raw)
    except ValueError as exc:
        raise ValueError(f'invalid receipt {path}: {exc}') from exc
    if not isinstance(result, dict) or not isinstance(result.get('jobs'), dict):
        raise ValueError(f'invalid job inventory in {path}')
    for job, files in result['jobs'].items():
        if (not re.fullmatch('[a-zA-Z][a-zA-Z0-9_]*', job) or not isinstance(files, dict)
                or not isinstance(files.get('parts'), dict)
                or not all(isinstance(files.get(k), str) for k in ('source', 'obj'))):
            raise ValueError(f'invalid job {job!r} in {path}')
    return raw, result


def compare_outputs(folder, stem, outputs):
    """Reject corrupt builds immediately and inventory differences from the reference."""
    name = stem + '.json'
    raw, result = read_receipt(folder / name)
    reference, expected = read_receipt(ROOT / 'assets' / name)
    jobs, targets = result['jobs'], expected['jobs']
    changes, part_counts = [], {}

    for job in sorted(jobs.keys() | targets.keys()):
        actual, wanted = jobs.get(job, {}), targets.get(job, {})
        for ext, field in (('sculta', 'source'), ('obj', 'obj')):
            filename = job + '.' + ext
            found = actual.get(field)
            if job in jobs and sha((folder / filename).read_bytes()) != found:
                raise ValueError('source or assembly mismatch: ' + filename)
            before = wanted.get(field)
            if found != before:
                changes.append(dict(file=filename, expected=before, actual=found))
        if job in jobs and job in targets and actual['parts'] != wanted['parts']:
            old, new = wanted['parts'], actual['parts']
            part_counts[job] = {
                key: dict(expected=old.get(key), actual=new.get(key))
                for key in sorted(old.keys() | new.keys()) if old.get(key) != new.get(key)
            }

    binary = stem + '.fpsolid'
    packed = (folder / binary).read_bytes()
    outputs[name], outputs[binary] = sha(raw), sha(packed)
    if outputs[binary] != result.get('sha256'):
        raise ValueError('receipt and packed geometry disagree for ' + binary)
    for filename, data, original in ((name, raw, reference),
                                     (binary, packed, (ROOT / 'assets' / binary).read_bytes())):
        if data != original:
            change = dict(file='assets/' + filename, expected=sha(original), actual=outputs[filename])
            if filename == name and part_counts:
                change['part_counts'] = part_counts
            changes.append(change)
    return changes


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
        changes = compare_outputs(dst/stem, stem, receipt['outputs'])
        if changes:
            events[stem]['differences'] = changes
    mismatches = [
        f"{TARGETS[stem]} {row['file']}" for stem, event in events.items()
        for row in event.get('differences', ())
    ]
    if mismatches:
        raise ValueError('checked-in output differs: ' + ', '.join(mismatches))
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
