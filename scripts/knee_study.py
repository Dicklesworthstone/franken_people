"""Cut a labelled Sculta study from the original knee constructions."""
import argparse
import json
from pathlib import Path
import sys

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'tools'))
from build_atlas import Catalog
from sculpt.engine import Studio
from sculpt.lower import lower


def study(studio,side):
    cat=Catalog()
    lower(cat)
    cuts=('FEMUR','TIBIA','FIBULA','RECTUS_FEMORIS','VASTUS_LATERALIS','VASTUS_MEDIALIS',
          'VASTUS_INTERMEDIUS','BICEPS_FEMORIS_LONG_HEAD','SEMITENDINOSUS',
          'GASTROCNEMIUS_MEDIAL_HEAD','GASTROCNEMIUS_LATERAL_HEAD')
    keys=set(cat.groups['KNEE']['members'])|{k+'_'+side for k in cuts}
    pieces={}
    for uid in sorted(keys):
        if not uid.endswith('_'+side):continue
        part=cat.parts[uid]
        key=part['concept']
        expr=cat.expr[uid]
        if key in cuts:
            op='lower' if key in ('TIBIA','FIBULA') or key.startswith('GASTROCNEMIUS') else 'upper'
            expr=f'{op}({expr})'
        pieces[uid]=part['layer']+'('+expr+')'
    result=studio.run('joint',pieces,(ROOT/'studies/knee.sculta').read_text())
    for key,part in result.items():
        if any(not 385.16<=p[2]<=616.18 for p in part.points):
            raise ValueError(key+' outside study planes')
    with (studio.path/'joint.json').open('x') as log:
        json.dump(studio.receipt(),log,sort_keys=True,indent=2)
    print(side,len(result),'parts',studio.log['joint']['obj'])


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory',type=Path)
    p.add_argument('--side',choices=('L','R'),default='L')
    p.add_argument('--sculta',type=Path)
    a=p.parse_args()
    study(Studio(a.directory,a.sculta),a.side)
