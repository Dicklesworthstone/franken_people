"""Check a pinned public MR reference without extracting the archives."""
import argparse
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile
import json
import random
import sys

import numpy as np
import pydicom

from mri_geometry import read_slice, geometry, InvalidSeries


# University of Leeds, knee 12, CC BY 4.0. See docs/mri.md for attribution.
PUBLIC = {
    "TRA": ("e619c0bf80699e068c8bfd27a7341b0d27bbb78753d235d31b40c27a3a25ba02",50),
    "COR": ("8203ec41d6bb25b437b519ec5afd126e88b16d51134aafc207013d5fc6caa504",67),
}
PATELLA = "cb9ddf7e797f54afe9438b0e764688e09a1a6f2d1cd7262d68d3923441ec2a20"
PLANES = (("TRA", 37), ("TRA", 41), ("COR", 10))


def series(directory, view):
    expected, count = PUBLIC[view]
    path = directory / f"RTKN2947F_MR_2D_TSE_{view}_IW.zip"
    if path.stat().st_size > 32*1024*1024 or sha256(path.read_bytes()).hexdigest() != expected:
        raise InvalidSeries("Unexpected reference archive")
    datasets = []
    with ZipFile(path) as archive:
        for entry in archive.infolist():
            if not entry.is_dir():
                with archive.open(entry) as stream:
                    datasets.append(read_slice(stream))
    if len(datasets) != count:
        raise InvalidSeries("Unexpected reference volume")
    grid = geometry(datasets)
    return grid, grid.pixels(datasets)


def panels(volumes, output):
    """Reproduce the six inspection windows. The two readings use different origins."""
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.ticker import MultipleLocator

    output.mkdir(mode=0o700)
    rng = random.Random(27182)
    key = {}
    for repeat in range(2):
        planes = list(PLANES)
        rng.shuffle(planes)
        for view, index in planes:
            x = 235 + rng.randrange(-20, 21)
            y = (85 if view == "TRA" else 216) + rng.randrange(-12, 13)
            data = volumes[view][1][index, y-70:y+100, x-117:x+117]
            if repeat:
                data = np.rot90(data, 2)
            if rng.randrange(2):
                data = data[:, ::-1]
            if rng.randrange(2):
                data = data[::-1, :]
            name = chr(65+len(key))
            key[name] = [view, index]
            fig, ax = plt.subplots(figsize=(7, 5), layout="tight")
            ax.imshow(data, cmap="gray", vmin=0, vmax=np.percentile(data, 99.9))
            for axis in (ax.xaxis, ax.yaxis):
                axis.set_major_locator(MultipleLocator(20))
                axis.set_minor_locator(MultipleLocator(5))
            ax.grid(True, alpha=.48, color="darkcyan")
            ax.grid(True, which="minor", alpha=.22, color="darkcyan")
            ax.set_title(name)
            fig.savefig(output / (name+".png"))
            plt.close(fig)
    with (output / "key.json").open("x") as stream:
        json.dump(key, stream)


def reference(path):
    """Read only the original, metre-valued reference export named in the study."""
    if path.stat().st_size != 30051 or sha256(path.read_bytes()).hexdigest() != PATELLA:
        raise ValueError("Unexpected reference OBJ. See docs/mri.md for the original revision.")
    vertices = [list(map(float, line.split()[1:])) for line in path.read_text().splitlines()
                if line.startswith("v ")]
    return np.asarray(vertices)*1000.


def compare(grids, points, first, repeat):
    """Parallel support widths of the solid versus a visible interval in one plane."""
    result = []
    for (view, k, axis), a, b in zip(
            [(v, k, axis) for v, k in PLANES
             for axis in (["column", "row"] if v == "TRA" else ["column"])],
            first, repeat, strict=True):
        grid = grids[view]
        col = axis == "column"
        direction = grid.column_mm if col else grid.row_mm
        step = float(np.linalg.norm(direction))
        if min(a, b) < 1 or max(a, b) >= (234 if col else 170):
            raise ValueError("Width outside the inspection window")
        readings = [grid.distance_mm((k, 0, 0), (k, 0, d) if col else (k, d, 0))
                    for d in (a, b)]
        width = float(np.ptp(points @ (direction / step)))
        mean = sum(readings)/2
        disagreement = abs(readings[1]-readings[0])
        result.append(dict(view=view, plane=k, axis=axis, observed_mm=readings,
                           mean_mm=mean, repeat_delta_mm=disagreement,
                           reading_allowance_mm=4*step+disagreement/2,
                           projected_solid_mm=width, residual_mm=width-mean))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="Folder holding the two Leeds archives")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--panels", type=Path, help="Write inspection grids to a new directory")
    mode.add_argument("--compare", type=Path, help="Original PATELLA_R OBJ in metres")
    for option in ("--first", "--repeat"):
        parser.add_argument(option, type=int, nargs=5, metavar="PX",
                            help="TRA37 width depth, TRA41 width depth, COR10 width")
    args = parser.parse_args()
    if args.compare and not (args.first and args.repeat):
        parser.error("Provide both sets of readings")
    volumes = {key: series(args.directory, key) for key in PUBLIC}
    if args.panels:
        panels(volumes, args.panels)
        return
    grids = {name: pair[0] for name, pair in volumes.items()}
    points = reference(args.compare)
    result = dict(python=sys.version.split()[0], numpy=np.__version__, pydicom=pydicom.__version__,
                  source="https://doi.org/10.5518/1913", sha256=PATELLA,
                  dimensions_mm=np.ptp(points, axis=0).tolist(),
                  volumes={key: dict(shape=g.shape, spacing_mm=g.spacing_mm, sha256=PUBLIC[key][0],
                                     row_mm=g.row_mm.tolist(), column_mm=g.column_mm.tolist())
                           for key, g in grids.items()},
                  readings=compare(grids, points, args.first, args.repeat),
                  excluded=["COR10 row span cropped"],
                  scope="One unregistered specimen, one reader. No population or clinical inference.")
    print(json.dumps(result, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
