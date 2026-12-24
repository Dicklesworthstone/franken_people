//! Exact triangle correspondences. A nearby triangle is never a fallback.
use super::{MaterialSite, SurfaceId, invalid};
use crate::{Body, Point, Result, digest, portrait};
mod joined;
use joined::Joined;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    Collider,
    FullWeights,
    FourWeights,
    Person,
    Medium,
    Light,
    Clothing,
}

/// At a cut the same original address can belong to both draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subpatch {
    pub mesh: String,
    pub triangle: usize,
    pub barycentric: Point,
}

/// A complete address on one specific primitive, including the original
/// owner at a seam. Triangle numbers refer to the public index stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappedSite {
    pub source_id: String,
    pub source_triangle: usize,
    pub source_barycentric: Point,
    pub other_owners: Vec<Subpatch>,
    pub target: Target,
    pub map_sha256: String,
    pub mesh: String,
    pub primitive: u32,
    pub triangle: usize,
    pub barycentric: Point,
    pub uncertainty_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "coverage", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mapping {
    Mapped(MappedSite),
    Unsupported { target: Target, reason: String },
}

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub(super) rest: Point,
    pub(super) skin: ([u8; 4], [f64; 4]),
    pub(super) corrected: Option<usize>,
}

impl Vertex {
    fn body(body: &Body, i: u32, corrected: bool) -> Self {
        let k = i as usize;
        Self {
            rest: body.vertices[k],
            skin: body.skin()[k].compact(),
            corrected: corrected.then_some(k),
        }
    }
}

enum IndexMap {
    Same(&'static str),
    Joined(Box<Joined>),
    Absent,
}

/// Create once per target and fit, then use for all frames of that fit.
pub struct SiteMap<'a> {
    pub(super) body: &'a Body,
    pub(super) target: Target,
    index: IndexMap,
    fingerprint: String,
}

impl Body {
    pub fn site_map(&self, target: Target) -> Result<SiteMap<'_>> {
        let index = match target {
            Target::Collider => IndexMap::Same("collider"),
            Target::FullWeights | Target::FourWeights => IndexMap::Same("Fitted surface"),
            Target::Person => IndexMap::Joined(Box::new(Joined::new(self)?)),
            Target::Medium | Target::Light | Target::Clothing => IndexMap::Absent,
        };
        let portrait = match &index {
            IndexMap::Joined(j) => Some((portrait::PORTRAIT_SHA256, &j.digest)),
            _ => None,
        };
        let bytes =
            serde_json::to_vec(&("frankenpeople.map/1", SurfaceId::of(self), target, portrait))
                .map_err(crate::Error::json)?;
        Ok(SiteMap {
            body: self,
            target,
            index,
            fingerprint: digest(&bytes),
        })
    }
}

impl SiteMap<'_> {
    pub fn forward(&self, site: &MaterialSite) -> Result<Mapping> {
        self.body.validate_site(site)?;
        let mut choices = match &self.index {
            IndexMap::Same(name) => vec![Subpatch {
                mesh: (*name).into(),
                triangle: site.triangle,
                barycentric: site.barycentric,
            }],
            IndexMap::Joined(joined) => joined.locate(site)?,
            IndexMap::Absent => {
                return Ok(Mapping::Unsupported {
                    target: self.target,
                    reason: "No correspondence for this representation.".into(),
                });
            }
        };
        if choices.is_empty() {
            return Ok(Mapping::Unsupported {
                target: self.target,
                reason:
                    "The replaced head and joining collar have no triangle correspondence here."
                        .into(),
            });
        }
        let owner = choices.remove(0);
        Ok(Mapping::Mapped(MappedSite {
            source_id: site.id.clone(),
            source_triangle: site.triangle,
            source_barycentric: site.barycentric,
            other_owners: choices,
            target: self.target,
            map_sha256: self.fingerprint.clone(),
            mesh: owner.mesh,
            primitive: 0,
            triangle: owner.triangle,
            barycentric: owner.barycentric,
            uncertainty_m: site.uncertainty_m,
        }))
    }

    /// Retain exact source weights through a split. Verify the forward map
    /// again, including both owners at a split and the destination weights.
    pub fn inverse(&self, mapped: &MappedSite) -> Result<MaterialSite> {
        if mapped.target != self.target || mapped.map_sha256 != self.fingerprint {
            return Err(invalid("Mismatched surface map or fit"));
        }
        let site = self.body.material_site(
            mapped.source_triangle,
            mapped.source_barycentric,
            mapped.uncertainty_m,
        )?;
        if !matches!(self.forward(&site)?, Mapping::Mapped(rebuilt) if &rebuilt == mapped) {
            return Err(invalid("The reverse map changed the source site"));
        }
        Ok(site)
    }

    pub(super) fn compact_vertices(
        &self,
        site: &MaterialSite,
        mapped: &MappedSite,
    ) -> Option<[Vertex; 3]> {
        match &self.index {
            IndexMap::Joined(joined) => Some(joined.vertices(self.body, mapped)),
            IndexMap::Same(_) if self.target == Target::FourWeights => {
                Some(site.vertices.map(|i| Vertex::body(self.body, i, true)))
            }
            _ => None,
        }
    }

    /// All other exact owners of this edge or vertex, in triangle order.
    /// Weights follow vertex IDs across the winding change at a common edge.
    /// None is selected automatically, even when the current owner is unmapped.
    pub fn seam_neighbours(&self, site: &MaterialSite) -> Result<Vec<MaterialSite>> {
        self.body.validate_site(site)?;
        let mut sites = Vec::new();
        if !site.barycentric.contains(&0.) {
            return Ok(sites);
        }
        for (index, t) in self.body.triangles().iter().enumerate() {
            if index == site.triangle {
                continue;
            }
            let mut weights = [0.; 3];
            let mut shares = true;
            for (v, b) in site.vertices.into_iter().zip(site.barycentric) {
                if b != 0. {
                    if let Some(k) = t.iter().position(|j| *j == v) {
                        weights[k] = b;
                    } else {
                        shares = false;
                        break;
                    }
                }
            }
            if shares {
                sites.push(
                    self.body
                        .material_site(index, weights, site.uncertainty_m)?,
                );
            }
        }
        Ok(sites)
    }
}
