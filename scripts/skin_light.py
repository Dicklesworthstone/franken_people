#!/usr/bin/env python3
"""Walk photons through skin to find how far light spreads in it.

python3 scripts/skin_light.py [PHOTONS]

Skin here is one even layer with the refractive index 1.4, whose surface sends much of the light back inside.
Prints how far light spreads before it comes out, and how much passes a thin part such as an ear.
Fails when the distances in web/skin.mjs are more than 5 percent off.
"""
import json
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
INDEX = 1.4
EAR = 3.0
# Absorption and reduced scattering per millimetre. Red was measured in living skin at 650 nm
# (Tseng et al. 2009, PMC2754563: 0.03 to 0.06 and 1.8 to 2.8). Scattering at 550 and 450 nm follows
# a power law, and absorption is an estimate for one percent of blood.
SKIN = {'red': (.045, 2.3), 'green': (.26, 2.9), 'blue': (.33, 3.7)}


def escape(cosine):
    """The share of light that a surface sends back inside, by the cosine of its angle there."""
    sine = INDEX * np.sqrt(1 - cosine ** 2)
    outer = np.sqrt(np.clip(1 - sine ** 2, 0, 1))
    across = (INDEX * cosine - outer) / (INDEX * cosine + outer)
    along = (INDEX * outer - cosine) / (INDEX * outer + cosine)
    return np.where(sine >= 1, 1, (across ** 2 + along ** 2) / 2)


def directions(random, cosine):
    turn, sine = 2 * np.pi * random.random(len(cosine)), np.sqrt(1 - cosine ** 2)
    return np.stack([sine * np.cos(turn), sine * np.sin(turn), cosine], 1)


def walk(absorption, scattering, photons, depth=np.inf, seed=1):
    """Let light fall on one point of a layer from all sides. Returns where it comes out in front as distances
    and weights, and the weight that comes out behind."""
    random = np.random.default_rng(seed)
    extinction, survive = absorption + scattering, scattering / (absorption + scattering)
    at, weight = np.zeros((photons, 3)), np.ones(photons)
    # Light from all sides bends towards the normal when it enters.
    way = directions(random, -np.sqrt(1 - random.random(photons) / INDEX ** 2))
    distance, share, behind = [], [], 0.
    while len(at):
        left = random.exponential(1 / extinction, len(at))
        moving = np.ones(len(at), bool)
        while moving.any():
            i = np.flatnonzero(moving)
            up = way[i, 2] > 0
            wall = np.where(up, -at[i, 2], depth + at[i, 2]) / np.abs(way[i, 2])
            step = np.minimum(left[i], wall)
            at[i] += step[:, None] * way[i]
            left[i] -= step
            hits = i[left[i] > 0]
            out = hits[random.random(len(hits)) >= escape(np.abs(way[hits, 2]))]
            front = out[way[out, 2] > 0]
            distance.append(np.hypot(at[front, 0], at[front, 1]))
            share.append(weight[front])
            behind += weight[out].sum() - weight[front].sum()
            weight[out] = 0
            way[hits, 2] *= -1
            moving[:] = False
            moving[np.setdiff1d(hits, out)] = True
        weight *= survive
        live = weight > 1e-3
        at, weight = at[live], weight[live]
        way = directions(random, 2 * random.random(len(at)) - 1)
    return np.concatenate(distance), np.concatenate(share) / photons, behind / photons


def width(distance, share):
    """The d for which Burley's profile holds the same light within every distance, and the largest difference."""
    order = np.argsort(distance)
    inside = np.cumsum(share[order]) / share.sum()
    r = np.linspace(0, 8, 1601)[1:]
    walked = np.interp(r, distance[order], inside)
    fits = [(np.abs(1 - np.exp(-r / d) / 4 - 3 * np.exp(-r / 3 / d) / 4 - walked), d) for d in np.geomspace(.05, 1.5, 500)]
    error, d = min(fits, key=lambda fit: (fit[0] ** 2).sum())
    return d, error.max()


def main():
    photons = int(sys.argv[1]) if len(sys.argv) > 1 else 200_000
    spread = [1e3 * float(v) for v in re.search(r'SPREAD = \[(.*?)\]', (ROOT / 'web/skin.mjs').read_text())[1].split(',')]
    rows, ok = [], True
    for (colour, optics), used in zip(SKIN.items(), spread):
        distance, share, _ = walk(*optics, photons)
        d, error = width(distance, share)
        ok &= abs(used / d - 1) < .05
        rows.append({'colour': colour, 'comes_out': round(share.sum(), 3), 'spread_mm': round(d, 3), 'used_mm': round(used, 3),
                     'worst_share_error': round(error, 3), 'passes_ear': round(walk(*optics, photons, EAR)[2], 4)})
    print(json.dumps({'ok': bool(ok), 'photons': photons, 'ear_mm': EAR, 'light': rows}, indent=2))
    raise SystemExit(not ok)


if __name__ == '__main__':
    main()
