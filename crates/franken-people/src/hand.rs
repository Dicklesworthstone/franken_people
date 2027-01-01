//! Joints of the hand: a saddle under the thumb, fingers that close toward its base, and a
//! palm that folds behind the ring and little fingers.
use crate::{Body, JOINTS, Point, Pose, Side, math::*, shape::smooth};

/// Range of the thumb's base joint in degrees, across the palm and off it. The spans are the
/// 53 and 42 degrees that Cooney et al. measured in 1981.
pub(crate) const ACROSS: [f64; 2] = [-17., 36.];
pub(crate) const LIFT: [f64; 2] = [-4., 38.];
/// Turn of the thumb about its own length over that whole range, from the same study.
const TURN: f64 = 17.;
/// How the trapezium lies against the third metacarpal: toward the thumb side, out of the
/// palm, and pronated, in degrees. Means of 46 people, Halilaj et al. 2014.
const TRAPEZIUM: [f64; 3] = [31.1, 32.5, 75.6];
/// Where the thumb's pad faces in the bind posture: along the hand, to the thumb side and out
/// of the palm.
const PAD: Point = [-0.18, -0.945, 0.273];
/// The scaphoid tubercle from the wrist, along the hand and to the thumb side, in lengths of
/// the palm. Fingers that bend one at a time point at it.
const TUBERCLE: [f64; 2] = [0.05, 0.16];
/// Flexion of the ring and little metacarpals for each degree at their knuckles. They reach 10
/// and 20 degrees in a full fist.
const FOLD: [f64; 2] = [10. / 85., 20. / 85.];

/// Lead in degrees over the fingers beside it with which a finger bends as if alone.
const ALONE: f64 = 45.;

/// First joint of the thumb and of each finger, counted from the upper arm.
pub(crate) const ROOTS: [usize; 5] = [5, 9, 13, 17, 21];

pub(crate) struct HandAxes {
    /// Wrist to middle knuckle.
    pub line: Point,
    /// Out of the palm.
    pub palm: Point,
    /// Toward the thumb side.
    pub radial: Point,
}

/// Joint angles of one hand in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Digits {
    /// Across the palm, off the palm, knuckle and end joint.
    pub thumb: [f64; 4],
    /// Knuckle, middle and end joint, from the index to the little finger.
    pub fingers: [[f64; 3]; 4],
}

impl Digits {
    pub(crate) fn of(pose: &Pose, side: Side) -> Self {
        let at = |key: &str| pose.effective_angle(&format!("{}.{key}", side.name()));
        Self {
            thumb: ["thumb_across", "thumb_lift", "thumb.mcp", "thumb.ip"].map(at),
            fingers: ["index", "middle", "ring", "little"]
                .map(|f| ["mcp", "pip", "dip"].map(|joint| at(&format!("{f}.{joint}")))),
        }
    }
}

/// The thumb turns about its own length as it sweeps and lifts, so that its pad comes to face
/// the fingers. Nobody can turn it without the other two.
fn turn(across: f64, lift: f64) -> f64 {
    let ([a, b], [c, d]) = (ACROSS, LIFT);
    TURN * ((across - a) * (lift - c) - a * c) / ((b - a) * (d - c))
}

/// Axes of the thumb in the bind posture.
struct Thumb {
    across: Point,
    lift: Point,
    along: Point,
    bend: Point,
}

impl Body {
    /// Unit directions of one hand in the fitted bind posture.
    pub(crate) fn hand_axes(&self, side: Side) -> HandAxes {
        let at = |i: usize| self.joints[side.arm() + i].head_m;
        let line = unit(sub(at(13), at(4)));
        let across = unit(sub(at(21), at(9)));
        HandAxes {
            line,
            palm: unit(mul(cross(line, across), -side.sign())),
            radial: mul(across, -1.),
        }
    }

    /// Wrist to middle knuckle, the length that hand measurements scale with.
    pub(crate) fn palm_length(&self, side: Side) -> f64 {
        let base = side.arm();
        dist(self.joints[base + 4].head_m, self.joints[base + 13].head_m)
    }

