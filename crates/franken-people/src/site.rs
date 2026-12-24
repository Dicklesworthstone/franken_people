//! Lagrangian addresses on the fitted inspection surface. Closest-point
//! search is for acquisition only. No address is an anatomical observation.
use crate::{
    BASIS_SHA256, Body, Error, MODEL_VERSION, Point, Result,
    basis::Region,
    math::{add, mul},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

mod load;
mod map;
mod motion;
mod request;
pub(crate) use motion::FRAME;

pub use load::{AppliedLoad, LoadTransfer, ProxyOffset, SitePower};
pub use map::{MappedSite, Mapping, SiteMap, Subpatch, Target};
pub use motion::{Differential, ErrorAtSite, Observation, SiteFrame, SiteTrace};
pub use request::{Address, Coverage, LoadAt, RequestSite, SiteReport, SiteRequest, SiteResult};

const SCHEMA: &str = "frankenpeople.site/1";
const UNIT_SUM_ERROR: f64 = 8. * f64::EPSILON;

pub(crate) fn pose_digest(frame: &crate::Frame) -> String {
    let mut hash = Sha256::new();
    hash.update(b"frankenpeople.site-pose/1");
    hash.update(frame.body_id().as_bytes());
    for x in frame
        .local
        .iter()
        .flat_map(|q| q.to_array())
        .chain(frame.shift)
        .chain(frame.strengths)
        .chain([frame.breath_l])
    {
        hash.update(x.to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn invalid(message: &str) -> Error {
    Error::new(
        "invalid_site",
        message,
        "Use an unmodified address from the current fit.",
    )
}

fn check_weights(b: Point) -> Result<()> {
    if !b.iter().all(|x| (0.0..=1.).contains(x))
        || (b.iter().sum::<f64>() - 1.).abs() > UNIT_SUM_ERROR
    {
        return Err(invalid(
            "Expected three finite, nonnegative weights summing to one",
        ));
    }
    Ok(())
}

pub(crate) fn blend(p: [Point; 3], b: Point) -> Point {
    add(add(mul(p[0], b[0]), mul(p[1], b[1])), mul(p[2], b[2]))
}

/// The packed basis covers the rig and authored surface. The topology
/// digest below depends only on the ordered vertex count and triangle indices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceId {
    pub model: String,
    pub basis_sha256: String,
    pub topology_sha256: String,
    pub fit_id: String,
}

impl SurfaceId {
    fn of(body: &Body) -> Self {
        // All fits share the verified, immutable body basis in this binary.
        static TOPOLOGY: OnceLock<String> = OnceLock::new();
        let topology =
            TOPOLOGY.get_or_init(|| topology_hash(body.vertices.len(), body.triangles()));
        Self {
            model: MODEL_VERSION.into(),
            basis_sha256: BASIS_SHA256.into(),
            topology_sha256: topology.clone(),
            fit_id: body.person.id.clone(),
        }
    }
}

fn topology_hash(vertices: usize, faces: &[[u32; 3]]) -> String {
    let mut hash = Sha256::new();
    hash.update((vertices as u64).to_le_bytes());
    for &i in faces.iter().flatten() {
        hash.update(i.to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

/// Side of the material in the authored rest chart, independent of where
/// the posed triangle happens to lie relative to the world origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchSide {
    Left,
    Right,
    Midline,
}

/// Construction domains. A triangle can span two of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchRegion {
    Body,
    Arm,
    Leg,
    Foot,
    Head,
    Junction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Correspondence {
    Unestablished,
}

/// One point in primitive zero of the complete skin. Fields are public
/// for interchange. Revalidate the whole record before using any index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSite {
    pub schema: String,
    pub surface: SurfaceId,
    pub id: String,
    pub primitive: u32,
    pub triangle: usize,
    pub vertices: [u32; 3],
    pub barycentric: Point,
    pub side: PatchSide,
    pub region: PatchRegion,
    pub correspondence: Correspondence,
    /// Source localization uncertainty in metres. Missing means unspecified.
    pub uncertainty_m: Option<f64>,
}

impl Body {
    /// Address an existing material patch without performing a spatial search.
    pub fn material_site(
        &self,
        triangle: usize,
        barycentric: Point,
        uncertainty_m: Option<f64>,
    ) -> Result<MaterialSite> {
        let &vertices = self
            .triangles()
            .get(triangle)
            .ok_or_else(|| invalid("No such inspection triangle"))?;
        check_weights(barycentric)?;
        if uncertainty_m.is_some_and(|r| !r.is_finite() || r < 0.) {
            return Err(invalid(
                "Site uncertainty must be a finite, nonnegative length",
            ));
        }
        let barycentric = barycentric.map(|x| if x == 0. { 0. } else { x });
        let chart = vertices.map(|i| self.basis.points[i as usize]);
        let x = blend(chart, barycentric)[0];
        // The chart is sampled on a micrometre grid.
        let side = if x.abs() < 0.5e-6 {
            PatchSide::Midline
        } else if x > 0. {
            PatchSide::Left
        } else {
            PatchSide::Right
        };
        let [a, b, c] = vertices.map(|i| self.basis.regions[i as usize]);
        let region = if a != b || a != c {
            PatchRegion::Junction
        } else {
            match a {
                Region::Body => PatchRegion::Body,
                Region::Head => PatchRegion::Head,
                Region::Leg => PatchRegion::Leg,
                Region::Arm => PatchRegion::Arm,
                Region::Foot => PatchRegion::Foot,
            }
        };
        let surface = SurfaceId::of(self);
        let mut hash = Sha256::new();
        for key in [
            SCHEMA,
            &surface.model,
            &surface.basis_sha256,
            &surface.topology_sha256,
            &surface.fit_id,
        ] {
            hash.update(key.as_bytes());
            hash.update([0]);
        }
        hash.update((triangle as u64).to_le_bytes());
        for value in barycentric {
            hash.update(value.to_le_bytes());
        }
        let id = format!("site1_{:x}", hash.finalize());
        Ok(MaterialSite {
            schema: SCHEMA.into(),
            surface,
            id,
            primitive: 0,
            triangle,
            vertices,
            barycentric,
            side,
            region,
            correspondence: Correspondence::Unestablished,
            uncertainty_m,
        })
    }

    pub fn validate_site(&self, site: &MaterialSite) -> Result<()> {
        if site.surface != SurfaceId::of(self) {
            return Err(Error::new(
                "site_mismatch",
                "Material site belongs to another fit, model or topology",
                "Release this site and acquire one on the current fit.",
            ));
        }
        if &self.material_site(site.triangle, site.barycentric, site.uncertainty_m)? != site {
            return Err(invalid(
                "Inconsistent material address or rest-chart classification",
            ));
        }
        Ok(())
    }
}

/// A competing patch inside the localization interval. A shared edge keeps
/// all of its owners, even when their positions coincide exactly.
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub triangle: usize,
    pub barycentric: Point,
    pub distance_m: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Capture {
    pub coordinate_frame: &'static str,
    pub pose_sha256: String,
    pub query_m: Point,
    pub closest_m: Point,
    pub distance_m: f64,
    pub site: MaterialSite,
    pub alternatives: Vec<Candidate>,
}

/// A new observation never silently takes over an active address.
#[derive(Debug, Clone, Serialize)]
pub struct SiteChange {
    pub time_s: f64,
    pub from: MaterialSite,
    /// Absent on release. Both addresses carry their own interpolation weights.
    pub to: Option<MaterialSite>,
}

#[derive(Debug, Clone)]
pub struct Binding {
    active: Option<MaterialSite>,
    since_s: f64,
}

impl Binding {
    pub fn start(body: &Body, site: MaterialSite, time_s: f64) -> Result<Self> {
        body.validate_site(&site)?;
        if !time_s.is_finite() || time_s < 0. {
            return Err(invalid("Expected a finite acquisition time in seconds"));
        }
        Ok(Self {
            active: Some(site),
            since_s: time_s,
        })
    }

    pub fn current(&self, body: &Body) -> Result<&MaterialSite> {
        let site = self
            .active
            .as_ref()
            .ok_or_else(|| invalid("This site has been released"))?;
        body.validate_site(site)?;
        Ok(site)
    }

    /// Commit an explicit transfer or release. Failures leave the owner intact.
    pub fn change(
        &mut self,
        body: &Body,
        time_s: f64,
        next: Option<MaterialSite>,
    ) -> Result<SiteChange> {
        let from = self.current(body)?.clone();
        if !time_s.is_finite() || time_s < self.since_s {
            return Err(invalid("A site change cannot precede its acquisition"));
        }
        if let Some(site) = &next {
            body.validate_site(site)?;
        }
        self.active = next.clone();
        self.since_s = time_s;
        Ok(SiteChange {
            time_s,
            from,
            to: next,
        })
    }
}
