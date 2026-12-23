"""Bound motion of skinned points between samples in check_motion_surface.Export.

This covers the reader's quaternion blend, linear root interpolation and
optional linear morphs. It is a numerical bound, without directed rounding.
"""
import numpy as np


def angular_rates(q):
    """Upper limits on angular speed per unit key fraction and local joint."""
    sizes = np.linalg.norm(q, axis=1)
    if not np.all(np.isfinite(sizes) & (np.abs(sizes-1.) < 1e-6)):
        raise ValueError("expected unit rotation keys")
    a, b = q[:-1], q[1:]
    dots = np.sum(a*b, axis=1)
    b = np.where(dots[:, None] < 0., -b, b)
    chord = np.linalg.norm(b-a, axis=1)
    # Both blends lie on or beyond the segment a..b along a ray from
    # zero. The sine blend's nonnegative coefficients sum to at least 1.
    radius = np.sqrt(np.minimum(sizes[:-1], sizes[1:])**2 - chord**2/4)
    # For the sine blend differentiate both coefficients. The two cosines
    # are between cos(angle) and 1. For the linear blend q' is just b-a.
    cosine = np.abs(dots)
    arc = cosine <= .9995
    angle = np.arccos(cosine[arc])
    speed = chord.copy()
    speed[arc] = (angle/np.sin(angle)) * (chord[arc]+(1-cosine[arc])*sizes[:-1][arc])
    # Unit quaternion speed is at most |q'| / |q|. The physical angle is
    # doubled. q'' is parallel to q, so q wedge q' is constant. Differentiating
    # the angular velocity 2(q wedge q')/|q|² bounds its derivative by w².
    return 2*speed/radius


def curvature(model, *, morphs=False):
    """Maximum Euclidean second derivative per interval in metres / fraction².

    The sole test requires fixed material points. Other patches can opt in
    to the extra terms for linear changes in the vertex before skinning.
    """
    moving = any(np.any(delta) for delta in model.targets)
    if moving and not morphs:
        raise ValueError("sole point affected by morph")
    if any(prop == "translation" and node != 0 for node, prop in model.channels):
        raise ValueError("moving local offset in sole check")
    if any("scale" in node or "matrix" in node for node in model.nodes):
        raise ValueError("unsupported transform in sole check")
    if not np.all(model.binds[:, 3, :] == [0., 0., 0., 1.]):
        raise ValueError("non-affine inverse bind")
    # Lever arm of each contributing vertex in that joint's bind frame.
    row, col = np.nonzero(model.weights)
    joints = model.indices[row, col]
    bind = model.binds[joints]

    def lengths(points, *, displacement=False):
        arm = np.einsum("ijk,ik->ij", bind[:, :3, :3], points[row])
        if not displacement:
            arm += bind[:, :3, 3]
        largest = np.zeros(len(model.joints))
        np.maximum.at(largest, joints, np.linalg.norm(arm, axis=1))
        return largest

    radius = lengths(model.vertices)[:, None]
    if moving:
        channels = [v for (_, prop), v in model.channels.items() if prop == "weights"]
        if len(channels) > 1:
            raise ValueError("multiple morph controls")
        weights = channels[0] if channels else np.tile(model.default, (len(model.times), 1))
        if weights.shape != (len(model.times), len(model.targets)) or not np.isfinite(weights).all():
            raise ValueError("invalid morph controls")
        delta = np.column_stack([lengths(d, displacement=True) for d in model.targets])
        radius = radius + delta @ np.maximum(abs(weights[1:]), abs(weights[:-1])).T
        velocity = delta @ abs(np.diff(weights, axis=0)).T
    # The product rule bounds the second derivative of the world rotation
    # by (sum of speeds)^2 + sum of angular accelerations. A child's head
    # is its parent head plus the parent's rotation times a fixed offset.
    shape = len(model.joints), len(model.times)-1
    speed, accel, head = np.zeros((3, *shape))
    for i, parent in enumerate(model.parents):
        keys = model.channels.get((i, "rotation"))
        if keys is not None:
            speed[i] = angular_rates(keys)
            accel[i] = speed[i]**2
        if parent is not None:
            speed[i] += speed[parent]
            accel[i] += accel[parent]
            offset = np.linalg.norm(model.nodes[i].get("translation", [0., 0., 0.]))
            head[i] = head[parent] + (speed[parent]**2 + accel[parent])*offset
    active = np.unique(joints)
    limit = head[active] + (speed[active]**2 + accel[active])*radius[active]
    if moving:
        # (R v)'' = R'' v + 2 R' v' because the local morph is affine.
        limit += 2*speed[active]*velocity[active]
    # Packed nonnegative skin weights can sum to slightly more than one.
    bound = limit.max(axis=0)*model.weights.sum(axis=1).max()
    if not np.isfinite(bound).all():
        raise ValueError("non-finite sole bound")
    return bound