    /// Direction of the thumb's pad in the bind posture, square to the thumb.
    pub(crate) fn thumb_pad(&self, side: Side) -> Point {
        let along = self.thumb_line(side);
        let pad = self.in_hand(side, PAD);
        unit(sub(pad, mul(along, dot(pad, along))))
    }

    fn thumb_line(&self, side: Side) -> Point {
        let base = side.arm();
        unit(sub(
            self.joints[base + 7].tail_m,
            self.joints[base + 5].head_m,
        ))
    }

    /// A direction given along the hand, to the thumb side and out of the palm.
    fn in_hand(&self, side: Side, v: Point) -> Point {
        let HandAxes { line, palm, radial } = self.hand_axes(side);
        let radial = unit(sub(radial, mul(line, dot(radial, line))));
        add(add(mul(line, v[0]), mul(radial, v[1])), mul(palm, v[2]))
    }

    fn thumb(&self, side: Side) -> Thumb {
        let palm = self.hand_axes(side).palm;
        let along = self.thumb_line(side);
        let bend = cross(along, self.thumb_pad(side));
        // The bone's long axis, then its palm side before and after pronation.
        let [r, p, t] = TRAPEZIUM.map(f64::to_radians);
        let y = [r.cos() * p.cos(), r.sin() * p.cos(), p.sin()];
        let radial = unit(sub([0., 1., 0.], mul(y, y[1])));
        let volar = sub(mul(cross(y, radial), t.cos()), mul(radial, t.sin()));
        let across = unit(cross(self.in_hand(side, y), self.in_hand(side, volar)));
        let facing = |axis: Point, d: f64| if d < 0. { mul(axis, -1.) } else { axis };
        let lift = unit(cross(across, along));
        Thumb {
            across,
            lift: facing(lift, dot(cross(lift, along), palm)),
            along: facing(along, -dot(bend, palm)),
            bend,
        }
    }

    /// A thumb coming over four curled fingers has to clear their backs
    /// before it can lie against them. This is an authored path for a
    /// coordinated fist, in degrees. It does not solve arbitrary contacts.
    fn fist_base(&self, side: Side, d: &Digits, length: f64) -> [f64; 2] {
        let [across, lift, mcp, ip] = d.thumb;
        // A straight finger, or open tips in a pinch leave the base joint under direct control.
        let (curl, tips) = d
            .fingers
            .iter()
            .fold((90_f64, 90_f64), |(bend, end), &[knuckle, middle, tip]| {
                (bend.min(knuckle).min(middle), end.min(tip))
            });
        let thumb = 0.5 * (mcp / 0.75 + ip);
        let closing =
            smooth(tips, 27., 39.) * smooth(curl, 20., 33.) * smooth(thumb.max(across), 2., 15.);
        if closing == 0. {
            return [across, lift];
        }
        let at = |i: usize| self.joints[side.arm() + i].head_m;
        // For a given palm length the index is nearer the resting
        // thumb on a narrow hand. It needs a little more room to pass.
        let span = dist(at(ROOTS[1]), at(ROOTS[4])) / length;
        let arch = 22. + 42. * (0.65 - span);
        // The tip reaches the ring and little fingers before the base
        // reaches its full sweep on a tightly curled thumb. Leave travel
        // at the tip and roll the base towards the first knuckle.
        let room = ACROSS[1] - 24. * smooth(thumb, 33., 63.);
        let across = across - closing * (across - room).max(0.);
        let reach = 0.45 * (across.min(34.) - 5.) + 0.36 * (thumb - 40.).max(0.);
        let over = 2.5 * (1. - smooth(curl, 56., 72.));
        // An opposed thumb already clears the looser cylindrical grip.
        // Once it sweeps farther or the fingertips curl under it, leave
        // the full range for passing the side of the index.
        let tuck = smooth(across, 22., 27.)
            .max(smooth(curl, 53., 61.))
            .max(smooth(thumb, 32., 44.));
        let ceiling = 26. + (LIFT[1] - 26.) * tuck;
        let clearance = (arch + reach + over).min(ceiling);
        [across, lift + closing * (clearance - lift).max(0.)]
    }

