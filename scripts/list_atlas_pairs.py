"""List the atlas parts whose triangles meet, by Blender's BVHTree. Shares no code with check_atlas_pairs.py.

blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/list_atlas_pairs.py -- ATLAS OUT.json

After a change of the atlas, run both. When their lists agree, put the digests and counts into test_atlas_pairs.py.
"""
import hashlib, json, struct, sys, time, zlib
from itertools import combinations
from mathutils.bvhtree import BVHTree
source, out = sys.argv[sys.argv.index('--')+1:]
raw = open(source, 'rb').read(); began = time.time()
assert raw[:8] == b'SCLANAT2'
n = struct.unpack('<I', raw[8:12])[0]; head = json.loads(zlib.decompress(raw[12:12+n])); parts = {}
for p in head['parts']:
    a = 12+n+p['offset']; d = zlib.decompress(raw[a:a+p['length']]); k = 12*p['vertices']
    v = [struct.unpack_from('<3i', d, 12*i) for i in range(p['vertices'])]
    f = [struct.unpack_from('<3H', d, k+6*i) for i in range(p['triangles'])]
    assert len(d) == k+6*len(f)
    # Whole micrometres below 2**24 are exact in the single precision that Blender keeps.
    assert max(abs(c) for q in v for c in q) < 1 << 24
    lo = [min(q[i] for q in v) for i in range(3)]; hi = [max(q[i] for q in v) for i in range(3)]
    parts[p['id']] = (BVHTree.FromPolygons(v, f, all_triangles=True, epsilon=0.), lo, hi)
names = []; tried = 0
for a, b in combinations(sorted(parts), 2):
    s, t = parts[a], parts[b]
    if any(s[1][i] > t[2][i] or t[1][i] > s[2][i] for i in range(3)): continue
    tried += 1
    if s[0].overlap(t[0]): names.append([a, b])
digest = hashlib.sha256(json.dumps(sorted(names), separators=(',', ':')).encode()).hexdigest()
with open(out, 'x') as f:
    json.dump(dict(atlas=hashlib.sha256(raw).hexdigest(), parts=len(parts), tried=tried, pairs=len(names), digest=digest, names=names), f)
print('BVH', source, len(parts), 'parts', len(names), 'pairs', digest, '%.0f s' % (time.time()-began))
