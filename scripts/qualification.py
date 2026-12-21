"""Export a comparable matrix of neutral subjects, poses, motion and anatomy."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from time import perf_counter


def matrix(binary, destination, poses):
    destination.mkdir(parents=True,exist_ok=False)
    binary=binary.resolve(strict=True)
    print(f'people {sha256(binary.read_bytes()).hexdigest()}')
    def run(file,*args):
        begin=perf_counter()
        job=subprocess.run([binary,*args,'--json','-o',file],cwd=destination,text=True,capture_output=True)
        with (destination/(file+'.log')).open('x') as stream:
            json.dump(dict(command=args,output=file,seconds=perf_counter()-begin,
                      exit=job.returncode,stdout=job.stdout,stderr=job.stderr),stream)
        if job.returncode:
            raise RuntimeError(f'{file} {job.stderr[:500]}')
        data=json.loads(job.stdout)
        if not data['ok'] or sha256((destination/file).read_bytes()).hexdigest()!=data['data']['artifact']['sha256']:
            raise ValueError(file+' checksum')
        print(file,round(perf_counter()-begin,3),flush=True)
    for who in ('adult','woman','boy','child'):
        run(who+'.glb','animate','--example',who,'--motion','squat','--fps','24')
        for pose in poses:
            run(f'{who}-{pose}.obj','pose','--example',who,'--preset',pose)
    run('overlay.glb','anatomy','--example','adult','--layer','all','--overlay','--motion','squat')
    run('knee.glb','anatomy','--example','adult','--search','knee')


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('binary',type=Path)
    p.add_argument('destination',type=Path)
    p.add_argument('--poses',nargs='+',default=['stand','a-pose','squat','plie','t-pose'])
    args=p.parse_args()
    matrix(args.binary,args.destination,args.poses)
