"""Reconstruct native pose exports, compare to FK and save front and side frames.

python3 -B scripts/check_stances.py path/to/people new-directory
Requires NumPy. Capture uses the same local WebGPU setup as studio.mjs.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess

import numpy as np
from check_motion_surface import Export


def verify(exe, folder, capture):
    folder.mkdir(parents=True, exist_ok=False)
    report = {"binary": sha256(exe.read_bytes()).hexdigest(), "units": "m", "poses": []}
    assets = Path(__file__).resolve().parents[1]/"assets"
    basis = sha256((assets/"body.fpsolid").read_bytes()).hexdigest()

    def run(*args, cli=True):
        proc = subprocess.run(args, capture_output=True, text=True, cwd=folder, timeout=120,
                              stdin=subprocess.DEVNULL)
        with (folder/"events.jsonl").open("a") as out:
            out.write(json.dumps(dict(argv=list(map(str,args)),exit=proc.returncode,
                                       stderr=proc.stderr,stdout=proc.stdout))+"\n")
        proc.check_returncode()
        if cli:
            data = json.loads(proc.stdout)
            assert data["ok"] and not proc.stderr
            return data["data"]

    def points(data):
        assert data["basis_sha256"]==basis and data["units"]=="m"
        xyz = np.asarray([joint["head_m"] for joint in data["landmarks"]])
        assert xyz.shape==(107,3)
        return xyz[:,[0,2,1]]*[1.,1.,-1.]

    def error(delta):
        return float(np.linalg.norm(delta,axis=-1).max())

    for profile in ["adult","woman","child","boy"]:
        common = ["--example",profile,"--json"]
        bind = run(exe,"joints",*common,"--bind")
        rest = points(bind)
        for pose in ["stand","seated","reach"]:
            key = profile+"-"+pose
            filename = key+".glb"
            args = [*common,"--preset",pose]
            request = run(exe,"pose",*args,"--full-weights","-o",filename)
            joints = run(exe,"joints",*args)
            expected = points(joints)
            assert bind["id"]==joints["id"]==request["person"]["id"]
            glb = Export(folder/filename)
            assert glb.groups==3 and len(glb.times)==1
            assert glb.doc["asset"]["extras"]["id"]==bind["id"]
            assert glb.doc["asset"]["extras"]["shapeBasis"]==basis
            assert sha256(glb.blob).hexdigest()==request["artifact"]["sha256"]
            surface,heads = glb.skin(0,0.)
            drift = error(heads-expected)
            identity = error(glb.binds[:,:3,3]+rest)
            linear = glb.binds[:,:3,:3]
            assert np.array_equal(linear,np.broadcast_to(np.eye(3),linear.shape))
            edges = [(u,v) for u,v in enumerate(glb.parents) if v is not None]
            u,v = zip(*edges,strict=True)
            def spans(q):
                return np.linalg.norm(q[list(u)]-q[list(v)],axis=1)
            length_error = float(np.max(abs(spans(heads)-spans(rest))))
            row = dict(subject=profile,pose=pose,person=bind["id"],basis=basis,
                       joints=len(heads),edges=len(edges),max_head_error_m=drift,
                       max_inverse_bind_error_m=identity,max_segment_error_m=length_error,
                       max_joint_motion_m=error(heads-rest),min_height_m=float(surface[:,1].min()),
                       max_height_m=float(surface[:,1].max()),sha256=request["artifact"]["sha256"],
                       joint_delta_m_y_up=(heads-rest).tolist())
            assert np.isfinite(surface).all() and max(drift,identity,length_error)<2e-6
            if capture:
                run("node",Path(__file__).with_name("studio.mjs").resolve(),filename,
                    "--capture",key,"--shots","body,body:90","--height","760","--width","600",
                    "--staging","none","--light","overcast",cli=False)
                frames = json.loads((folder/key/"capture.json").read_text())
                assert len(frames["shots"])==2 and all(
                    s["result"]["rust"]["initialized"] and not s["result"]["errors"]
                    and s["result"]["requested"]["name"]=="studio"
                    and not s["result"]["executed"]["missing"]
                    for s in frames["shots"])
                row["frames"] = [key+"/"+s["file"] for s in frames["shots"]]
            report["poses"].append(row)
            print(key,row["min_height_m"],drift,identity,length_error,flush=True)
    with (folder/"checks.json").open("x") as f:
        json.dump(report,f,allow_nan=False,indent=2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("people",type=Path)
    parser.add_argument("directory",type=Path)
    parser.add_argument("--no-capture",action="store_true")
    opts=parser.parse_args()
    verify(opts.people.resolve(strict=True),opts.directory.resolve(),not opts.no_capture)
