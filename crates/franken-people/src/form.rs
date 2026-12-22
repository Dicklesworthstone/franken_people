//! Adult section fields. Metric, periodic, evaluated before the mass solve.
//! A shape change acts on the common material coordinates of skin, rig and
//! internal structures in the bind frame.
use crate::{
    Point, Result,
    basis::{Bytes, Region, asset_error},
    shape::{bump, smooth},
};
use std::f64::consts::TAU;

#[cfg(test)]
#[path = "form_tests.rs"]
mod tests;

const ANGLES: usize = 64;

#[derive(Clone)]
struct Station {
    origin: Point,         // reference x, reference y and sagittal offset, in mm
    ring: [Point; ANGLES], // authored radius, target radius and outer band in mm
}

struct Field {
    start: f64,
    step: f64,
    stations: Vec<Station>,
}

pub(crate) struct Form {
    torso: Field,
    leg: Field,
    arm: Field,
}

pub(crate) struct Section {
    pub point_mm: Point,
    pub weight: f64,
    pub response: f64,
}

fn cubic(a: f64, b: f64, c: f64, d: f64, t: f64) -> f64 {
    let first = c - a;
    let second = 2. * a - 5. * b + 4. * c - d;
    let third = d - a + 3. * (b - c);
    b + 0.5 * t * (first + t * (second + t * third))
}

fn interpolate([a, b, c, d]: [Point; 4], t: f64) -> Point {
    std::array::from_fn(|i| cubic(a[i], b[i], c[i], d[i], t))
}

impl Field {
    fn read(bytes: &mut Bytes<'_>, start: u16, end: u16, step: u16, ease: usize) -> Result<Self> {
        let mut stations = Vec::new();
        for z in (start..=end).step_by(usize::from(step)) {
            if bytes.short()? != z {
                return Err(asset_error());
            }
            let mut origin = [0.; 3];
            for x in &mut origin {
                *x = f64::from(i32::from_le_bytes(bytes.next()?)) * 0.001;
            }
            if !(0.0..=450.).contains(&origin[0]) || origin[1].abs() > 50. || origin[2].abs() > 35.
            {
                return Err(asset_error());
            }
            let mut ring = [[0.; 3]; ANGLES];
            for cell in &mut ring {
                let r = bytes.short()?;
                let s = bytes.short()?;
                let band = bytes.short()?;
                if !(1000..=26000).contains(&r) || !(1000..=26000).contains(&s) || band > 8000 {
                    return Err(asset_error());
                }
                *cell = [r, s, band].map(|v| f64::from(v) * 0.01);
            }
            stations.push(Station { origin, ring });
        }
        // Fit the displacement, not the radius. This keeps the tendons,
        // patellar relief and small muscular borders of the articulated
        // reference. The outer band has a wider support than the silhouette.
        let original = stations.clone();
        for pass in 0..ease + 4 {
            let prev = stations.clone();
            let last = prev.len() - 1;
            for (i, station) in stations.iter_mut().enumerate() {
                for (k, cell) in station.ring.iter_mut().enumerate() {
                    let a = prev[i.saturating_sub(1)].ring[k];
                    let b = prev[(i + 1).min(last)].ring[k];
                    let c = prev[i].ring[(k + ANGLES - 1) % ANGLES];
                    let d = prev[i].ring[(k + 1) % ANGLES];
                    if pass < ease {
                        let delta = |r: Point| r[1] - r[0];
                        cell[1] = cell[0]
                            + 0.5 * delta(*cell)
                            + 0.18 * (delta(a) + delta(b))
                            + 0.07 * (delta(c) + delta(d));
                    }
                    cell[2] = 0.5 * cell[2] + 0.125 * (a[2] + b[2] + c[2] + d[2]);
                }
            }
        }
        for (station, raw) in stations.iter_mut().zip(original) {
            for (cell, source) in station.ring.iter_mut().zip(raw.ring) {
                cell[1] += 0.16 * (source[1] - cell[1]);
            }
        }
        Ok(Self {
            start: f64::from(start),
            step: f64::from(step),
            stations,
        })
    }

