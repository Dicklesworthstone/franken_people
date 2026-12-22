//! Right-handed coordinates in metres. X left, Y posterior, Z superior.
pub(crate) use f3d_math::{Quaternion as Q, Vector3};
pub type Point = [f64; 3];

pub(crate) fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn mul(a: Point, s: f64) -> Point {
    a.map(|x| x * s)
}
pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn length(a: Point) -> f64 {
    dot(a, a).sqrt()
}
pub(crate) fn dist(a: Point, b: Point) -> f64 {
    length(sub(a, b))
}
pub(crate) fn unit(a: Point) -> Point {
    let len = length(a);
    if len > 1e-14 {
        mul(a, 1. / len)
    } else {
        [0.; 3]
    }
}
pub(crate) fn mix(a: Point, b: Point, t: f64) -> Point {
    add(mul(a, 1. - t), mul(b, t))
}
pub(crate) fn rot(q: Q, p: Point) -> Point {
    Vector3::from_array(p).apply_quaternion(&q).to_array()
}
pub(crate) fn axis(v: Point, deg: f64) -> Q {
    *Q::identity().set_from_axis_angle(&Vector3::from_array(unit(v)), deg.to_radians())
}
pub(crate) fn compose(mut a: Q, b: Q) -> Q {
    *a.multiply(&b).normalize()
}
/// A turn given as x, y, z, w.
pub(crate) fn turn(xyzw: [f64; 4]) -> Q {
    *Q::from_array(xyzw).normalize()
}
pub(crate) fn arc(from: Point, to: Point) -> Q {
    *Q::identity().set_from_unit_vectors(
        &Vector3::from_array(unit(from)),
        &Vector3::from_array(unit(to)),
    )
}
pub(crate) fn bounds(vertices: &[Point]) -> [Point; 2] {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in vertices {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    [min, max]
}
pub(crate) fn volume(v: &[Point], faces: &[[u32; 3]]) -> f64 {
    faces
        .iter()
        .map(|f| dot(v[f[0] as usize], cross(v[f[1] as usize], v[f[2] as usize])))
        .sum::<f64>()
        / 6.
}
pub(crate) fn normals(v: &[Point], f: &[[u32; 3]]) -> Vec<Point> {
    let mut ns = vec![[0.; 3]; v.len()];
    for tri in f {
        let [a, b, c] = tri.map(|i| v[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        for &i in tri {
            ns[i as usize] = add(ns[i as usize], n);
        }
    }
    for n in &mut ns {
        *n = if length(*n) > 1e-14 {
            unit(*n)
        } else {
            [0., 0., 1.]
        };
    }
    ns
}
