//! Bounded batch shared by the native and WebAssembly interfaces.
use super::{
    AppliedLoad, Capture, LoadTransfer, Mapping, MaterialSite, PatchRegion, SiteTrace, Target,
    invalid,
};
use crate::{Body, Error, Point, Result, Sample, gltf::validate_samples};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Address {
    /// Only at sample zero. For a different starting pose pass Saved.
    Capture {
        point_m: Point,
        uncertainty_m: Option<f64>,
    },
    Saved {
        site: Box<MaterialSite>,
    },
    /// Replay a mapping exactly as published in a trace. Its target and
    /// fingerprint must agree with this request before any loads are applied.
    Inverse {
        mapping: Box<Mapping>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoadAt {
    pub sample: usize,
    pub load: AppliedLoad,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RequestSite {
    pub name: String,
    pub address: Address,
    #[serde(default)]
    pub loads: Vec<LoadAt>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SiteRequest {
    #[serde(default)]
    pub target: Target,
    pub sites: Vec<RequestSite>,
}

#[derive(Debug, Serialize)]
pub struct SiteResult {
    pub name: String,
    pub capture: Option<Capture>,
    pub neighbours: Vec<MaterialSite>,
    pub trace: SiteTrace,
    pub loads: Vec<LoadTransfer>,
}

/// Counts refer to the requested addresses, not the area of a body region.
#[derive(Debug, Serialize)]
pub struct Coverage {
    pub region: PatchRegion,
    pub requested: usize,
    pub mapped: usize,
}

#[derive(Debug, Serialize)]
pub struct SiteReport {
    pub schema: &'static str,
    pub target: Target,
    pub coverage: Vec<Coverage>,
    pub sites: Vec<SiteResult>,
}

impl Body {
    /// Cancel between acquisitions and sampled poses. The numerical kernels
    /// have no clock or task dependencies.
    pub fn site_report(
        &self,
        request: &SiteRequest,
        samples: &[Sample],
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<SiteReport> {
        validate_samples(self, samples)?;
        let sites = &request.sites;
        if !(1..=64).contains(&sites.len()) || sites.len() * samples.len() > 8192 {
            return Err(Error::new(
                "too_large",
                "Expected 1 to 64 sites and at most 8192 site samples",
                "Split the set of sites into smaller requests.",
            ));
        }
        let mut names = BTreeSet::new();
        for entry in sites {
            if entry.name.trim().is_empty() || entry.name.len() > 128 || !names.insert(&entry.name)
            {
                return Err(invalid(
                    "Give each site a unique nonempty name of at most 128 bytes",
                ));
            }
            if entry.loads.len() > samples.len()
                || entry.loads.iter().any(|x| x.sample >= samples.len())
                || entry
                    .loads
                    .windows(2)
                    .any(|pair| pair[0].sample >= pair[1].sample)
            {
                return Err(invalid(
                    "Supply at most one load per sample in increasing order",
                ));
            }
            if let Address::Saved { site } = &entry.address {
                self.validate_site(site)?;
            }
        }
        checkpoint()?;
        let map = self.site_map(request.target)?;
        let mut collider = None;
        let mut alternatives = 0;
        let mut entries = Vec::new();
        let mut addresses = Vec::new();
        for entry in sites {
            checkpoint()?;
            let capture = match &entry.address {
                Address::Capture {
                    point_m,
                    uncertainty_m,
                } => {
                    if collider.is_none() {
                        collider = Some(self.collider(&samples[0].frame)?);
                    }
                    let found = collider
                        .as_ref()
                        .expect("acquisition pose")
                        .capture_site(*point_m, *uncertainty_m)?;
                    alternatives += found.alternatives.len();
                    if alternatives > 16384 {
                        return Err(Error::new(
                            "too_large",
                            "More than 16384 competing triangles in this request",
                            "Use a smaller batch or a verified rest address.",
                        ));
                    }
                    addresses.push(found.site.clone());
                    Some(found)
                }
                Address::Saved { site } => {
                    addresses.push((**site).clone());
                    None
                }
                Address::Inverse { mapping } => {
                    let Mapping::Mapped(owner) = mapping.as_ref() else {
                        return Err(invalid("An unsupported patch has no inverse"));
                    };
                    addresses.push(map.inverse(owner)?);
                    None
                }
            };
            entries.push((entry, capture));
        }
        drop(collider);
        checkpoint()?;
        let traces = map.trace_with(&addresses, samples, &mut checkpoint)?;
        let mut coverage: Vec<Coverage> = Vec::new();
        let mut results = Vec::new();
        for ((entry, capture), trace) in entries.into_iter().zip(traces) {
            checkpoint()?;
            let site = trace.site();
            let mapped = usize::from(matches!(trace.mapping(), Mapping::Mapped(_)));
            if let Some(row) = coverage.iter_mut().find(|c| c.region == site.region) {
                row.requested += 1;
                row.mapped += mapped;
            } else {
                coverage.push(Coverage {
                    region: site.region,
                    requested: 1,
                    mapped,
                });
            }
            let neighbours = map.seam_neighbours(site)?;
            let loads = entry
                .loads
                .iter()
                .map(|x| trace.transfer_load(self, x.sample, x.load))
                .collect::<Result<_>>()?;
            results.push(SiteResult {
                name: entry.name.clone(),
                capture,
                neighbours,
                trace,
                loads,
            });
        }
        Ok(SiteReport {
            schema: "frankenpeople.sites/1",
            target: request.target,
            coverage,
            sites: results,
        })
    }
}
