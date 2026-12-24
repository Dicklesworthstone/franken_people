"""Lungs, airway and diaphragm, authored from anatomical rules on the skeleton drawn before them.

Millimetres, heights from the soles, +x left, -y front. Each lung fills its pleural cavity at quiet end-expiration:
  - costal surface: the inner surface of the thoracic wall (ribs, costal cartilages, sternum, collarbones, vertebrae,
    discs) less MARGIN, along rays from the cavity's centre, against the nearest wall within one ring spacing above
    or below, so the surface between two rings cannot meet the edge of a rib;
  - mediastinal surface: a midline septum, then cut by the heart, great vessels, airway and oesophagus, each grown by
    the pleura and fat around it (these organs are cutters here, not parts);
  - apex: the cervical pleura rises to the neck of the first rib on a quarter ellipse above the first rib's front end;
  - base: two diaphragmatic domes, the right reaching the front end of the 5th rib and the left one intercostal space
    lower, falling to the lower border of the lung: 6th rib in front, 8th on the midaxillary line, 10th behind on
    the scapular line, with a central tendon between them under the heart.
The diaphragm is a native sheet DIA_T thick under that surface, running down the wall at most DESCENT towards the
costal margin; its crura and hiatuses are not drawn yet."""
from bisect import bisect_left, bisect_right
from math import asin, atan2, ceil, cos, degrees, exp, floor, hypot, log, pi, radians, sin, sqrt
from .engine import loft, number

MARGIN = 3.0       # parietal pleura, endothoracic fascia and the innermost intercostal muscle
SEPTUM = 6.0       # half width of the mediastinal septum where nothing else separates the lungs
LAYER = 3.0        # pleura and fat around a mediastinal organ
DIA_T = 4.0        # diaphragm thickness
GAP = 2.0          # between the lung base and the diaphragm
P_DOME = 2.5       # dome profile: flat crown, steep towards the recesses
DESCENT = 45.0     # the diaphragm rim's drop below the dome edge
STERNAL = 46       # carried like the sternum
TAU = 2 * pi
N = 48
ANG = [TAU * k / N for k in range(N)]
WALL = ('RIB_', 'CARTILAGE_', 'STERNUM', 'CLAVICLE')


class Wall:
    """Points of the thoracic wall sorted by height, and distances to it along evenly spaced rays."""

    def __init__(self, points):
        self.pts = sorted(points, key=lambda p: p[2])
        self.zs = [p[2] for p in self.pts]

    def band(self, z, half):
        return self.pts[bisect_left(self.zs, z - half):bisect_right(self.zs, z + half)]

    def radii(self, c, z, n, half=30.0, reach=0.0):
        """For each of n rays from c (angle 2 pi k / n), the inner wall at height z: the nearest points within 4
        degrees, interpolated between the nearest wall above and below in 3 mm bins. With reach, the nearest wall
        anywhere within that height of z, so that rings reach apart cannot pass a rib between them. None where no
        wall lies."""
        step, wedge = TAU / n, radians(4)
        best = [{} for _ in range(n)]
        cx, cy = c
        for x, y, pz in self.band(z, half):
            dx, dy = x - cx, y - cy
            d = hypot(dx, dy)
            if d <= 3:
                continue
            a = atan2(dy, dx) % TAU
            k0 = int(a / step)
            zb = floor((pz - z) / 3)
            for j in (k0 % n, (k0 + 1) % n):
                if abs((a - step * j + pi) % TAU - pi) < wedge and d < best[j].get(zb, 1e18):
                    best[j][zb] = d
        out = []
        near = range(floor(-reach / 3), floor(reach / 3) + 1) if reach else ()
        for b in best:
            above, below = [k for k in b if k >= 0], [k for k in b if k < 0]
            if above and below:
                ka, kb = min(above), max(below)
                za, zb_ = (ka + .5) * 3, (kb + .5) * 3
                v = b[kb] + (b[ka] - b[kb]) * (0 - zb_) / (za - zb_)
            elif above or below:
                v = b[min(above)] if above else b[max(below)]
            else:
                out.append(None)
                continue
            out.append(min([v] + [b[k] for k in near if k in b]))
        return out