    /// Local rotations of the digits and of the two metacarpals that move.
    pub(crate) fn bend_digits(&self, side: Side, d: &Digits, q: &mut [Q]) {
        let base = side.arm();
        let thumb = self.thumb(side);
        let length = self.palm_length(side);
        let [_, _, mcp, ip] = d.thumb;
        let [across, lift] = self.fist_base(side, d, length);
        q[base + 5] = compose(
            compose(axis(thumb.across, across), axis(thumb.lift, lift)),
            axis(thumb.along, turn(across, lift)),
        );
        q[base + 6] = axis(thumb.bend, mcp);
        q[base + 7] = axis(thumb.bend, ip);
        let HandAxes { line, palm, radial } = self.hand_axes(side);
        let tubercle = add(
            self.joints[base + 4].head_m,
            add(
                mul(line, TUBERCLE[0] * length),
                mul(radial, TUBERCLE[1] * length),
            ),
        );
        for (k, angles) in d.fingers.iter().enumerate() {
            let root = base + ROOTS[k + 1];
            let out = sub(self.joints[root].head_m, tubercle);
            let out = unit(sub(out, mul(palm, dot(out, palm))));
            // A finger that bends alone points straight at the tubercle. Fingers that close
            // together fan less as the space between their pads runs out.
            let beside = [k.checked_sub(1), Some(k + 1)]
                .into_iter()
                .flatten()
                .filter_map(|n| d.fingers.get(n))
                .fold(0_f64, |m, f| m.max(f[0]));
            let together = 0.5 - 0.075 * smooth(angles[0].min(beside), 54., 69.);
            let share = together + (1. - together) * smooth(angles[0] - beside, 0., ALONE);
            let bend = cross(unit(mix(line, out, share)), palm);
            for (i, &angle) in angles.iter().enumerate() {
                q[root + i] = axis(bend, angle);
            }
            if k >= 2 {
                q[root - 1] = axis(cross(line, palm), FOLD[k - 2] * angles[0]);
            }
        }
    }

