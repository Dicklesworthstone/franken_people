"""Damage poses that check_face.py has passed, in memory, and see that it finds every fault.

python3 scripts/test_face.py out/face-check
The folder is one that check_face.py wrote. Its files are read and not changed.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np

import check_face as check
import check_pucker


class Poses:
    """Poses of a checked folder, by name."""

    def __init__(self, folder):
        report = json.loads((folder / "report.json").read_text())
        self.frames = [r for r in report["rows"] if "time_s" in r]
        self.at, self.heads = {}, {}
        for name, file in report["files"].items():
            path = folder / name
            assert sha256(path.read_bytes()).hexdigest() == file["sha256"], f"{name} has changed"
            self.heads[name] = check.Head(path)
            for i, key in enumerate(file["poses"]):
                self.at.setdefault(key[0], (name, i, key))
        name, _, _ = self.at["rest"]
        self.rest = self.heads[name].rest()
        self.skin = check.Skin(self.heads[name], self.rest)

    def get(self, name):
        file, i, key = self.at[name]
        return self.heads[file].pose(i), key


def check_actions():
    """A missing action list or one misspelled key must not produce a weaker pose."""
    saved = check.ACTIONS.copy()
    try:
        check.ACTIONS.clear()
        assert check.spread({}) == {}
        for requested, missing, names in (
            ({"pucker": .7}, "pucker", []),
            ({"pucker": .7, "funel": .5}, "funel", ["pucker", "funnel"]),
        ):
            check.ACTIONS[:] = [{"name": n} for n in names]
            try:
                check.spread(requested)
            except check.Fault as error:
                assert missing in str(error)
            else:
                raise AssertionError(f"silently dropped {missing}")
        left, right = "left.corner_pull", "right.corner_pull"
        check.ACTIONS[:] = [{"name": n} for n in (left, right)]
        assert check.spread({left: .8}) == {left: .8}
        assert check.spread({"corner_pull": .6}) == {left: .6, right: .6}
    finally:
        check.ACTIONS[:] = saved


def check_corners():
    """The same chart sites must survive a different draw order and a duplicated edge."""
    left = dict(vertex=0, source=101, restMm=[23.4, -89.7, 1619.])
    right = dict(vertex=2, source=202, restMm=[-23.4, -89.7, 1619.])

    old, new = "frankenpeople.body/17.2", "frankenpeople.body/18"

    def mouth(*parts, model=old):
        head = check.Head.__new__(check.Head)
        head.extras = {} if model is None else {"model": model}
        head.skin = list(range(len(parts)))
        head.meshes = {i: SimpleNamespace(corners=marks, faces=np.array([[0, 1, 2]]),
                                         points=np.array([[.017, 1.6, .09], [0., 1.6, .1], [-.02, 1.6, .09]]))
                       for i, marks in enumerate(parts)}
        return head.mouth

    ids, sites = mouth(dict(left=left, right=right))
    assert ids == [0, 2]
    assert mouth(dict(right=right), dict(left=left)) == ([3, 2], sites)
    assert mouth(dict(right=right), dict(left=left, right=right))[1] == sites
    first = dict(left=left, right=right)
    second = dict(left=dict(left, restMm=[24.837, -90.616, 1618.772]),
                  right=dict(right, restMm=[-25.017, -90.354, 1618.393]))
    assert mouth(second, model=new)[0] == ids
    assert mouth(second, model=new)[1]["left"]["model"] == new
    for marks, model in [(first, new), (second, old), (first, None), (second, "unlisted")]:
        try:
            mouth(marks, model=model)
        except check.Fault as error:
            assert "landmark" in str(error), error
        else:
            raise AssertionError(f"accepted a different head chart for {model}")
    for damaged, message in [
        ({}, "missing authored"),
        (dict(left=dict(left, vertex=-1), right=right), "missing left"),
        (dict(left=right, right=left), "wrong left"),
        (dict(left=dict(left, source=202), right=right), "coincident"),
    ]:
        try:
            mouth(damaged)
        except check.Fault as error:
            assert message in str(error), error
        else:
            raise AssertionError(f"accepted {damaged}")
    try:
        mouth(dict(left=left, right=right), dict(left=dict(left, vertex=1)))
    except check.Fault as error:
        assert "conflicting left" in str(error)
    else:
        raise AssertionError("accepted two left corners")


def check_pockets():
    """A slit needs opposing lips even if another gap is narrower."""
    teeth = np.array([[0., -88., 1618.]])

    def sheet(start, lower, upper, height=1620.):
        # A vertical ray meets the lower lip, the upper lip, then a
        # narrow second gap in the upper lip. This is synthetic geometry.
        points, faces, jaw = [], [], []
        for i, (z, share) in enumerate([
            (-11., lower), (-.2, lower), (.2, upper),
            (4., upper), (4.1, upper), (11., upper),
        ]):
            first = len(points)
            points.extend((x, y, z + height) for x, y in
                          [(-22., start), (22., start), (22., -89.), (-22., -89.)])
            jaw.extend([share] * 4)
            for triangle in ([0, 1, 2], [0, 2, 3]):
                f = first + np.array(triangle)
                faces.append(f if i % 2 else f[::-1])
        s = check.Skin.__new__(check.Skin)
        s.rest, s.faces, s.jaw = map(np.array, (points, faces, jaw))
        return s

    for front, z in [(-99., 1620.), (-92.5, 1619.)]:
        slit = sheet(front, .63, .04, z).find_seam(teeth)
        assert all(abs(slit(i) - z) < 1e-9 for i in range(-19, 20))
    for label, lower, upper in [
        ("upper lip pocket", .06, .04),
        ("lower lip pocket", .62, .58),
        ("lips reversed", .04, .62),
    ]:
        try:
            sheet(-99., lower, upper).find_seam(teeth)
        except check.Fault as error:
            assert "slit" in str(error), error
            print(json.dumps(dict(damage=label, found=str(error))))
        else:
            raise AssertionError(f"accepted a gap in one lip: {label}")


def check_slit(skin, rest):
    """Lateral lines must hit the inner lip too, even on a face with a second pocket."""
    teeth = np.vstack([rest["upper_1_" + side] for side in "LR"])
    try:
        skin.find_seam(teeth - [0., 30., 0.])
    except check.Fault as error:
        assert "slit" in str(error), error
        print(json.dumps(dict(damage="teeth in front of the lips", found=str(error))))
    else:
        raise AssertionError("accepted an unanchored lip seam")
    try:
        check.Lip(skin.rest, skin.faces[:0], skin.seam, 1)
    except check.Fault as error:
        assert "no lip" in str(error), error
        print(json.dumps(dict(damage="absent lip walls", found=str(error))))
    else:
        raise AssertionError("accepted an empty mouth")

    # Displace the sample from this fit's slit. On some adult fits
    # the old absolute height of 1631 mm was still on the mouth.
    def raised(x):
        return skin.seam(x) + (14. if x == 18 else 0.)

    try:
        check.Lip(skin.rest, skin.faces, raised, 1)
    except check.Fault as error:
        assert "behind the lip" in str(error), error
        print(json.dumps(dict(damage="lost inner wall at the corner", found=str(error))))
    else:
        raise AssertionError("accepted a lip that runs through the head")


def check_ray_windows():
    """A long sliver crosses only a few rays in its large bounding box.

    Cast every ray independently. Include an exact depth tie with
    opposite winding, a second layer, a small patch, and a collapsed
    triangle spanning the entire window.
    """
    points = np.array([
        [-1., -1., 2.], [43., 37., 2.], [43., 38., 2.],
        [-1., -1., -1.], [43., 37., -1.], [43., 38., -1.],
        [3., 1., .5], [7., 2., .75], [3., 5., 1.],
    ])
    faces = np.array([[0, 1, 2], [0, 2, 1], [3, 4, 5], [6, 7, 8], [0, 1, 0]])
    lo, hi, step = (0., 0.), (41., 35.), (1., 1.)
    grid = np.indices((42, 36)).reshape(2, -1).T + [1.3e-5, .7e-5]
    hits = []
    for i, tri in enumerate(points[faces]):
        edges = (tri[1:, :2] - tri[0, :2]).T
        sign = np.sign(np.linalg.det(edges))
        if sign == 0:
            continue
        q = np.linalg.solve(edges, (grid - tri[0, :2]).T).T
        w = np.column_stack((1. - q.sum(1), q))
        for k in np.flatnonzero((w >= 0).all(1)):
            depth = tri[0, 2] + q[k] @ (tri[1:, 2] - tri[0, 2])
            hits.append((k, depth, i, sign, w[k]))
    line, depth, which, side, weights = zip(*sorted(hits))
    for axis in range(3):
        xyz = np.insert(points[:, :2], axis, points[:, 2], axis=1)
        rays, d, s, shape, (ids, at) = check.crossings(xyz, faces, axis, lo, hi, step)
        assert shape == [42, 36]
        assert np.array_equal(rays, line) and np.array_equal(ids, which)
        assert np.array_equal(s, np.array(side) * (-1 if axis == 1 else 1))
        np.testing.assert_allclose(d, depth, rtol=0, atol=1e-12)
        np.testing.assert_allclose(at, weights, rtol=0, atol=1e-12)
        assert not len(check.crossings(xyz, faces[4:], axis, lo, hi, step)[0])


def check_fold_patches():
    """Two cheeks can fold together without a single fold on the nose."""
    class Sheet:
        # The first and second triangles meet through the last one.
        faces = np.array([[0, 1, 2], [4, 5, 6], [7, 8, 9], [2, 3, 8], [2, 3, 4]])
        rest = np.array([[30., 0., 0.], [31., 0., 0.], [30., 0., 1.], [30., 0., 2.],
                         [31., 0., 2.], [32., 0., 2.], [31., 0., 3.],
                         [-30., 0., 0.], [-30., 0., 1.], [-31., 0., 0.]])

    points = Sheet.rest.copy()
    points[:7, 2] += 2.
    points[7:, 2] -= 1.
    mask = np.array([True, True, True, False, True])
    patches = check.fold_patches(Sheet, points, mask)
    assert [p["triangles"] for p in patches] == [[0, 1, 4], [2]]
    for p, step in zip(patches, (2., -1.), strict=True):
        faces = Sheet.faces[p["triangles"]]
        assert np.array_equal(p["rest_mm"], Sheet.rest[faces].mean((0, 1)))
        assert np.allclose(np.subtract(p["posed_mm"], p["rest_mm"]), [0., 0., step])
    assert check.fold_patches(Sheet, points, np.zeros(5, dtype=bool)) == []


def main(folder):
    poses = Poses(folder)
    skin, rest = poses.skin, poses.rest
    check_actions()
    check_corners()
    check_pockets()
    check_ray_windows()
    check_fold_patches()
    check_slit(skin, rest)
    fade = lambda v, a, b: np.clip((v - a) / (b - a), 0, 1)

    def verdict(posed, key):
        return check.faults(skin.open, check.measure(skin, posed, key))

    def move(posed, by):
        """Shift points of the skin by a function of their places at rest."""
        return {**posed, **{n: posed[n] + by(*rest[n].T) for n in skin.parts}}

    def expect(label, reason, found):
        assert any(reason in f for f in found), f"accepted {label}: {found[:3]}"
        print(json.dumps(dict(damage=label, found=next(f for f in found if reason in f))))

    def plant(label, reason, pose, damage):
        posed, key = poses.get(pose)
        before = verdict(posed, key)
        assert not any(reason in f for f in before), f"{pose} already has this fault: {before[:3]}"
        expect(label, reason, verdict(damage(posed), key))

    along = lambda axis, size: size[:, None] * np.eye(3)[axis]
    d = lambda x, z: z - np.array([skin.seam(v) for v in np.clip(x, -19, 19)])
    middle = lambda x: fade(np.abs(x), 18, 12)

    # Actions that do nothing, reach the wrong side or stop halfway.
    plant("action without a shape", "moves only", "left.corner_pull", lambda p: rest)
    other, _ = poses.get("right.corner_pull")
    plant("action on the other side", "movement outside the region", "left.corner_pull", lambda p: other)
    plant("missing follow", "wrong follow travel of the left lids", "left.lid_follow", lambda p: rest)
    plant("follow reversed", "wrong follow travel of the right lids", "right.lid_follow",
          lambda p: {**p, **{n: 2 * rest[n] - p[n] for n in skin.parts}})
    following, _ = poses.get("lid_follow")
    plant("both lids follow a one-sided glance", "follow moved the uncommanded right lids",
          "left.lid_follow", lambda p: following)
    half, _ = poses.get("lid_close 0.5")
    plant("blink instead of follow", "wrong follow travel of the left lids", "lid_follow", lambda p: half)
    plant("lids that stay open", "free height of the shut left eye", "lid_close", lambda p: half)
    both, _ = poses.get("lid_close")
    plant("wink that shuts both eyes", "change of the right eye", "left.lid_close", lambda p: both)

    # Damaged skin.
    twins = np.flatnonzero(np.bincount(skin.back) > 1)
    twin = int(twins[np.argmin(np.linalg.norm(skin.rest[twins] - [23., -85., 1618.], axis=1))])
    offsets = np.cumsum([0] + [len(rest[n]) for n in skin.parts])

    def shift(posed, points, by):
        """Shift single points of the skin, given by their numbers over all of its meshes."""
        out = dict(posed)
        for n, start in zip(skin.parts, offsets):
            own = points[(points >= start) & (points < start + len(rest[n]))] - start
            out[n] = posed[n].copy()
            out[n][own] += by
        return out

    plant("torn corner of the mouth", "torn skin", "corner_pull",
          lambda p: shift(p, np.flatnonzero(skin.back == twin)[:1], [0., .01, 0.]))
    cheek = np.linalg.norm(skin.rest[skin.faces].mean(1) - [40., -70., 1650.], axis=1)
    a, b, c = skin.faces[np.argmin(np.where(skin.flat, cheek, np.inf))]
    over = 2 * ((skin.rest[b] + skin.rest[c]) / 2 - skin.rest[a])
    def turn(posed):
        return shift(posed, np.flatnonzero(skin.back == a), over)

    plant("turned triangle", "folded triangles", "rest", turn)
    posed, key = poses.get("rest")
    row = check.measure(skin, turn(posed), key)
    found = [i for p in row["fold_patches"] for i in p["triangles"]]
    assert len(found) == len(set(found)) == row["folds"]
    assert np.argmin(np.where(skin.flat, cheek, np.inf)) in found

    # Lips and teeth.
    plant("crossing lips", "lip inside lip", "rest", lambda p: move(p, lambda x, y, z: along(
        2, -1.5 * middle(x) * (d(x, z) > 0) * fade(d(x, z), 14, 8) * fade(y, -70, -80))))
    # A depth cutoff can move both walls together on a different fit. Translating
    # both walls preserves volume. Moving just the front by 1.5 mm adds the
    # projected area of the sampled slab (38 x 7 mm) times that displacement.
    _, rest_key = poses.get("rest")
    for name, lip in skin.lips.items():
        outer, inner = (np.unique(faces) for faces, _ in lip.walls)
        assert not np.intersect1d(outer, inner).size, f"{name} walls share a vertex"
        reason = f"volume change of the {name} lip"
        distance = 1.5
        area = (lip.ACROSS[1] - lip.ACROSS[0]) * (lip.HIGH[1] - lip.HIGH[0])
        for vertices, added in ((np.union1d(outer, inner), 0.), (outer, area * distance)):
            copies = np.flatnonzero(np.isin(skin.back, vertices))
            moved = shift(rest, copies, [0., -distance, 0.])
            row = check.measure(skin, moved, rest_key)
            measured = row["volume"][name] * skin.volume[name]
            assert abs(measured - added) < 1e-6, (name, measured, added)
            faults = check.faults(skin.open, row)
            if added:
                expect(f"swollen {name} lip", reason, faults)
            else:
                assert not any(reason in f for f in faults), faults
    tooth = "upper_1_L"  # About 2 mm behind the lip at rest.
    plant("tooth in a lip", "tooth inside lip", "rest", lambda p: {**p, tooth: p[tooth] - [0., 2.5, 0.]})
    plant("shelf below the lips", "step below the lips", "rest",
          lambda p: move(p, lambda x, y, z: along(1, 4. * (z < 1588) * fade(z, 1560, 1570))))

    # A narrow groove beside a pursed lip can have both ends at the same depth.
    # A tilt can have no groove. Test the two failures separately on the actual fit.
    columns = list(check_pucker.stations(skin))
    pressed = skin.join(poses.get("pucker")[0])[0] - skin.rest

    def pucker(delta):
        return check_pucker.profile("pucker", 1., delta, columns)[2]

    failures = pucker(pressed)
    assert not failures, failures[:3]
    x, y, z = skin.rest.T
    corner = fade(np.abs(x - 30.), 5., 2.) * fade(y, -30., -50.)
    level = z - skin.seam(19.)
    slope = along(1, 0.42 * np.clip(level, -5., 5.) * corner)
    expect("cheek tilted at the corner", "has tilt", pucker(pressed + slope))
    groove = along(1, 0.71 * corner * np.exp(-level ** 2))
    expect("crease beside the corner", "has bow", pucker(pressed + groove))
    try:
        pucker(np.zeros_like(pressed))
    except check.Fault as error:
        expect("missing pucker", "moves only", [str(error)])
    else:
        raise AssertionError("accepted still lips")

    # Eyes and brows.
    # Shut lids meet on a line about 1.5 mm below the middle of the eye.
    plant("crossing lids", "left lid inside lid", "lid_close", lambda p: {**p, **{n: p[n] - along(2, .5 * (
        (np.hypot(p[n][:, 0] - 32.1, p[n][:, 2] - 1690) < 8) & (rest[n][:, 2] > 1688.3) & (rest[n][:, 1] < -60)))
        for n in skin.parts}})
    # The upper lid is about 4 mm thick at this height.
    plant("eye through a lid", "columns of the left eye that show twice", "rest", lambda p: move(
        p, lambda x, y, z: along(1, 5. * (np.hypot(x - 32.1, z - 1694) < 1))))
    plant("stretched brow", "growth of the brow", "brow_raise_outer",
          lambda p: {**p, "brows": p["brows"] + along(2, 3. * fade(rest["brows"][:, 2], 1698, 1701))})
    # Lifting a high brow can leave the measured band height almost
    # unchanged. Stretch one hair outside those columns, then turn and
    # translate the whole groom without stretching any strand.
    a, b = skin.brow_edges
    x = np.abs(rest["brows"][a, 0])
    j = np.flatnonzero(np.all(np.abs(x[:, None] - [18, 30, 42]) > 2, axis=1))[0]
    bent = rest["brows"].copy()
    bent[b[j]] += bent[b[j]] - bent[a[j]]
    plant("one stretched hair", "growth of the brow hairs", "rest",
          lambda p: {**p, "brows": bent})
    turned = rest["brows"][:, [1, 2, 0]] + [1, 2, 3]
    assert abs(check.brow_stretch(skin, {"brows": turned}) - 1) < 1e-8
    for name, (most, where) in check.BONE.items():
        plant(f"skin in the bone: {name}", f"skin sinks at the {name}", "rest",
              lambda p: move(p, lambda x, y, z: along(1, 1.6 * most * where(np.abs(x), z))))

    # A motion that jumps, one with a lid that stops halfway, and one whose smile lasts to the end.
    names = [r["key"] for r in poses.frames]
    here = next(i for i, r in enumerate(poses.frames) if r["time_s"] > 2.)
    assert here >= 2, "missing samples leading up to the smile"
    seconds = poses.frames[here]["time_s"] - poses.frames[here - 1]["time_s"]
    before, previous_key = poses.get(names[here - 1])
    unbroken, key = poses.get(names[here])
    # The film splits the face along other seams than the poses, so it has a skin of its own.
    film = poses.heads[poses.at[names[here]][0]]
    start = film.pose(0)
    moving = check.Skin(film, start)
    assert not check.played(poses.frames), check.played(poses.frames)
    for label, posed in (("still", unbroken), ("jump", start)):
        row = dict(check.measure(moving, posed, key),
                   time_s=poses.frames[here]["time_s"], speed=check.speed(moving, before, posed, seconds))
        found = [f for f in check.faults(moving.open, row) if "speed of the skin" in f]
        assert bool(found) == (row["speed"] > check.LIMITS["speed"]), (label, found)
        replaced = poses.frames.copy()
        replaced[here] = row
        if label == "still":
            assert not found and not check.played(replaced)
            continue
        expect("smile that ends in one frame", "lost the held smile", check.played(replaced))
        print(json.dumps(dict(damage="return to rest", speed_mm_s=row["speed"], speed_fault=bool(found))))

    # Keep a good onset and the other corner, but let one side slip
    # during the rounded vowel. The order check alone misses this.
    oo = [i for i, r in enumerate(poses.frames) if 6.93 <= r["time_s"] <= 7.06]
    assert oo
    for side in range(2):
        changed = poses.frames.copy()
        index = oo[len(oo) // 2]
        row = changed[index]
        corners = row["corners"].copy()
        corners[side] = [corners[side][0], -2.9]
        changed[index] = dict(row, corners=corners)
        expect(f"lost oo on side {side}", "lost the held oo", check.played(changed))

    # Keep a separate speed control on the shorter interval just before
    # the hold. The endpoints and timestamps come from the same GLB.
    previous, _ = poses.get(names[here - 2])
    interval = poses.frames[here - 1]["time_s"] - poses.frames[here - 2]["time_s"]
    assert 0. < interval < seconds
    abrupt = dict(check.measure(moving, start, previous_key), speed=check.speed(moving, previous, start, interval))
    expect("return to rest before the hold", "speed of the skin", check.faults(moving.open, abrupt))
    stuck = [{**r, "eyes": {s: [max(e[0], 2.), e[1]] for s, e in r["eyes"].items()}} for r in poses.frames]
    expect("blink that stops halfway", "no blink", check.played(stuck))
    expect("motion without an end", "no rest at the end", check.played(poses.frames[:-20]))

    # A seal that does nothing, and one that has nothing to do.
    rows = [check.measure(skin, *poses.get(n)) for n in ("mm", "jaw", "mm, jaw at half", "jaw at half")]
    assert not check.seals(rows), check.seals(rows)
    unsealed = [{**r, "key": k} for r, k in zip([rows[1], rows[1], *rows[2:]], (r["key"] for r in rows))]
    expect("seal without effect", "mm: lips", check.seals(unsealed))
    closed = [{**r, "key": k} for r, k in zip([rows[0], rows[0], *rows[2:]], (r["key"] for r in rows))]
    expect("jaw that parts no lips", "the seal proves nothing", check.seals(closed))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable assertions for the planted faults")
    main(Path(sys.argv[1]))