    fn sample(&self, [x, y, z]: Point) -> (Point, Point) {
        let end = self.stations.len() - 1;
        let row = ((z - self.start) / self.step).clamp(0., end as f64);
        let i = row as usize;
        let rows = [i.saturating_sub(1), i, (i + 1).min(end), (i + 2).min(end)];
        let origin = interpolate(rows.map(|j| self.stations[j].origin), row.fract());
        let u = (y - origin[1]).atan2(x.abs() - origin[0]).rem_euclid(TAU) * ANGLES as f64 / TAU;
        let k = u as usize;
        let columns = [k + ANGLES - 1, k, k + 1, k + 2].map(|n| n % ANGLES);
        let slices = rows.map(|j| {
            let ring = &self.stations[j].ring;
            interpolate(columns.map(|a| ring[a]), u.fract())
        });
        (origin, interpolate(slices, row.fract()))
    }
}

impl Form {
    pub(crate) fn read(bytes: &mut Bytes<'_>) -> Result<[Self; 2]> {
        if &bytes.next::<8>()? != b"SCLFORM1" {
            return Err(asset_error());
        }
        let mut read = || -> Result<Self> {
            Ok(Self {
                torso: Field::read(bytes, 880, 1440, 10, 24)?,
                leg: Field::read(bytes, 100, 780, 10, 8)?,
                arm: Field::read(bytes, 960, 1300, 20, 8)?,
            })
        };
        Ok([read()?, read()?])
    }

    pub(crate) fn at(&self, region: Region, p: Point, adult: f64) -> Section {
        let [x, y, z] = p;
        let (field, window) = match region {
            Region::Body => (&self.torso, smooth(z, 830., 995.) * smooth(z, 1497., 1370.)),
            Region::Leg => (&self.leg, smooth(z, 92., 159.) * smooth(z, 866., 723.)),
            Region::Arm => (
                &self.arm,
                smooth(z, 923., 1005.) * smooth(z, 1350., 1240.) * 0.52,
            ),
            _ => (&self.torso, 0.),
        };
        let weight = window * adult;
        if weight == 0. {
            return Section {
                point_mm: p,
                weight,
                response: 0.,
            };
        }
        let ([cx, cy, drift], [reference, target, band]) = field.sample(p);
        let dx = x.abs() - cx;
        let dy = y - cy;
        let radius = dx.hypot(dy);
        // Inner support follows the stripe gently. The motion centre does
        // not get a different radial scale on either side of the polar axis.
        let near_skin = smooth(radius / reference, 0., 0.94);
        let change = (target / reference - 1.) * weight * near_skin;
        // Keep a separate medial sheet for each thigh in the bind stance,
        // including at the web.
        let margin = if region == Region::Leg {
            smooth(x.abs(), 2., 36.)
        } else {
            1.
        };
        let vx = x + x.signum() * dx * change * margin;
        // The shank's anterior axis runs continuously into the knee.
        // Do not add a second bend at the change of section interval.
        let shift = if region == Region::Leg {
            let axis = 5. + 8.54 * bump(z, 304., 105.) - 16.73 * smooth(z, 300., 535.)
                + 7.25 * smooth(z, 645., 798.);
            let t = smooth(z, 132., 251.) * smooth(z, 693., 551.);
            (axis - cy) * t + drift * (0.30 - 0.25 * t)
        } else {
            0.30 * drift
        };
        let vy = y + dy * change + shift * weight;
        // A relative spatial cue. The band has no density or absolute mass
        // interpretation. It modifies the slope of the existing volume solve.
        let response = if region == Region::Arm {
            0.
        } else {
            ((band - 10.) / 90.).clamp(-0.12, 0.21) * near_skin * weight
        };
        Section {
            point_mm: [vx, vy, z],
            weight,
            response,
        }
    }
}
