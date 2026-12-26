//! A blink, a smile, a frown and three shapes of speech, one after another.
//!
//! A blink takes the mean times of 25 adults who blinked on command (Kwon and others, 2013). The
//! corners of the mouth rise in the mean time of 57 adults who smiled unasked, and the two sides
//! differ by as much as theirs did (Schmidt and others, 2009). That paper does not say which side
//! was slower. All other times and all strengths are set by eye.
use super::Key;
use crate::{Pose, Result};

/// Time that the whole sequence takes, with a rest at the end.
pub(super) const LENGTH_S: f64 = 8.;
pub(super) const NOTE: &str = "Blinks and the onset of the smile follow published mean times. The other times and all strengths are set by eye. See docs/references.md.";

/// Strength of an action over time. Each step gives the seconds it takes and the strength at its
/// end. `jaw` is an angle in degrees.
struct Act {
    name: &'static str,
    from_s: f64,
    steps: &'static [[f64; 2]],
}

/// The lids shut fast, open to 97 percent of the way and then slow down.
const BLINK: &[[f64; 2]] = &[[0.076, 1.], [0.058, 1.], [0.165, 0.03], [0.273, 0.]];

/// How far a blink has shut the lids after so many seconds.
pub(crate) fn blink(after_s: f64) -> f64 {
    act("lid_close", 0., BLINK).at(after_s)
}

const fn act(name: &'static str, from_s: f64, steps: &'static [[f64; 2]]) -> Act {
    Act {
        name,
        from_s,
        steps,
    }
}

const ACTS: &[Act] = &[
    act("lid_close", 0.4, BLINK),
    // A smile. Its sides take 0.6 s on average and differ by 0.17 s.
    act(
        "left.corner_pull",
        1.3,
        &[[0.685, 0.8], [0.9, 0.8], [0.9, 0.]],
    ),
    act(
        "right.corner_pull",
        1.3,
        &[[0.515, 0.74], [1.07, 0.74], [0.9, 0.]],
    ),
    act("cheek_raise", 1.45, &[[0.6, 0.45], [0.8, 0.45], [0.8, 0.]]),
    // A frown.
    act("brow_lower", 4., &[[0.5, 0.8], [0.7, 0.8], [0.6, 0.]]),
    act("corner_depress", 4.1, &[[0.5, 0.7], [0.6, 0.7], [0.6, 0.]]),
    act("chin_raise", 4.1, &[[0.5, 0.4], [0.6, 0.4], [0.6, 0.]]),
    act("lid_close", 5.8, BLINK),
    // Ah, oo, ee. Each shape grows out of the one before it.
    act(
        "jaw",
        6.5,
        &[
            [0.18, 10.],
            [0.1, 10.],
            [0.14, 5.],
            [0.15, 5.],
            [0.14, 4.],
            [0.15, 4.],
            [0.16, 0.],
        ],
    ),
    act("lips_part", 6.5, &[[0.18, 0.3], [0.1, 0.3], [0.14, 0.]]),
    act("pucker", 6.78, &[[0.14, 0.7], [0.15, 0.7], [0.14, 0.]]),
    act("funnel", 6.78, &[[0.14, 0.5], [0.15, 0.5], [0.14, 0.]]),
    act("lips_part", 7.07, &[[0.14, 0.6], [0.15, 0.6], [0.16, 0.]]),
    act("lip_stretch", 7.07, &[[0.14, 0.7], [0.15, 0.7], [0.16, 0.]]),
    act("corner_pull", 7.07, &[[0.14, 0.3], [0.15, 0.3], [0.16, 0.]]),
];

impl Act {
    fn at(&self, t: f64) -> f64 {
        let (mut start, mut from) = (self.from_s, 0.);
        for &[takes, to] in self.steps {
            if t < start + takes {
                return from + (to - from) * super::eased((t - start).max(0.) / takes);
            }
            (start, from) = (start + takes, to);
        }
        from
    }

    /// Ends of the steps, and then the times between them.
    fn times(&self) -> [Vec<f64>; 2] {
        let (mut ends, mut between) = (vec![self.from_s], Vec::new());
        let (mut start, mut from) = (self.from_s, 0.);
        for &[takes, to] in self.steps {
            if to != from {
                between.extend((1..8).map(|i| start + takes * f64::from(i) / 8.));
            }
            (start, from) = (start + takes, to);
            ends.push(start);
        }
        [ends, between]
    }
}

