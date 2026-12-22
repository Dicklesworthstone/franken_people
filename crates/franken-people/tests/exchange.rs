#![forbid(unsafe_code)]
use franken_people::*;
use gltf::animation::util::ReadOutputs;

// Independent consumer. Read only the serialized hierarchy and channels.
type Quaternion = [f32; 4];
type V = [f32; 3];
fn product([x, y, z, w]: Quaternion, [i, j, k, r]: Quaternion) -> Quaternion {
    [
        w * i + x * r + y * k - z * j,
        w * j + y * r + z * i - x * k,
        w * k + z * r + x * j - y * i,
        w * r - x * i - y * j - z * k,
    ]
}
fn vector([x, y, z, w]: Quaternion, [a, b, c]: V) -> V {
    let [u, v, t, _] = product(product([x, y, z, w], [a, b, c, 0.]), [-x, -y, -z, w]);
    [u, v, t]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scaled(v: V, f: f32) -> V {
    v.map(|x| x * f)
}
fn near(p: Point, q: V) {
    for (a, b) in [p[0], p[2], -p[1]].into_iter().zip(q) {
        assert!((a - f64::from(b)).abs() < 2e-6, "{a} vs {b}");
    }
}

// Derive the fixed spans from the named hierarchy, independently of the
// exporter's joint indices. Each toe has its own freely moving base.
fn rigid_base(body: &Body, mut index: usize) -> usize {
    loop {
        let joint = &body.joints()[index];
        let name = joint.name.split('.').next().unwrap();
        if matches!(name, "upperleg02" | "lowerleg02" | "spine05" | "spine06")
            || (name.starts_with("toe") && !name.ends_with("-1"))
        {
            index = joint.parent.unwrap();
        } else {
            return index;
        }
    }
}

fn check_stream(b: &Body, samples: &[Sample], weights: Weights) {
    let data = b.glb(samples, weights).unwrap();
    let doc = gltf::Gltf::from_slice(&data).unwrap();
    let bytes = doc.blob.as_deref().unwrap();
    let source = |buffer: gltf::Buffer| {
        assert_eq!(buffer.index(), 0);
        Some(bytes)
    };
    let skin = doc.skins().next().unwrap();
    assert_eq!(skin.joints().count(), JOINTS);
    let matrices: Vec<_> = skin
        .reader(source)
        .read_inverse_bind_matrices()
        .unwrap()
        .collect();
    let mut parents = vec![None; JOINTS];
    for (i, node) in skin.joints().enumerate() {
        assert_eq!(node.name(), Some(b.joints()[i].name.as_str()));
        let p = matrices[i][3];
        near(b.joints()[i].head_m, [-p[0], -p[1], -p[2]]);
        for child in node.children() {
            assert!(child.index() > i);
            if child.index() >= JOINTS {
                assert_eq!(i, 103);
                assert!(child.mesh().is_some());
                continue;
            }
            parents[child.index()] = Some(i);
        }
    }
    let mesh = doc.meshes().next().unwrap();
    let primitive = mesh.primitives().next().unwrap();
    let reader = primitive.reader(source);
    let positions: Vec<V> = reader.read_positions().unwrap().collect();
    assert_eq!(positions.len(), VERTICES);
    let targets: Vec<Vec<V>> = reader
        .read_morph_targets()
        .map(|(delta, normal, tangent)| {
            assert!(tangent.is_none());
            let p: Vec<V> = delta.unwrap().collect();
            assert_eq!(p.len(), VERTICES);
            assert_eq!(
                normal
                    .unwrap()
                    .filter(|n| n.iter().all(|v| v.is_finite()))
                    .count(),
                VERTICES
            );
            assert!(p.iter().any(|&v| v != [0.; 3]));
            p
        })
        .collect();
    let defaults = mesh.weights().unwrap_or_default();
    assert_eq!(defaults.len(), targets.len());
    assert_eq!(
        primitive.indices().unwrap().data_type(),
        gltf::accessor::DataType::U32
    );
    let indices = reader.read_indices().unwrap().into_u32();
    assert_eq!(indices.len(), 3 * FACES);
    assert!(indices.eq(b.triangles().iter().flatten().copied()));
    let mut sums = vec![0_f32; VERTICES];
    let mut bindings = vec![Vec::new(); VERTICES];
    let full = weights == Weights::All;
    for set in 0..if weights == Weights::All { 3 } else { 1 } {
        let w = reader.read_weights(set).unwrap().into_f32();
        let joints = reader.read_joints(set).unwrap().into_u16();
        for (i, (row, j)) in w.zip(joints).enumerate() {
            for (v, index) in row.into_iter().zip(j) {
                assert!(v >= 0. && usize::from(index) < JOINTS);
                sums[i] += v;
                if v > 0. {
                    bindings[i].push((usize::from(index), v));
                } else {
                    assert_eq!(index, 0);
                }
            }
        }
    }
    assert!(sums.into_iter().all(|s| (s - 1.).abs() < 1e-5));
    let bases: Vec<_> = (0..JOINTS).map(|i| rigid_base(b, i)).collect();
    let mut omitted = std::collections::BTreeMap::new();
    let mut shares = Vec::<(usize, f64)>::new();
    for (i, (links, native)) in bindings.iter().zip(b.skin()).enumerate() {
        shares.clear();
        let overflow = !full && native.weights[4] > 0.;
        for (j, w) in native.joints.into_iter().zip(native.weights) {
            if w > 0. {
                let index = usize::from(j);
                shares.push((if overflow { bases[index] } else { index }, w));
            }
        }
        if overflow {
            shares.sort_by_key(|e| e.0);
            shares.dedup_by(|a, b| {
                if a.0 == b.0 {
                    b.1 += a.1;
                    true
                } else {
                    false
                }
            });
            shares.sort_by(|a, b| b.1.total_cmp(&a.1));
        }
        let n = if full {
            shares.len()
        } else {
            shares.len().min(4)
        };
        let sum: f64 = shares[..n].iter().map(|e| e.1).sum();
        if n < shares.len() {
            omitted.insert(i, (sum, shares[n..].to_vec()));
        }
        assert_eq!(links.len(), n);
        for (k, &(j, w)) in links.iter().enumerate() {
            assert_eq!(j, shares[k].0);
            assert_eq!(w, (shares[k].1 / sum) as f32);
        }
    }
    for sample in [0, samples.len() / 2, samples.len() - 1] {
        let mut local: Vec<_> = skin.joints().map(|n| n.transform().decomposed()).collect();
        let mut controls = defaults.to_vec();
        let mut animated = false;
        for channel in doc.animations().next().unwrap().channels() {
            let r = channel.reader(source);
            let times: Vec<_> = r.read_inputs().unwrap().collect();
            assert!(times.windows(2).all(|t| t[0] < t[1]));
            assert_eq!(times.len(), samples.len());
            let j = channel.target().node().index();
            match r.read_outputs().unwrap() {
                ReadOutputs::Rotations(v) => {
                    let values: Vec<_> = v.into_f32().collect();
                    assert!(values.windows(2).all(|window| {
                        window[0]
                            .into_iter()
                            .zip(window[1])
                            .map(|(x, y)| x * y)
                            .sum::<f32>()
                            >= 0.
                    }));
                    local[j].1 = values[sample];
                }
                ReadOutputs::Translations(mut v) => local[j].0 = v.nth(sample).unwrap(),
                ReadOutputs::MorphTargetWeights(v) => {
                    assert!(!animated && !targets.is_empty());
                    animated = true;
                    assert_eq!(
                        channel.target().node().mesh().unwrap().index(),
                        mesh.index()
                    );
                    let values: Vec<_> = v.into_f32().collect();
                    assert_eq!(values.len(), times.len() * targets.len());
                    assert!(values.iter().all(|x| (0.0..=1.0).contains(x)));
                    assert_eq!(&values[..targets.len()], defaults);
                    controls.copy_from_slice(
                        &values[sample * targets.len()..(sample + 1) * targets.len()],
                    );
                }
                _ => panic!("unexpected channel"),
            }
        }
        let mut world = local.clone();
        for (i, (v, q, _)) in local.into_iter().enumerate() {
            assert!((q.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 1e-5);
            if let Some(parent) = parents[i] {
                let (t, r, _) = world[parent];
                world[i].0 = add(t, vector(r, v));
                world[i].1 = product(r, q);
            }
            near(samples[sample].frame.heads()[i], world[i].0);
        }
        let expected = b.skin_frame(&samples[sample].frame).unwrap();
        for (i, &rest) in positions.iter().enumerate() {
            let mut p = rest;
            for (target, &amount) in targets.iter().zip(&controls) {
                p = add(p, scaled(target[i], amount));
            }
            let moved = |joint: usize| {
                let matrix = matrices[joint];
                let (t, r, _) = world[joint];
                let local = add(p, [matrix[3][0], matrix[3][1], matrix[3][2]]);
                add(t, vector(r, local))
            };
            let mut result = [0.; 3];
            for &(j, w) in &bindings[i] {
                result = add(result, scaled(moved(j), w));
            }
            if let Some((sum, tail)) = omitted.get(&i) {
                // Bound the actual playback error on these clips *before*
                // restoring the omitted shares for the full precision check.
                let [x, y, z] = expected[i];
                let error_sq: f64 = [x, z, -y]
                    .into_iter()
                    .zip(result)
                    .map(|(a, b)| (a - f64::from(b)).powi(2))
                    .sum();
                assert!(
                    error_sq < 0.0005_f64.powi(2),
                    "point {i} at key {sample}: {} m",
                    error_sq.sqrt()
                );
                result = scaled(result, *sum as f32);
                for &(j, weight) in tail {
                    result = add(result, scaled(moved(j), weight as f32));
                }
            }
            near(expected[i], result);
        }
    }
}

#[test]
fn independently_reconstruct_fitted_motion() {
    for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let b = Body::fit(&parse(desc).unwrap()).unwrap();
        let (samples, _) = Clip::preset("squat", 2.).unwrap().sample(&b, 8).unwrap();
        for w in [Weights::Four, Weights::All] {
            check_stream(&b, &samples, w);
        }
        let pose = b.posed_glb(&samples[0].frame).unwrap();
        assert_eq!(
            gltf::Gltf::from_slice(&pose).unwrap().animations().count(),
            0
        );
        assert!(b.glb(&[], Weights::Four).is_err());
        assert!(b.glb(&samples[1..], Weights::Four).is_err());
    }
}

#[test]
fn asymmetric_knee_activates_distinct_glb_channels_beyond_the_squat() {
    let b = Body::fit(&parse(EXAMPLE_MUSCULAR).unwrap()).unwrap();
    let samples: Vec<_> = [(0., 0.), (60., 116.), (130., 30.), (90., 124.)]
        .into_iter()
        .enumerate()
        .map(|(i, (left, right))| {
            let mut pose = Pose::preset("stand").unwrap();
            pose.set("left.knee", left).unwrap();
            pose.set("right.knee", right).unwrap();
            Sample {
                time_s: i as f64,
                frame: b.pose(&pose).unwrap(),
            }
        })
        .collect();
    check_stream(&b, &samples, Weights::All);
}

#[test]
fn compact_skin_preserves_separate_toe_pivots_in_motion() {
    let b = Body::fit(&parse(EXAMPLE_MUSCULAR).unwrap()).unwrap();
    let mut samples = Vec::new();
    for (time_s, left, right) in [(0., 0., 0.), (1., 55., -15.), (2., -15., 55.)] {
        let mut pose = Pose::preset("stand").unwrap();
        pose.set("left.toes", left).unwrap();
        pose.set("right.toes", right).unwrap();
        samples.push(Sample {
            time_s,
            frame: b.pose(&pose).unwrap(),
        });
    }
    check_stream(&b, &samples, Weights::Four);
}

#[test]
fn identity_checked() {
    let a = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let b = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
    assert!(b.skin_frame(&a.bind_frame()).is_err());
    assert!(a.posed_glb(&b.bind_frame()).is_err());
    assert!(b.obj(&a.bind_frame()).is_err());
}
