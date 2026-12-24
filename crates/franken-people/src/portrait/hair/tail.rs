//! Loose lengths tied at a band. The six motion links carry the whole
//! tail. Its cross sections are drawn in the plane normal to that curve.
use super::{
    Chain, Dice, Groomer, Lay, Look, Point, TAU, add, bell, cross, lock_centre, lock_dice, mix,
    mul, smooth, sub, unit,
};

const ROWS: usize = 57;
const LINKS: usize = 6;
const LENGTH_MM: f64 = 225.;
/// Longest strand as a share of the nominal length.
const LONGEST: f64 = 1.04;

/// Rest millimetres from the band. Let the tail fall away from the
/// skull before giving the hanging part a slight lateral bend.
fn centreline(s: f64) -> Point {
    let fall = s * LENGTH_MM;
    let away = 34. * (1. - (-fall / 26.).exp());
    let free = smooth(fall, 4., 115.);
    [
        3. * (TAU * 0.8 * s).sin() + 4. * free * (TAU * (1.26 * s + 0.07)).sin(),
        away - 0.05 * fall + 4.8 * free * (TAU * (0.96 * s + 0.11)).sin(),
        -(fall - 0.72 * away).max(-2.) + 4. * bell(fall, 14., 12.),
    ]
}

/// A strand's position in the band and its bends relative to the rest curve.
/// The lock and the individual strand have separate repeatable streams.
struct TailStrand {
    root: Point,
    centre: Point,
    length: f64,
    phase: f64,
    drift: f64,
    turns: f64,
    amplitude: f64,
    bend: f64,
    bends: f64,
    wave: f64,
    waves: f64,
    spread: f64,
    tilt: f64,
    ripples: f64,
    lay: Lay,
}

impl TailStrand {
    fn new(dice: &mut Dice) -> Self {
        let turn = TAU * dice.next();
        let off = dice.next().sqrt();
        // Unit disk across the band. Keep neighbours together as the
        // cross section opens, without collapsing them to a single guide.
        let root = [off * turn.cos(), off * turn.sin(), 0.];
        let centre = lock_centre(root, 0.24, 0x7A17);
        let mut lock = lock_dice(centre, 0x7A17);
        // Fewer tips in each successive layer. The inner lengths run
        // furthest while the outer ones break away a little earlier.
        let length = LONGEST - 0.235 * (1. - dice.next()).sqrt() - 0.084 * off * off * lock.next();
        let twist = 1.2 * dice.swing();
        let phase = TAU * lock.next();
        let drift = lock.swing();
        let turns = lock.between(2.1, 4.);
        let amplitude = lock.between(0.78, 1.30);
        let wave = TAU * dice.next();
        let waves = dice.between(5.3, 7.7);
        let stray = dice.next() < 0.043;
        let spread = dice.between(0.31, 1.25) + if stray { 1.52 } else { 0. };
        let width = dice.between(0.27, 0.46) * if stray { 0.61 } else { 1. };
        Self {
            root,
            centre,
            length,
            phase,
            drift,
            turns,
            amplitude,
            bend: TAU * lock.next(),
            bends: 9.6 * lock.between(0.82, 1.18),
            wave,
            waves,
            spread,
            tilt: TAU * dice.next(),
            ripples: dice.between(8.5, 11.8),
            lay: Lay {
                width,
                twist,
                depth: 0.35 + 0.65 * off,
                light: lock.between(0.84, 1.14),
            },
        }
    }

    /// Coordinates in the section, in rest mm. Each lock has a slow
    /// sweep and a finer bend. Loose fibres depart from it gradually.
    fn section(&self, s: f64) -> [f64; 2] {
        let release = smooth(s, 0., 0.22);
        let free = release * (1. + 0.50 * smooth(s, 0.63, 0.98));
        let full = 5.5 + 12.6 * smooth(s, 0., 0.30) - 10.2 * smooth(s, 0.45, 1.05);
        let [x, y, _] = mix(self.root, self.centre, 0.50 * release);
        let spin = release * (0.41 * (4.2 * s).sin() + 0.39 * self.drift * s);
        let (sin, cos) = spin.sin_cos();
        let sweep = TAU * self.turns * s + self.phase;
        let bend = TAU * self.bends * s + self.bend;
        let gather = 1.4 * smooth(s, 0., 0.13);
        let wave = TAU * self.waves * s + self.wave;
        let spread = 0.9 * free * self.spread;
        let ripple = TAU * self.ripples * s + self.tilt;
        let fine = 0.26 * smooth(s, 0., 0.12) * (0.6 + 0.55 * self.spread);
        [
            (cos * x - sin * y) * full
                + free * self.amplitude * 2.4 * sweep.sin()
                + spread * wave.cos()
                + gather * bend.sin()
                + fine * ripple.sin(),
            (sin * x + cos * y) * 0.80 * full
                + free * self.amplitude * 2.0 * (0.91 * sweep).cos()
                + spread * 0.85 * (1.06 * wave).sin()
                + gather * (bend + self.drift * 0.45).cos()
                + fine * (0.88 * ripple + self.wave).cos(),
        ]
    }

    fn offset(&self, s: f64) -> Point {
        let ahead = unit(sub(centreline(s + 0.01), centreline((s - 0.01).max(0.))));
        let side = unit(cross(ahead, cross([1., 0., 0.], ahead)));
        let [x, y] = self.section(s);
        add(mul(side, x), mul(cross(side, ahead), y))
    }
}

impl Groomer<'_> {
    pub(super) fn tail(&mut self, tie: Point, bind: usize) -> Chain {
        let scale = self.scale;
        let len = LENGTH_MM * scale;
        let axis = |s: f64| add(tie, mul(centreline(s), scale));
        for i in 0..2600_u64 {
            let mut dice = Dice::new(0x7A11 ^ i << 4);
            let strand = TailStrand::new(&mut dice);
            let mut path = [[0.; 3]; ROWS];
            let mut facing = [[0.; 3]; ROWS];
            for k in 0..ROWS {
                let s = k as f64 / (ROWS - 1) as f64 * strand.length;
                let offset = strand.offset(s);
                facing[k] = unit(offset);
                path[k] = self
                    .shell
                    .lift(add(axis(s), mul(offset, scale)), 2. * scale);
            }
            self.emit_facing(bind, &path, &facing, &mut dice, strand.lay);
            self.out.hang(ROWS, |k, _| {
                [k as f64 / (ROWS - 1) as f64 * strand.length * len, 1.]
            });
        }
        // The band itself.
        let ring: Vec<Point> = (0..=36)
            .map(|k| {
                let a = TAU * f64::from(k) / 36.;
                add(tie, mul([a.cos(), 0.35, a.sin()], 7.4 * self.scale))
            })
            .collect();
        let dark = [0.012, 0.012, 0.014];
        let look = Look {
            width: 4.2 * self.scale,
            taper: 1.,
            root: dark,
            tip: dark,
            twist: 0.,
        };
        let (j, w) = self.bind(bind);
        let j = j.to_vec();
        self.out.push(&ring, |_, p| sub(p, tie), &look, (&j, w));
        let at: Vec<Point> = (0..=LINKS)
            .map(|k| axis(LONGEST * k as f64 / LINKS as f64))
            .collect();
        // The tail is about 18 mm thick on each side of its middle.
        let clear = at
            .iter()
            .map(|&p| (self.shell.gap(p) - 0.3).min(18. * scale))
            .collect();
        Chain {
            at,
            step: LONGEST * len / LINKS as f64,
            clear,
            stiff: 5.,
            damping: 0.22,
        }
    }
}