/// Keys close enough together for a constant rate between them.
pub(super) fn keys(duration_s: f64) -> Result<Vec<Key>> {
    let [mut ends, mut between] = [vec![0., duration_s], vec![]];
    for a in ACTS {
        let [e, b] = a.times();
        ends.extend(e);
        between.extend(b);
    }
    // The ends of the steps come first, so that every action reaches its full strength.
    let mut times: Vec<f64> = Vec::new();
    for t in ends.into_iter().chain(between) {
        if times.iter().all(|old| (old - t).abs() > 0.004) {
            times.push(t);
        }
    }
    times.sort_by(f64::total_cmp);
    // Each action is seen from a face at rest, without the tone of the stand pose.
    let mut stand = Pose::preset("stand")?;
    stand.relax_face();
    times
        .into_iter()
        .map(|time_s| {
            let mut pose = stand.clone();
            for a in ACTS {
                let value = a.at(time_s);
                // The same action may come twice, and never at the same time.
                if value > 0. && a.name == "jaw" {
                    pose.set(a.name, value)?;
                } else if value > 0. {
                    pose.express(&format!("{}={value}", a.name))?;
                }
            }
            Ok(Key { time_s, pose })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, Clip, EXAMPLE_ADULT, MAX_KEYS, parse};

    /// Most that an action or the jaw may change in a second, as a share of its step.
    const STEEPEST: f64 = 1.875;

    #[test]
    fn every_action_starts_and_ends_at_rest_and_reaches_its_strength() {
        let keys = keys(LENGTH_S).unwrap();
        assert!(keys.len() <= MAX_KEYS, "{} keys", keys.len());
        let [first, last] = [&keys[0].pose, &keys[keys.len() - 1].pose];
        assert!(first.expression.is_empty() && last.expression.is_empty());
        assert_eq!([first.angle("jaw"), last.angle("jaw")], [0., 0.]);
        for a in ACTS {
            let want = a.steps.iter().map(|s| s[1]).fold(0., f64::max);
            let of = |k: &Key, name: &str| {
                if name == "jaw" {
                    return k.pose.angle(name);
                }
                let sided = format!("left.{name}");
                let e = &k.pose.expression;
                e.get(name).or(e.get(&sided)).copied().unwrap_or(0.)
            };
            let length: f64 = a.steps.iter().map(|s| s[0]).sum();
            let most = keys
                .iter()
                .filter(|k| k.time_s >= a.from_s && k.time_s <= a.from_s + length)
                .map(|k| of(k, a.name))
                .fold(0., f64::max);
            assert!((most - want).abs() < 1e-9, "{} {most} {want}", a.name);
        }
    }

    /// No action jumps, and the same action never runs twice at once.
    #[test]
    fn nothing_jumps() {
        for a in ACTS {
            let steepest = a
                .steps
                .iter()
                .scan(0_f64, |from, &[takes, to]| {
                    let rate = STEEPEST * (to - *from).abs() / takes;
                    *from = to;
                    Some(rate)
                })
                .fold(0., f64::max);
            for i in 0..80_000 {
                let t = f64::from(i) * 1e-4;
                let jump = (a.at(t + 1e-4) - a.at(t)).abs();
                assert!(jump <= steepest * 1e-4 * 1.001, "{} at {t}", a.name);
            }
        }
        for (i, a) in ACTS.iter().enumerate() {
            for b in &ACTS[..i] {
                // `corner_pull` sets both sides, and `left.corner_pull` one of them.
                let same = a.name.ends_with(b.name) || b.name.ends_with(a.name);
                let both = (0..8000).any(|k| {
                    let t = f64::from(k) * 1e-3;
                    a.at(t) > 0. && b.at(t) > 0.
                });
                assert!(!(same && both), "{}", a.name);
            }
        }
    }

    #[test]
    fn it_needs_its_time_and_rests_afterwards() {
        assert_eq!(Clip::preset("face", 7.9).unwrap_err().code, "out_of_range");
        assert_eq!(Clip::usual_s("face"), LENGTH_S);
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let clip = Clip::preset("face", 10.).unwrap();
        let (samples, report) = clip.sample(&body, 24).unwrap();
        assert_eq!(report.duration_s, 10.);
        assert!(samples.iter().any(|s| s.frame.expressive()));
        assert!(
            samples
                .iter()
                .filter(|s| s.time_s > LENGTH_S)
                .all(|s| !s.frame.expressive())
        );
    }
}
