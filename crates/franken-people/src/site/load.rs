//! Transpose of the fixed-weight point map. A local proxy offset also
//! transmits a free couple. Query travel is reported separately from skin work.
use super::{MaterialSite, SiteFrame, SiteTrace, blend, invalid, motion::FRAME};
use crate::{
    Body, Point, Result,
    math::{add, cross, dot, mul, sub},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Components along the two material tangents and the oriented normal.
/// The rate is measured in the rotating patch frame. Zero denotes a rigid offset.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProxyOffset {
    pub local_m: Point,
    pub rate_m_s: Point,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppliedLoad {
    pub force_n: Point,
    pub origin_m: Point,
    pub offset: Option<ProxyOffset>,
    /// Instantaneous rates of the three weights for a sliding *query*.
    /// Never advanced or integrated into the material address.
    pub query_weight_rates_s_inv: Option<Point>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SitePower {
    pub material_m_s: Point,
    pub proxy_m_s: Point,
    pub sliding_m_s: Point,
    pub vertex_w: f64,
    pub couple_w: f64,
    pub offset_change_w: f64,
    pub proxy_w: f64,
    pub query_only_w: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadTransfer {
    pub site: MaterialSite,
    pub coordinate_frame: &'static str,
    pub time_s: f64,
    pub pose_sha256: String,
    pub applied: AppliedLoad,
    pub point_m: Point,
    /// Each entry is for the corresponding ordered site vertex.
    pub vertex_forces_n: [Point; 3],
    pub resultant_n: Point,
    pub couple_nm: Point,
    /// Sum of moments of the vertex forces and the free couple about origin_m.
    pub moment_nm: Point,
    pub power: Option<SitePower>,
    #[serde(flatten)]
    provenance: Value,
}

impl SiteTrace {
    /// Load the authoritative material surface. An absent map never
    /// authorizes loading a different mesh. A refit invalidates the trace.
    pub fn transfer_load(
        &self,
        body: &Body,
        sample: usize,
        load: AppliedLoad,
    ) -> Result<LoadTransfer> {
        body.validate_site(&self.site)?;
        let row = self
            .samples
            .get(sample)
            .ok_or_else(|| invalid("Unknown load sample"))?;
        distribute(
            &self.site,
            &row.source,
            row.time_s,
            &row.pose_sha256,
            load,
            self.provenance.clone(),
        )
    }
}

fn distribute(
    site: &MaterialSite,
    patch: &SiteFrame,
    time_s: f64,
    pose_sha256: &str,
    applied: AppliedLoad,
    provenance: Value,
) -> Result<LoadTransfer> {
    let offset = applied.offset.unwrap_or_default();
    let rates = applied.query_weight_rates_s_inv.unwrap_or_default();
    if ![
        applied.force_n,
        applied.origin_m,
        offset.local_m,
        offset.rate_m_s,
        rates,
    ]
    .into_iter()
    .flatten()
    .all(f64::is_finite)
    {
        return Err(invalid("A load, offset or rate is non-finite"));
    }
    let peak = rates.into_iter().map(f64::abs).fold(1., f64::max);
    if rates.iter().sum::<f64>().abs() > 8. * f64::EPSILON * peak {
        return Err(invalid("Barycentric query rates must sum to zero"));
    }
    let force = applied.force_n;
    let axes = [patch.tangents[0], patch.tangents[1], patch.normal];
    let arm = blend(axes, offset.local_m);
    let point_m = add(patch.point_m, arm);
    let couple_nm = cross(arm, force);
    let vertex_forces_n = site.barycentric.map(|w| mul(force, w));
    let resultant_n = vertex_forces_n.into_iter().fold([0.; 3], add);
    let moment_nm = patch
        .vertices_m
        .into_iter()
        .zip(vertex_forces_n)
        .map(|(x, f)| cross(sub(x, applied.origin_m), f))
        .fold(couple_nm, add);
    if ![point_m, couple_nm, resultant_n, moment_nm]
        .into_iter()
        .flatten()
        .all(f64::is_finite)
    {
        return Err(invalid("Load transfer overflowed"));
    }
    let power = if let Some(d) = &patch.motion {
        let change = blend(axes, offset.rate_m_s);
        let proxy_m_s = add(add(d.material_m_s, cross(d.angular_rad_s, arm)), change);
        // Express in edge vectors so even roundoff in the zero sum
        // cannot turn a chart translation into apparent slip.
        let [a, b, c] = patch.vertices_m;
        let sliding_m_s = add(mul(sub(b, a), rates[1]), mul(sub(c, a), rates[2]));
        let vertex_w = vertex_forces_n
            .into_iter()
            .zip(d.vertices_m_s)
            .map(|(f, v)| dot(f, v))
            .sum::<f64>();
        let couple_w = dot(couple_nm, d.angular_rad_s);
        let offset_change_w = dot(force, change);
        let proxy_w = dot(force, proxy_m_s);
        let query_only_w = dot(force, sliding_m_s);
        if ![vertex_w, couple_w, offset_change_w, proxy_w, query_only_w]
            .into_iter()
            .all(f64::is_finite)
            || !proxy_m_s.iter().chain(&sliding_m_s).all(|x| x.is_finite())
        {
            return Err(invalid("Load power overflowed"));
        }
        Some(SitePower {
            material_m_s: d.material_m_s,
            proxy_m_s,
            sliding_m_s,
            vertex_w,
            couple_w,
            offset_change_w,
            proxy_w,
            query_only_w,
        })
    } else {
        None
    };
    Ok(LoadTransfer {
        site: site.clone(),
        coordinate_frame: FRAME,
        time_s,
        pose_sha256: pose_sha256.into(),
        applied,
        point_m,
        vertex_forces_n,
        resultant_n,
        couple_nm,
        moment_nm,
        power,
        provenance,
    })
}

#[cfg(test)]
mod tests;