def envelope(a, b, start, error):
    """Enclose both the minimum and maximum of the lowest point."""
    floor_a, floor_b = a[:, 1], b[:, 1]
    lo = float(min(floor_a.min(), floor_b.min()))
    hi = float(max(floor_a.min(), floor_b.min()))
    travel = float(max(np.linalg.norm(x-start, axis=1).max() for x in (a, b)))
    # The lowest site may switch. Use one material point for the whole
    # interval when bounding lift, even if neither endpoint picks it.
    top = float(np.maximum(floor_a, floor_b).min())
    return (lo, hi, travel), (lo-error, top+error, travel+error)


class SoleIntervals:
    """Subdivide only when endpoints and their error bound cannot decide."""

    def __init__(self, model, masks, floor, travel, max_depth=8):
        self.model = model
        self.masks = masks
        self.floor, self.travel = floor, travel
        self.bound = curvature(model)
        self.summary = dict(method="rotation_curvature", key_intervals=len(self.bound),
                            max_depth=max_depth, subdivisions=0, pieces=0, sides={})
        for side in masks:
            self.summary["sides"][side] = dict(
                bounded=0, violated=0, unresolved=0, lower_floor_m=np.inf,
                upper_floor_m=-np.inf, upper_displacement_m=0., observed_displacement_m=0.)

    def inside(self, low, high, displacement):
        return low >= -self.floor and high <= self.floor and displacement < self.travel

    def observe(self, step, points):
        if step == 0:
            self.start = points
        else:
            k, half = divmod(step-1, 2)
            self.visit(k, half*.5, self.previous, (half+1)*.5, points, 1)
        self.previous = points

    def visit(self, k, left, a, right, b, depth):
        # For ||p''|| <= M the deviation from a chord of width h is at
        # most M h²/8. The norm of the chord displacement is convex.
        error = float(self.bound[k])*(right-left)**2/8
        results = {}
        for side, mask in self.masks.items():
            sample, outer = envelope(a[mask], b[mask], self.start[mask], error)
            state = "bounded" if self.inside(*outer) else "unresolved"
            if not self.inside(*sample):
                state = "violated"
            if state == "unresolved" and depth < self.summary["max_depth"]:
                self.summary["subdivisions"] += 1
                mid = (left+right)/2
                p, _ = self.model.skin(k, mid)
                self.visit(k, left, a, mid, p, depth+1)
                self.visit(k, mid, p, right, b, depth+1)
                return
            results[side] = state, sample, outer
        self.summary["pieces"] += 1
        for side, (state, sample, outer) in results.items():
            row = self.summary["sides"][side]
            row[state] += 1
            row["observed_displacement_m"] = max(row["observed_displacement_m"], sample[2])
            row["lower_floor_m"] = min(row["lower_floor_m"], outer[0])
            row["upper_floor_m"] = max(row["upper_floor_m"], outer[1])
            row["upper_displacement_m"] = max(row["upper_displacement_m"], outer[2])
            if state != "bounded" and "first_"+state not in row:
                row["first_"+state] = dict(key=k, fractions=[left, right], chord_error_m=error,
                                           min_floor_m=sample[0], max_floor_m=sample[1],
                                           peak_displacement_m=sample[2])
