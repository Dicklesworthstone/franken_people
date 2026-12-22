"""Check, from the exported files alone, that skin is painted at an even scale and shows no cuts.

python3 scripts/check_sheet.py PERSON.glb [PERSON.glb ...]
Requires NumPy and Pillow. Prints one JSON line per painted part and a summary.

A sheet holds the skin in flat pieces. Inside a piece the texels per millimetre may vary by 25 percent
of their mean. Where two pieces meet, both must show the same colour within one of 256 levels. Hairs, moles
and stubble are finer than a texel and each piece samples them in its own places, so a few points may differ.
"""
import argparse
import io
import json
from pathlib import Path

import numpy as np
from PIL import Image

from check_person import Fault,need,read

SPREAD=.25
LEVEL=1.
# The least share of points along the cuts that agree within LEVEL.
AGREE=.9


def images(path):
    """Colour image of each painted part, as numbers from 0 to 255."""
    data=path.read_bytes()
    length=int.from_bytes(data[12:16],"little")
    doc=json.loads(data[20:20+length])
    out={}
    for mesh in doc["meshes"]:
        part,=mesh["primitives"]
        if "TEXCOORD_1" not in part["attributes"]:
            continue
        paint=doc["materials"][part["material"]]["pbrMetallicRoughness"]["baseColorTexture"]
        need(paint.get("texCoord")==1,"the colour does not lie on the sheet")
        view=doc["bufferViews"][doc["images"][doc["textures"][paint["index"]]["source"]]["bufferView"]]
        at=28+length+view.get("byteOffset",0)
        out[mesh["name"]]=np.asarray(Image.open(io.BytesIO(data[at:at+view["byteLength"]])).convert("RGB"),np.float32)
    return out


def pieces(faces,count):
    """Number the pieces that hang together, by handing the lowest number along the edges."""
    label=np.arange(count)
    while True:
        low=label[faces].min(1)
        new=label.copy()
        np.minimum.at(new,faces.ravel(),np.repeat(low,3))
        new=new[new]
        if (new==label).all():
            return np.unique(label[faces[:,0]],return_inverse=True)[1]
        label=new


def look(image,uv):
    """Read an image between its texels, as a renderer does."""
    edge=len(image)
    at=uv*edge-.5
    low=np.floor(at).astype(int)
    x,y=(at-low).T[:,:,None]
    cell=lambda i,j:image[np.clip(low[:,1]+j,0,edge-1),np.clip(low[:,0]+i,0,edge-1)]
    return (cell(0,0)*(1-x)+cell(1,0)*x)*(1-y)+(cell(0,1)*(1-x)+cell(1,1)*x)*y


def check(mesh,image,uv):
    place,faces=mesh["POSITION"].astype(float)*1000,mesh["faces"]
    a,b,c=place[faces].transpose(1,0,2)
    skin=np.linalg.norm(np.cross(b-a,c-a),axis=1)/2
    a,b,c=(uv[faces]*len(image)).transpose(1,0,2)
    b,c=b-a,c-a
    paint=np.abs(b[:,0]*c[:,1]-b[:,1]*c[:,0])/2
    # Slivers carry no skin and their size is mostly rounding.
    whole=skin>1e-6
    piece=pieces(faces,len(place))[whole]
    skin,scale=skin[whole],np.sqrt(paint[whole]/skin[whole])
    total=np.bincount(piece,skin)
    mean=np.bincount(piece,skin*scale)/total
    spread=np.sqrt(np.bincount(piece,skin*(scale-mean[piece])**2)/total)/mean
    # Points at one place that lie apart on the sheet.
    _,same=np.unique(mesh["POSITION"],axis=0,return_inverse=True)
    order=np.argsort(same.ravel(),kind="stable")
    twin=same.ravel()[order]
    twin=np.flatnonzero(twin[1:]==twin[:-1])
    one,two=order[twin],order[twin+1]
    cut=np.abs(uv[one]-uv[two]).max(1)>1e-6
    step=np.abs(look(image,uv[one[cut]])-look(image,uv[two[cut]])).max(1)
    need(len(step)>100,f"only {len(step)} points along the cuts")
    result={"pieces":len(total),"texels_per_mm":[round(float(v),2) for v in np.percentile(mean,[0,50,100])],
            "largest_spread":round(float(spread[total>100].max()),3),"cut_points":len(step),
            "agree":round(float((step<=LEVEL).mean()),4),"mean_levels":round(float(step.mean()),3),
            "worst_levels":round(float(step.max()),1)}
    need(result["largest_spread"]<SPREAD,f"texel size varies too much: {result}")
    need(result["agree"]>=AGREE,f"the cuts show: {result}")
    return result


def faults(mesh,image,uv):
    """Move the paint in known ways. Each must be refused."""
    piece=pieces(mesh["faces"],len(uv))
    own=np.zeros(len(uv),int)
    own[mesh["faces"]]=piece[:,None]
    yield "every second piece 8 texels aside",uv+np.where(own%2,8/len(image),0)[:,None]
    # The largest piece is drawn out lengthwise, more and more towards its far end.
    big=own==np.bincount(piece).argmax()
    along=uv[big,1]-uv[big,1].min()
    long=along.max()
    stretched=uv.copy()
    stretched[big,1]+=long*np.expm1(6*along/long)
    yield "a piece stretched to one side",stretched


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("people",type=Path,nargs="+")
    parts=0
    for path in parser.parse_args().people:
        _,meshes,digest=read(path)
        for name,image in images(path).items():
            mesh=meshes[name]
            uv=mesh["TEXCOORD_1"].astype(float)
            result=check(mesh,image,uv)
            refused=0
            for fault,bad in faults(mesh,image,uv):
                try:
                    check(mesh,image,bad)
                except Fault:
                    refused+=1
                else:
                    raise SystemExit(f"{path.name}, {name}: accepted {fault}")
            print(json.dumps({"person":path.name,"part":name,"image":len(image),**result,
                              "faults_refused":refused,"sha256":digest}),flush=True)
            parts+=1
    print(json.dumps({"ok":True,"parts":parts,"limit_spread":SPREAD,"limit_levels":LEVEL,"least_agree":AGREE}))


if __name__=="__main__":
    try:
        main()
    except Fault as fault:
        raise SystemExit(f"failed: {fault}")