def bend(w_in, w_out, z_top, z_low, t):
    """The rim's profile at t from 0 to 1, by arc length, leaving (w_in, z_top) level. When the drop is no more than
    the run, one arc to (w_out, z_low), of radius (run^2 + drop^2) / 2 drop, never less than the run. Otherwise a
    quarter circle as wide as the run, then straight down. A parabola through the same ends folds when the drop
    is many times the run."""
    run, drop = max(w_out - w_in, 0.), max(z_top - z_low, 0.)
    if drop < 1e-6:
        return w_in + t * run, z_top
    if run >= drop:
        R = (run * run + drop * drop) / (2 * drop)
        q = t * atan2(run, R - drop)
        return w_in + R * sin(q), z_top - R * (1 - cos(q))
    arc = run * pi / 2
    s = t * (arc + drop - run)
    if s <= arc and run > 0:
        q = s / run
        return w_in + run * sin(q), z_top - run * (1 - cos(q))
    return w_in + run, z_top - run - (s - arc)


def circular_mean(values, width):
    n, h = len(values), width // 2
    return [sum(values[(i + k) % n] for k in range(-h, h + 1)) / width for i in range(n)]


def smooth_radii(r):
    """One pass of [1/4, 1/2, 1/4] round each ring, then between neighbouring rings."""
    r = [[.25 * row[k - 1] + .5 * row[k] + .25 * row[(k + 1) % len(row)] for k in range(len(row))] for row in r]
    return [r[0]] + [[.25 * a + .5 * b + .25 * c for a, b, c in zip(r[i - 1], r[i], r[i + 1])]
                     for i in range(1, len(r) - 1)] + [r[-1]]


def ring(c, r):
    return [(c[0] + rr * cos(q), c[1] + rr * sin(q)) for rr, q in zip(r, ANG)]


def cap(c, r, k):
    rad = k * sum(r) / len(r)
    return [(c[0] + rad * cos(q), c[1] + rad * sin(q)) for q in ANG]


def fill_round(r, ok):
    """Radii of rays that met no wall, interpolated round the ring between the nearest rays that did."""
    known = [k for k in range(N) if ok[k]]
    if not known or len(known) == N:
        return r
    out = list(r)
    for k in range(N):
        if ok[k]:
            continue
        lo = max((j for j in known if j < k), default=known[-1] - N)
        hi = min((j for j in known if j > k), default=known[0] + N)
        t = (k - lo) / (hi - lo)
        out[k] = r[lo % N] + (r[hi % N] - r[lo % N]) * t
    return out


def tube(path, r):
    """A round tube along a smooth curve through the given control points."""
    pts = '[' + ','.join('(' + ','.join(number(c) for c in p) + ')' for p in path) + ']'
    curve = f'nurbs({pts},degree={min(3, len(path) - 1)},segs={8 * len(path)})' if len(path) > 2 else pts
    return f'tube({curve},r={number(r)},segs=32)'


def ellipsoid(a, b, radii):
    """Semi-axis radii[2] along a to b, centred between them."""
    d = [q - p for p, q in zip(a, b)]
    beta = degrees(atan2(hypot(d[0], d[1]), d[2]))
    az = degrees(atan2(d[1], d[0]))
    m = [(p + q) / 2 for p, q in zip(a, b)]
    return (f'sphere(1,segs=48,rings=24) | scale({number(radii[0])},{number(radii[1])},{number(radii[2])})'
            f' | rot(0,{number(beta)},0) | rot(0,0,{number(az)}) | move({number(m[0])},{number(m[1])},{number(m[2])})')


