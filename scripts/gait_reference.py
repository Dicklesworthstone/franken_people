#!/usr/bin/env python3
"""Mean and spread of level walking over one gait cycle, from published curves of single people.

    python3 -I scripts/gait_reference.py CURVES FORCES WBDSinfo.csv OUT.json

CURVES holds the files WBDS*walkO[SCF]{ang,knt}.txt and FORCES the files WBDS*walkO*grf.txt of Fukuchi, Fukuchi and Duarte 2018
(https://doi.org/10.7717/peerj.4640, data https://doi.org/10.6084/m9.figshare.5722711, version 6).
Only walks over ground count. On the treadmill of the same study the pressure point of the two belts
differs by about 3 cm, so the moments of the left leg differ from those of the right in every group."""
import csv,json,re,sys
from pathlib import Path

import numpy as np

SPEEDS={"slow":"OS","comfortable":"OC","fast":"OF"}
# Name: file, column, sign, unit and what positive means. Each side has its own columns.
CURVES={
    "pelvis_list":("ang","PelvisAngleX",1,"deg","this side of the pelvis higher"),
    "pelvis_turn":("ang","PelvisAngleY",1,"deg","this side of the pelvis forward"),
    "thigh":("ang",("HipAngleZ","PelvisAngleZ"),1,"deg","knee in front of the hip, against the vertical"),
    "hip_adduction":("ang","HipAngleX",1,"deg","knee towards the middle"),
    "knee":("ang","KneeAngleZ",1,"deg","flexion"),
    "ankle":("ang","AnkleAngleZ",1,"deg","toes up"),
    "foot":("ang","FootAngleZ",1,"deg","toes up, against the ground"),
    "hip_moment":("knt","HipMomentZ",-1,"N m/kg","extensors"),
    "hip_side_moment":("knt","HipMomentX",1,"N m/kg","abductors"),
    "knee_moment":("knt","KneeMomentZ",1,"N m/kg","extensors"),
    "ankle_moment":("knt","AnkleMomentZ",1,"N m/kg","plantar flexors"),
    "force_forward":("knt","GRFX",1,"N/kg","the ground pushes forward"),
    "force_up":("knt","GRFY",1,"N/kg","the ground pushes up"),
    "force_inward":("knt","GRFZ",1,"N/kg","the ground pushes towards the middle"),
}
EVERY=2
# Samples of the force plates in a second, as the paper gives them.
RATE=300.


def need(ok,text):
    if not ok:
        sys.exit(f"gait_reference.py: {text}")


def table(path):
    rows=list(csv.reader(path.read_text(encoding="utf-8").splitlines(),delimiter="\t"))
    data=np.array([[float(x) if x.strip() else np.nan for x in r] for r in rows[1:]])
    need(data.shape==(101,len(rows[0])),f"{path.name} has the shape {data.shape}")
    return dict(zip(rows[0],data.T))


def strides(folder,info):
    """Stride time, speed and height of each trial in which one foot lands on two plates."""
    out={}
    for r in csv.DictReader(info.read_text(encoding="utf-8").splitlines()):
        m=re.fullmatch(r"WBDS(\d+)walkO\d+([SCF])\.c3d",r["FileName"])
        if not m or r["GaitSpeed(m/s)"] in ("","--"):
            continue
        path=folder/r["FileName"].replace(".c3d","grf.txt")
        need(path.exists(),f"{path.name} is missing")
        rows=list(csv.reader(path.read_text(encoding="utf-8").splitlines(),delimiter="\t"))
        data=np.array([[float(x) if x.strip() else 0. for x in row] for row in rows[1:]])
        for foot in ("FP_RightFoot","FP_LeftFoot"):
            lands=[]
            for spot in re.findall(r"FP([\d_]+)",r[foot]):
                # A foot on the seam of two plates pushes both.
                push=sum(np.nan_to_num(data[:,rows[0].index(f"Fy{p}")]) for p in spot.split("_"))
                on=np.flatnonzero(push>20)
                if len(on) and on[0]>0:
                    lands.append(on[0]/RATE)
            if len(lands)==2 and .6<abs(lands[1]-lands[0])<2.5:
                out.setdefault((int(m[1]),"O"+m[2]),[]).append(
                    (abs(lands[1]-lands[0]),float(r["GaitSpeed(m/s)"]),float(r["Height"])/100))
    return out


