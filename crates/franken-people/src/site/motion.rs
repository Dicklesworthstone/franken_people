//! Transport a patch by its three vertices, including the same pose correctives
//! that act before skinning in the exporter. No search or refitting during replay.
use super::{Mapping, MaterialSite, SiteMap, blend, invalid};
use crate::{
    Body, Frame, Point, Result, Sample, add_playback,
    gltf::validate_samples,
    math::{add, cross, dist, dot, length, mul, sub},
};
use serde::Serialize;
use serde_json::{Value, json};

type Triangle = [Point; 3];
pub(crate) const FRAME: &str = "body_world_x_left_y_posterior_z_up";

/// Derivatives on the supplied time grid, in the same frame as the points.
/// One-sided secants at the ends, local quadratic at interior samples.
/// No velocity or instantaneous-work claim for a single static pose.
#[derive(Debug, Clone, Serialize)]
pub struct Differential {
    pub interval_s: [f64; 2],
    pub vertices_m_s: Triangle,
    pub material_m_s: Point,
    pub angular_rad_s: Point,
}

#[derive(Debug, Clone, Serialize)]
pub struct SiteFrame {
    pub vertices_m: Triangle,
    pub point_m: Point,
    pub normal: Point,
    /// First ordered edge, then normal cross first tangent.
    pub tangents: [Point; 2],
    /// Small and large principal stretches relative to the fitted bind triangle.
    pub stretch: [f64; 2],
    pub motion: Option<Differential>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorAtSite {
    pub distance_m: f64,
    pub normal_rad: f64,
    pub material_m_s: Option<f64>,
    pub angular_rad_s: Option<f64>,
    pub max_stretch_difference: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Observation {
    pub time_s: f64,
    pub pose_sha256: String,
    pub source: SiteFrame,
    pub projected: Option<SiteFrame>,
    pub error: Option<ErrorAtSite>,
}

/// The target values predict the exporter before f32 packing. Verification
/// against a decoded file is separate from these representation errors.
#[derive(Debug, Clone, Serialize)]
pub struct SiteTrace {
    pub(super) site: MaterialSite,
    coordinate_frame: &'static str,
    pub(super) mapping: Mapping,
    pub(super) samples: Vec<Observation>,
    #[serde(flatten)]
    pub(super) provenance: Value,
}

impl SiteTrace {
    pub fn site(&self) -> &MaterialSite {
        &self.site
    }
    pub fn mapping(&self) -> &Mapping {
        &self.mapping
    }
    pub fn observations(&self) -> &[Observation] {
        &self.samples
    }
}

fn basis([a, b, c]: Triangle) -> Result<(Point, [Point; 2])> {
    let e = sub(b, a);
    let f = sub(c, a);
    let area = cross(e, f);
    let (h, l) = (length(area), length(e));
    if !h.is_finite() || !l.is_finite() || h <= 64. * f64::EPSILON * l * length(f) || l == 0. {
        return Err(invalid(
            "A degenerate patch cannot supply an oriented normal",
        ));
    }
    let n = mul(area, h.recip());
    let u = mul(e, l.recip());
    Ok((n, [u, cross(n, u)]))
}

// Columns of the affine deformation applied to orthogonal unit rest
// tangents. Recover the smaller singular value from the area ratio to
// avoid subtracting two nearly equal eigenvalues at large stretch.
fn stretch(rest: Triangle, posed: Triangle) -> Result<[f64; 2]> {
    let (_, [u, v]) = basis(rest)?;
    let q = sub(rest[2], rest[0]);
    let a = mul(sub(posed[1], posed[0]), dist(rest[1], rest[0]).recip());
    let b = mul(
        sub(sub(posed[2], posed[0]), mul(a, dot(q, u))),
        dot(q, v).recip(),
    );
    let (x, y, z) = (dot(a, a), dot(b, b), 2. * dot(a, b));
    let high = (0.5 * (x + y + (x - y).hypot(z))).sqrt();
    let low = length(cross(a, b)) / high;
    if !low.is_finite() || !high.is_finite() || low <= 0. {
        return Err(invalid("The local stretch is undefined"));
    }
    Ok([low, high])
}

impl SiteFrame {
    pub(super) fn new(vertices_m: Triangle, weights: Point, rest: Triangle) -> Result<Self> {
        let (normal, tangents) = basis(vertices_m)?;
        Ok(Self {
            vertices_m,
            point_m: blend(vertices_m, weights),
            normal,
            tangents,
            stretch: stretch(rest, vertices_m)?,
            motion: None,
        })
    }

    pub(super) fn differentiate(
        &mut self,
        weights: Point,
        velocities: Triangle,
        interval_s: [f64; 2],
    ) -> Result<()> {
        let [a, b, c] = self.vertices_m;
        let [va, vb, vc] = velocities;
        let (e, f, de, df) = (sub(b, a), sub(c, a), sub(vb, va), sub(vc, va));
        let area_rate = add(cross(de, f), cross(e, df));
        // n x n' ignores the part of area_rate parallel to n.
        let tilt = mul(cross(self.normal, area_rate), length(cross(e, f)).recip());
        let spin = dot(self.tangents[1], de) / length(e);
        let angular_rad_s = add(tilt, mul(self.normal, spin));
        let material_m_s = blend(velocities, weights);
        if !velocities
            .iter()
            .flatten()
            .chain(&angular_rad_s)
            .chain(&material_m_s)
            .all(|x| x.is_finite())
        {
            return Err(invalid("Non-finite patch velocity"));
        }
        self.motion = Some(Differential {
            interval_s,
            vertices_m_s: velocities,
            material_m_s,
            angular_rad_s,
        });
        Ok(())
    }

    fn mismatch(&self, other: &Self) -> ErrorAtSite {
        let rates = self.motion.as_ref().zip(other.motion.as_ref());
        let (n, m) = (self.normal, other.normal);
        ErrorAtSite {
            distance_m: dist(self.point_m, other.point_m),
            normal_rad: length(cross(n, m)).atan2(dot(n, m)),
            material_m_s: rates.map(|(a, b)| dist(a.material_m_s, b.material_m_s)),
            angular_rad_s: rates.map(|(a, b)| dist(a.angular_rad_s, b.angular_rad_s)),
            max_stretch_difference: self
                .stretch
                .into_iter()
                .zip(other.stretch)
                .map(|(x, y)| (x - y).abs())
                .fold(0., f64::max),
        }
    }
}

fn skin(body: &Body, frame: &Frame, p: Point, joints: &[u8], weights: &[f64]) -> Point {
    let mut point = [0.; 3];
    for (&j, &w) in joints.iter().zip(weights) {
        if w != 0. {
            point = add(point, mul(frame.transform(body, usize::from(j), p), w));
        }
    }
    point
}

fn derivative(
    samples: &[Observation],
    k: usize,
    pick: impl Fn(&Observation) -> Triangle,
) -> Triangle {
    let secant = |a: usize, b: usize| {
        let (p, q) = (pick(&samples[a]), pick(&samples[b]));
        let h = samples[b].time_s - samples[a].time_s;
        (
            h,
            std::array::from_fn::<_, 3, _>(|i| mul(sub(q[i], p[i]), h.recip())),
        )
    };
    if k == 0 {
        return secant(0, 1).1;
    }
    if k + 1 == samples.len() {
        return secant(k - 1, k).1;
    }
    let (left, p) = secant(k - 1, k);
    let (right, q) = secant(k, k + 1);
    std::array::from_fn(|i| {
        mul(
            add(mul(p[i], right), mul(q[i], left)),
            (left + right).recip(),
        )
    })
}

impl SiteTrace {
    fn finish(&mut self) -> Result<()> {
        let w = self.site.barycentric;
        let rows = &mut self.samples;
        for k in 0..rows.len() {
            if rows.len() > 1 {
                let interval = [
                    rows[k.saturating_sub(1)].time_s,
                    rows[(k + 1).min(rows.len() - 1)].time_s,
                ];
                let v = derivative(rows, k, |s| s.source.vertices_m);
                rows[k].source.differentiate(w, v, interval)?;
                if let Mapping::Mapped(mapped) = &self.mapping {
                    let v = derivative(rows, k, |s| {
                        s.projected.as_ref().expect("fixed map").vertices_m
                    });
                    rows[k]
                        .projected
                        .as_mut()
                        .expect("fixed map")
                        .differentiate(mapped.barycentric, v, interval)?;
                }
            }
            let row = &mut rows[k];
            row.error = row.projected.as_ref().map(|p| row.source.mismatch(p));
        }
        Ok(())
    }
}

impl SiteMap<'_> {
    pub fn trace(&self, site: &MaterialSite, samples: &[Sample]) -> Result<SiteTrace> {
        let traces = self.trace_many(std::slice::from_ref(site), samples)?;
        Ok(traces.into_iter().next().expect("one address"))
    }

    /// One pass over the pose correctives for all requested sites.
    pub fn trace_many(&self, sites: &[MaterialSite], samples: &[Sample]) -> Result<Vec<SiteTrace>> {
        self.trace_with(sites, samples, || Ok(()))
    }

    pub(super) fn trace_with(
        &self,
        sites: &[MaterialSite],
        samples: &[Sample],
        mut check: impl FnMut() -> Result<()>,
    ) -> Result<Vec<SiteTrace>> {
        validate_samples(self.body, samples)?;
        let mut provenance = json!({});
        add_playback(&mut provenance, samples)?;
        let mut traces = Vec::with_capacity(sites.len());
        for site in sites {
            traces.push(SiteTrace {
                site: site.clone(),
                mapping: self.forward(site)?,
                coordinate_frame: FRAME,
                samples: Vec::with_capacity(samples.len()),
                provenance: provenance.clone(),
            });
        }
        for Sample { time_s, frame } in samples {
            check()?;
            let pose_sha256 = super::pose_digest(frame);
            let bind = self.body.envelope_bind(self.body.envelope_weights(frame));
            for trace in &mut traces {
                let site = &trace.site;
                let rest = site.vertices.map(|i| self.body.vertices[i as usize]);
                let source_points = site.vertices.map(|i| {
                    let row = &self.body.skin()[i as usize];
                    skin(
                        self.body,
                        frame,
                        bind[i as usize],
                        &row.joints,
                        &row.weights,
                    )
                });
                let source = SiteFrame::new(source_points, site.barycentric, rest)?;
                let projected = match &trace.mapping {
                    Mapping::Unsupported { .. } => None,
                    Mapping::Mapped(mapped) => {
                        if let Some(vertices) = self.compact_vertices(site, mapped) {
                            let points = vertices.map(|v| {
                                let p = v.corrected.map_or(v.rest, |k| bind[k]);
                                skin(self.body, frame, p, &v.skin.0, &v.skin.1)
                            });
                            Some(SiteFrame::new(
                                points,
                                mapped.barycentric,
                                vertices.map(|v| v.rest),
                            )?)
                        } else {
                            Some(source.clone())
                        }
                    }
                };
                trace.samples.push(Observation {
                    time_s: *time_s,
                    pose_sha256: pose_sha256.clone(),
                    source,
                    projected,
                    error: None,
                });
            }
        }
        for trace in &mut traces {
            trace.finish()?;
        }
        Ok(traces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uneven_times_do_not_change_the_slope_of_a_quadratic_at_the_middle_key() {
        let path = [0., 0.125, 0.75].map(|time_s| {
            let rest = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
            let points = rest.map(|p| add(p, [0., time_s * time_s, 3. * time_s]));
            Observation {
                time_s,
                pose_sha256: String::new(),
                source: SiteFrame::new(points, [0., 0., 1.], rest).unwrap(),
                projected: None,
                error: None,
            }
        });
        for (k, slope) in [0.125, 0.25, 0.875].into_iter().enumerate() {
            for v in derivative(&path, k, |x| x.source.vertices_m) {
                assert!(dist(v, [0., slope, 3.]) < 1e-14);
            }
        }
    }
}