    /// Rotation and head of every joint of one hand while the wrist stays in the bind posture,
    /// starting at the wrist.
    pub(crate) fn hand_alone(&self, side: Side, d: &Digits) -> Vec<(Q, Point)> {
        let wrist = side.arm() + 4;
        let mut q = vec![Q::identity(); JOINTS];
        self.bend_digits(side, d, &mut q);
        let mut out = vec![(Q::identity(), self.joints[wrist].head_m)];
        for i in wrist + 1..side.arm() + 24 {
            let j = &self.joints[i];
            let parent = j.parent.unwrap_or(wrist);
            let (turned, head) = out[parent - wrist];
            out.push((
                compose(turned, q[i]),
                add(head, rot(turned, sub(j.head_m, self.joints[parent].head_m))),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, parse};

    #[test]
    fn the_thumb_turns_only_as_it_sweeps_and_lifts() {
        assert_eq!(turn(0., 0.), 0.);
        let corners =
            [ACROSS[0], ACROSS[1]].map(|across| [LIFT[0], LIFT[1]].map(|lift| turn(across, lift)));
        let all = corners.as_flattened();
        let (low, high) = all
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        assert!((high - low - TURN).abs() < 1e-12, "{corners:?}");
        assert_eq!(high, corners[1][1]);
    }

    #[test]
    fn only_a_closing_hand_carries_the_thumb_over_the_fingers() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        for side in [Side::Left, Side::Right] {
            let length = b.palm_length(side);
            let rise = |d: &Digits| b.fist_base(side, d, length)[1];
            for preset in ["stand", "drive", "piano"] {
                let d = Digits::of(&Pose::preset(preset).unwrap(), side);
                assert_eq!(rise(&d), d.thumb[1]);
            }
            let fist = Digits {
                thumb: [5., 3., 30., 40.],
                fingers: [[72., 90., 58.5]; 4],
            };
            let carried = rise(&fist);
            assert!(carried > fist.thumb[1] && carried < LIFT[1]);
            for k in 0..4 {
                for j in 0..3 {
                    let mut uncurled = fist;
                    uncurled.fingers[k][j] = 0.;
                    assert_eq!(rise(&uncurled), fist.thumb[1]);
                }
            }
            // A deep, opposed curl on a closed hand runs out of sweep.
            let against = Digits {
                thumb: [ACROSS[1], 6., 60., 80.],
                ..fist
            };
            let [sweep, lift] = b.fist_base(side, &against, length);
            assert!(sweep > 0. && sweep < ACROSS[1]);
            assert!(lift > 6. && lift <= LIFT[1]);
            let free = Digits {
                fingers: [[0.; 3]; 4],
                ..against
            };
            assert_eq!(b.fist_base(side, &free, length), [ACROSS[1], 6.]);
            for thumb in [[5., LIFT[1], 30., 40.], [0.; 4]] {
                assert_eq!(rise(&Digits { thumb, ..fist }), thumb[1]);
            }
        }
    }

    #[test]
    fn both_hands_move_as_mirror_images() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let d = Digits {
                thumb: [22., 27., 30., 25.],
                fingers: [
                    [40., 50., 20.],
                    [30., 60., 10.],
                    [50., 40., 30.],
                    [60., 35., 15.],
                ],
            };
            let [left, right] = [Side::Left, Side::Right].map(|s| b.hand_alone(s, &d));
            assert_eq!(left.len(), 20);
            for (l, r) in left.iter().zip(&right) {
                assert!(dist(l.1, [-r.1[0], r.1[1], r.1[2]]) < 1e-4, "{desc}");
            }
        }
    }

    #[test]
    fn every_digit_bends_toward_its_pad_and_the_fingers_converge() {
        for desc in [EXAMPLE_ADULT, "26y woman 165cm 60kg", EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            for side in [Side::Left, Side::Right] {
                let tips = |d: &Digits| {
                    let hand = b.hand_alone(side, d);
                    ROOTS.map(|r| {
                        let (q, head) = hand[r + 2 - 4];
                        let j = &b.joints[side.arm() + r + 2];
                        add(head, rot(q, sub(j.tail_m, j.head_m)))
                    })
                };
                let flat = Digits {
                    thumb: [0.; 4],
                    fingers: [[0.; 3]; 4],
                };
                let HandAxes { palm, .. } = b.hand_axes(side);
                let length = b.palm_length(side);
                let open = tips(&flat);
                for (k, tip) in open.iter().enumerate() {
                    let at = b.joints[side.arm() + ROOTS[k] + 2].tail_m;
                    assert!(dist(*tip, at) < 1e-12);
                }
                let moved = |thumb: [f64; 4]| sub(tips(&Digits { thumb, ..flat })[0], open[0]);
                // Lifting takes the thumb off the palm, bending takes it to its own pad.
                assert!(dot(moved([0., 30., 0., 0.]), palm) > 0.3 * length, "{desc}");
                for bent in [[0., 0., 40., 0.], [0., 0., 0., 40.]] {
                    assert!(dot(moved(bent), b.thumb_pad(side)) > 0.1 * length, "{desc}");
                }
                // Sweeping brings it toward the little finger.
                let near = |d: &Digits| dist(tips(d)[0], b.joints[side.arm() + 21].head_m);
                let swept = Digits {
                    thumb: [36., 0., 0., 0.],
                    ..flat
                };
                assert!(near(&swept) < near(&flat) - 0.1 * length, "{desc}");
                let fist = tips(&Digits {
                    fingers: [[80., 90., 50.]; 4],
                    ..flat
                });
                assert!(
                    dist(fist[1], fist[4]) < dist(open[1], open[4]) - 0.02 * length,
                    "{desc}"
                );
            }
        }
    }
}