def main():
    need(len(sys.argv)==5,"give CURVES, FORCES, WBDSinfo.csv and OUT.json")
    folder,forces,info,out=map(Path,sys.argv[1:])
    steps=strides(forces,info)
    trials,people={},{}
    for r in csv.DictReader(info.read_text(encoding="utf-8").splitlines()):
        m=re.fullmatch(r"WBDS(\d+)walkO\d+([SCF])\.c3d",r["FileName"])
        if m and r["GaitSpeed(m/s)"] not in ("","--"):
            trials.setdefault((int(m[1]),"O"+m[2]),[]).append(float(r["GaitSpeed(m/s)"]))
            people[int(m[1])]={k:float(r[k]) for k in ("Age","Height","Mass","LegLength")}
    result={"source":"https://doi.org/10.7717/peerj.4640","data":"https://doi.org/10.6084/m9.figshare.5722711",
            "surface":"over ground, barefoot","percent":list(range(0,101,EVERY)),
            "curves":{k:{"unit":v[3],"positive":v[4]} for k,v in CURVES.items()},"speeds":{}}
    for name,code in SPEEDS.items():
        files={int(re.match(r"WBDS(\d+)",p.name)[1]):p for p in folder.rglob(f"WBDS*walk{code}ang.txt")}
        rows,who={k:[] for k in CURVES},[]
        for i,path in sorted(files.items()):
            other=path.with_name(path.name.replace("ang.","knt."))
            if not other.exists() or (i,code) not in trials:
                continue
            both={"ang":table(path),"knt":table(other)}
            one={}
            for k,(kind,column,sign,_,_) in CURVES.items():
                a,*less=(column,) if isinstance(column,str) else column
                # One curve for each person: the mean of both legs.
                one[k]=sign*np.mean([both[kind][s+a]-sum(both[kind][s+b] for b in less) for s in "LR"],0)
            if all(np.isfinite(v).all() for v in one.values()):
                who.append(i)
                for k,v in one.items():
                    rows[k].append(v[::EVERY])
        need(len(who)>=30,f"{name}: {len(who)} people with complete curves")
        speed=np.array([np.mean(trials[i,code]) for i in who])
        leg=np.array([people[i]["LegLength"] for i in who])
        # One row for each person: step in body heights, and steps a minute.
        walked=np.array([np.mean([(t*v/2/h,120/t) for t,v,h in x],0) for (_,c),x in steps.items() if c==code])
        need(len(walked)>=30,f"{name}: {len(walked)} people with a whole stride")
        both=lambda x:[round(float(x.mean()),4),round(float(x.std(ddof=1)),4)]
        result["speeds"][name]={
            "steps":{"people":len(walked),"step_per_height":both(walked[:,0]),"steps_per_min":both(walked[:,1])},
            "people":len(who),"speed_m_s":[round(float(speed.mean()),3),round(float(speed.std(ddof=1)),3)],
            "leg_m":round(float(leg.mean()),3),"mass_kg":round(float(np.mean([people[i]["Mass"] for i in who])),1),
            "froude":round(float(np.mean(speed**2/9.80665/leg)),3),
            "mean":{k:[round(float(x),3) for x in np.mean(v,0)] for k,v in rows.items()},
            "sd":{k:[round(float(x),3) for x in np.std(v,0,ddof=1)] for k,v in rows.items()}}
    out.write_text(json.dumps(result,separators=(",",":"))+"\n",encoding="utf-8")
    for name,s in result["speeds"].items():
        print(name,s["people"],"people",s["speed_m_s"],"m/s, Froude",s["froude"],s["steps"])


main()