# Mediastinal organs on this skeleton's vertebral and sternal levels: carina at the sternal angle (T4/T5), aortic
# arch behind the manubrium, descending aorta left of the vertebral bodies to the aortic hiatus at T12, oesophagus
# on the vertebral bodies to its hiatus at T10.
CARINA = (0., 5., 1415.)
TRACHEA = ([(0, -20, 1560), (0, -9, 1500), (0, 1, 1450), CARINA], 9.)
BRONCHI = {'R': ([CARINA, (-28, 9, 1406), (-52, 14, 1396)], 7.), 'L': ([CARINA, (25, 10, 1404), (52, 18, 1386)], 6.5)}
VESSELS = [
    ([(5, -25, 1352), (-3, -33, 1395), (0, -22, 1432), (12, 0, 1444), (24, 24, 1428), (23, 32, 1390), (18, 31, 1320),
      (10, 26, 1260), (4, 20, 1212)], 13.),                                       # aorta
    ([(-30, -26, 1465), (-29, -20, 1420), (-27, -14, 1372)], 10.),                  # superior vena cava
    ([(18, -46, 1356), (17, -26, 1384), (14, -8, 1398)], 12.),                      # pulmonary trunk
    ([(14, -8, 1398), (35, 2, 1402), (52, 10, 1394)], 10.),                         # left pulmonary artery
    ([(14, -8, 1398), (-10, -2, 1394), (-48, 6, 1388)], 10.),                       # right pulmonary artery
    ([(0, 0, 1560), (1, 14, 1480), (4, 22, 1420), (9, 20, 1340), (16, 10, 1280), (22, 2, 1258)], 8.),  # oesophagus
]
# Base centre, apex, semi-axes (breadth, depth, length). The sternocostal surface lies behind the sternum and the
# left 3rd to 6th cartilages, the apex in the 5th intercostal space medial to the midclavicular line, and the
# diaphragmatic surface on the central tendon.
HEART = ((-8, -10, 1366), (76, -80, 1300), (45, 32, 62))
# The cardiac notch: below the 4th cartilage the left lung's anterior border swings out round the heart and comes back
# as the lingula at the 6th, so the pericardium meets the chest wall bare between them. Everything in front of the
# heart there, from just across the midline (the right lung stops at the septum) to about 4 cm from the sternal edge.
NOTCH = ((28, -155, 1318), (28, -35, 1318), (26, 32, 60))


def beyond(path, r, length):
    """A straight cylinder slightly wider than r, from just inside the end of path to length past it."""
    (ax, ay, az), (bx, by, bz) = path[-2], path[-1]
    d = sqrt((bx - ax) ** 2 + (by - ay) ** 2 + (bz - az) ** 2)
    u = ((bx - ax) / d, (by - ay) / d, (bz - az) / d)
    return tube([tuple(e - 2 * c for e, c in zip(path[-1], u)), tuple(e + length * c for e, c in zip(path[-1], u))],
                r + .5)


def cutters():
    out = [tube(p, r + LAYER) for p, r in [TRACHEA, *BRONCHI.values(), *VESSELS]]
    out += [beyond(p, r + LAYER, LAYER + 3) for p, r in BRONCHI.values()]
    return out + [ellipsoid(HEART[0], HEART[1], tuple(x + LAYER for x in HEART[2])), ellipsoid(*NOTCH)]


def design(built):
    """Expressions for both lungs, the trachea with its main bronchi, and the diaphragm, from the drawn skeleton.
    `built` maps part id to (points, layer)."""
    wall = Wall([p for uid, (points, layer) in built.items()
                 if layer == 'disc' or (layer in ('bone', 'cartilage') and
                                        (uid.startswith(WALL) or (uid[:1] in 'TL' and uid[1:].isdigit())))
                 for p in points])

    def mean_z(uid, keep):
        sel = [p for p in built[uid][0] if keep(p)]
        return sum(p[2] for p in sel) / len(sel)

    marks = {}
    for side, s in (('L', 1), ('R', -1)):
        r8 = built[f'RIB_8_{side}'][0]
        y8 = max(r8, key=lambda p: abs(p[0]))[1]
        marks[s] = dict(
            neck1=mean_z(f'RIB_1_{side}', lambda p: abs(abs(p[0]) - 45) < 8 and p[1] > 0),
            front5=mean_z(f'RIB_5_{side}', lambda p: p[1] < -40),
            front6=mean_z(f'RIB_6_{side}', lambda p: p[1] < -40),
            mal8=mean_z(f'RIB_8_{side}', lambda p: abs(p[1] - y8) < 6),
            back10=mean_z(f'RIB_10_{side}', lambda p: abs(abs(p[0]) - 70) < 6 and p[1] > 20),
            front1=min(p[2] for p in built[f'RIB_1_{side}'][0]))
    apex = {s: marks[s]['neck1'] - 3 for s in marks}
    top = {-1: marks[-1]['front5'], 1: marks[1]['front5'] - 15}

    # The diaphragmatic surface: one dome per side, joined by a smooth maximum over the central tendon.
    dome = {}
    for s in (1, -1):
        zref = .5 * (top[s] + marks[s]['mal8'])
        side = [p for p in wall.band(zref, 15) if p[0] * s > 20]
        lat = max(abs(p[0]) for p in side)
        strip = [p[1] for p in side if abs(abs(p[0]) - .5 * lat) < 12]
        D = (s * .5 * lat, .5 * (min(strip) + max(strip)) - 8)
        w = wall.radii(D, zref, N)
        W = []
        for k, q in enumerate(ANG):
            r = w[k]
            if s * cos(q) < -.2:          # towards the midline: the dome ends under the mediastinum
                r = min(r or 1e9, abs(D[0]) / (-s * cos(q)))
            W.append((r or 120.) - MARGIN)
        W = circular_mean(W, 5)
        anchors = sorted([((-pi / 2) % TAU, marks[s]['front6']), ((0. if s > 0 else pi) % TAU, marks[s]['mal8']),
                          ((pi / 2) % TAU, marks[s]['back10']), ((pi if s > 0 else 0.) % TAU, top[s] - 15)])
        ka = [a - TAU for a, _ in anchors] + [a for a, _ in anchors] + [a + TAU for a, _ in anchors]
        za = [z for _, z in anchors] * 3
        edge = []
        for q in ANG:
            i = bisect_right(ka, q) - 1
            edge.append(za[i] + (za[i + 1] - za[i]) * (q - ka[i]) / (ka[i + 1] - ka[i]))
        dome[s] = (D, W, edge, top[s])

    def h_side(s, x, y):
        D, W, edge, crown = dome[s]
        vx, vy = x - D[0], y - D[1]
        k = (atan2(vy, vx) % TAU) / TAU * N
        k0, t = int(k) % N, k - int(k)
        w = W[k0] * (1 - t) + W[(k0 + 1) % N] * t
        e = edge[k0] * (1 - t) + edge[(k0 + 1) % N] * t
        rho = hypot(vx, vy) / w
        return crown - (crown - e) * min(rho, 1.) ** P_DOME - max(rho - 1, 0.) * w * .5

    def h_raw(x, y, k=6.):
        a, b = h_side(1, x, y), h_side(-1, x, y)
        m = max(a, b)
        return m + k * log(exp((a - m) / k) + exp((b - m) / k))

    # One smooth field for the lungs' base and the diaphragm: sampled every 2 mm, blurred over 6 mm.
    gx = [-220 + 2 * j for j in range(221)]
    gy = [-160 + 2 * i for i in range(161)]
    field = [[max(h_raw(x, y), 1000.) for x in gx] for y in gy]
    kern = [exp(-.5 * (u / 3.) ** 2) for u in range(-12, 13)]
    kern = [v / sum(kern) for v in kern]
    rows, cols = len(gy), len(gx)
    field = [[sum(kern[u + 12] * field[min(max(i + u, 0), rows - 1)][j] for u in range(-12, 13)) for j in range(cols)]
             for i in range(rows)]
    field = [[sum(kern[u + 12] * row[min(max(j + u, 0), cols - 1)] for u in range(-12, 13)) for j in range(cols)]
             for row in field]

    def H(x, y):
        fx = (min(max(x, gx[0]), gx[-1] - 1e-6) - gx[0]) / 2
        fy = (min(max(y, gy[0]), gy[-1] - 1e-6) - gy[0]) / 2
        i, j = int(fy), int(fx)
        a, b = fy - i, fx - j
        return ((1 - a) * (1 - b) * field[i][j] + (1 - a) * b * field[i][j + 1] + a * (1 - b) * field[i + 1][j] +
                a * b * field[i + 1][j + 1])

    cuts = ''.join(' | cut(' + c + ')' for c in cutters())
    parts = {}
    for side, s in (('L', 1), ('R', -1)):
        m = marks[s]
        z_low = min(m['front6'], m['mal8'], m['back10']) - 4
        z_r1 = m['front1'] + 8
        zs = [z_low + 6 * i for i in range(int(ceil((z_r1 - z_low) / 6)))]
        zs += [z_r1 + (apex[s] - z_r1) * i / 14 for i in range(15)]
        cs, rs, r_neck = [], [], None
        for z in zs:
            if z < z_r1:
                c = (s * 62., 0.)
                for again in (True, False):
                    w = wall.radii(c, z, N, reach=6.)
                    r, ok = [], []
                    for k, q in enumerate(ANG):
                        v = 1e18 if w[k] is None else w[k] - MARGIN
                        if s * cos(q) < 0:
                            v = min(v, (abs(c[0]) - SEPTUM) / (-s * cos(q)))
                        ok.append(v < 1e17)
                        r.append(v)
                    r = fill_round(r, ok)
                    if again:             # centre the second pass on the first ring, and keep the centre it used
                        pts = ring(c, r)
                        c = (sum(p[0] for p in pts) / N, sum(p[1] for p in pts) / N)
            else:                         # cervical pleura: a quarter ellipse from rib 1 up to the apex
                c = cs[-1]
                if r_neck is None:
                    r_neck = list(rs[-1])
                f = (z - z_r1) / (apex[s] - z_r1)
                r = [v * sqrt(max(1 - f * f, .02)) for v in r_neck]
                w = wall.radii(c, z, N, 20., reach=(apex[s] - z_r1) / 14 + 1)
                r = [v if wk is None else min(v, max(wk - MARGIN, 1.)) for v, wk in zip(r, w)]
            cs.append(c)
            rs.append(r)
        limit = rs
        for _ in range(3):
            rs = [[min(a, b) for a, b in zip(row, lim)] for row, lim in zip(smooth_radii(rs), limit)]
        lrows = [(z, ring(c, r)) for z, c, r in zip(zs, cs, rs)]
        lrows[0] = (zs[0], cap(cs[0], rs[0], .9))
        lrows[-1] = (zs[-1], cap(cs[-1], rs[-1], .6))
        # Everything below the diaphragmatic surface, as rings round this side's dome crown.
        D = dome[s][0]
        crow = []
        for i in range(30):
            z = top[s] - .6 - (top[s] - .6 - (z_low - 30)) * (1 - i / 29) ** 1.6
            rr = []
            for q in ANG:
                c_, s_ = cos(q), sin(q)
                rr.append(next((float(t) for t in range(420) if H(D[0] + t * c_, D[1] + t * s_) < z), 419.))
            crow.append((z, rr))
        sm = smooth_radii([r for _, r in crow])
        crows = [(z, ring(D, r)) for (z, _), r in zip(crow, sm)]
        crows[-1] = (crows[-1][0], cap(D, sm[-1], .5))
        parts['lung', side] = loft(lrows) + ' | cut(' + loft(crows) + ')' + cuts

    # Diaphragm: a disc grid over the cavity at the dome level, its rim down the wall towards the costal margin.
    NA = 64
    theta = [TAU * k / NA for k in range(NA)]
    z_ref = .5 * (top[1] + marks[1]['mal8'])
    front = min(p[1] for p in wall.band(z_ref, 15) if abs(p[0]) < 15)
    C = (0., .5 * (front + 15.) + 12.)
    heights = [1150. + 2 * i for i in range(96)]
    table = [wall.radii(C, z, NA, reach=2.) for z in heights]

    def wall_at(k, z):
        f = (min(max(z, heights[0]), heights[-1] - 1e-6) - heights[0]) / 2
        i = int(f)
        a, b = table[i][k], table[i + 1][k]
        if a is None or b is None:
            return None
        return a + (b - a) * (f - i) - MARGIN - DIA_T / 2

    W_ref = circular_mean([wall_at(k, z_ref) or 120. for k in range(NA)], 5)
    low = {}
    l1 = sum(p[2] for p in built['L1'][0]) / len(built['L1'][0])
    step = TAU / NA
    for x, y, pz in wall.pts:
        if pz >= z_ref + 20:
            break
        vx, vy = x - C[0], y - C[1]
        rp = hypot(vx, vy)
        if rp < 20:
            continue
        ap = atan2(vy, vx)
        span = int(ceil(asin(min(1., 8 / rp)) / step)) + 1
        kc = int(round(ap / step))
        for kk in range(kc - span, kc + span + 1):
            k = kk % NA
            da = ap - theta[k]
            r, off = rp * cos(da), abs(rp * sin(da))
            if off < 8 and W_ref[k] - 40 < r < W_ref[k] + 30 and pz < low.get(k, 1e18):
                low[k] = pz
    A = [max(l1, low[k] + 5) if k in low else 1200. for k in range(NA)]
    A = [max(a, H(C[0] + (w - 6) * cos(q), C[1] + (w - 6) * sin(q)) - DESCENT) for a, w, q in zip(A, W_ref, theta)]
    A = circular_mean(A, 5)
    W_in = []
    for k, (q, w, att) in enumerate(zip(theta, W_ref, A)):
        ze = H(C[0] + (w - 6) * cos(q), C[1] + (w - 6) * sin(q))
        lo = min(att, ze - 2)
        ws = [wall_at(k, lo + (ze - lo) * i / 5) for i in range(6)]
        W_in.append(min([v for v in ws if v is not None] + [w]) - 4)
    W_in = [min(a, b) for a, b in zip(W_in, circular_mean(W_in, 9))]
    W_in = circular_mean(W_in, 5)
    W_att = [(wall_at(k, att) or w + 2) - 1. for k, (w, att) in enumerate(zip(W_in, A))]
    W_att = [min(a, b) for a, b in zip(W_att, circular_mean(W_att, 7))]
    # The rim spans tens of millimetres in a few rows, so each facet is kept inside the nearest wall over that span,
    # on this ray and both neighbours.
    slab = []
    for k, (q, w, att) in enumerate(zip(theta, W_ref, A)):
        ze = H(C[0] + (w - 6) * cos(q), C[1] + (w - 6) * sin(q))
        rows = [table[i][k] for i, z in enumerate(heights) if min(att, ze) - 4 <= z <= ze + 4 and table[i][k]]
        slab.append(min(rows) - MARGIN - DIA_T / 2 - 1 if rows else 1e18)
    slab = [min(slab[k - 1], slab[k], slab[(k + 1) % NA]) for k in range(NA)]
    W_in = [min(a, b - 3) for a, b in zip(W_in, slab)]
    W_att = [min(a, b) for a, b in zip(W_att, slab)]
    # In front of the spine the rim steps in by tens of millimetres; round that corner by only ever lowering.
    for _ in range(4):
        W_in = [min(a, b) for a, b in zip(W_in, circular_mean(W_in, 5))]
        W_att = [min(a, b) for a, b in zip(W_att, circular_mean(W_att, 5))]
    W_in = [min(a, b - 6) for a, b in zip(W_in, W_att)]
    NG, RHO_E = 37, .72
    w0 = min(W_in)
    grid = []
    for i in range(NG):
        row = []
        for j in range(NG):
            a, b = -1 + 2 * j / (NG - 1), -1 + 2 * i / (NG - 1)
            dx, dy = a * sqrt(1 - b * b / 2), b * sqrt(1 - a * a / 2)
            rho, q = hypot(dx, dy), atan2(dy, dx) % TAU
            k = q / TAU * NA
            k0, t_ = int(k) % NA, k - int(k)

            def at(v):
                return v[k0] + (v[(k0 + 1) % NA] - v[k0]) * t_
            w_in, att, wa = at(W_in), at(A), at(W_att)
            c_, s_ = cos(q), sin(q)
            if rho <= RHO_E:
                # Grid cells near the centre span many degrees, so the rim's shape fades in towards the edge: the
                # radius stays increasing along every ray and no triangle turns over.
                f = rho / RHO_E
                w = w0 + (w_in - w0) * f ** 3
                P = (C[0] + f * w * c_, C[1] + f * w * s_)
                z = H(*P) - DIA_T / 2 - GAP
            else:
                ze = H(C[0] + w_in * c_, C[1] + w_in * s_) - DIA_T / 2 - GAP
                t = (rho - RHO_E) / (1 - RHO_E)
                rad, z1 = bend(w_in, wa, ze, min(att, ze - 2), t)
                P = (C[0] + rad * c_, C[1] + rad * s_)
                z2 = H(*P) - DIA_T / 2 - GAP - 2 * t
                m_ = min(z1, z2)
                z = m_ - 3. * log(exp((m_ - z1) / 3.) + exp((m_ - z2) / 3.))   # soft minimum, no corner
            row.append((P[0], P[1], z))
        grid.append(row)
    parts['diaphragm', None] = ('sheet([' + ','.join('[' + ','.join('(' + ','.join(number(c) for c in p) + ')'
                                                                    for p in row) + ']' for row in grid) +
                                '],t=' + number(DIA_T) + ')')
    parts['trachea', None] = 'union([' + ','.join(tube(*t) for t in [TRACHEA, *BRONCHI.values()]) + '])'
    return parts


def viscera(cat, built):
    """Add the thoracic organs once the skeleton is drawn."""
    parts = design(built)
    names = {'lung': ('lung', 'respiratory', ('respiratory', 'lungs')),
             'trachea': ('trachea and main bronchi', 'respiratory', ('respiratory', 'airway')),
             'diaphragm': ('diaphragm', 'muscle', ('respiratory', 'muscles_of_respiration'))}
    for (key, side), expr in parts.items():
        name, layer, groups = names[key]
        cat.pair(side, 'viscera')
        cat.add(key, name, layer, expr, STERNAL, groups)
