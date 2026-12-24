//! Correspondence for the joined skin before UV duplication. The nail
//! outline splits one parent into three children in two different draws.
use super::{MappedSite, Subpatch, Vertex};
use crate::{
    Body, Point, Result,
    math::{cross, dot},
    portrait::{JoinedSkin, joined_skin},
    site::{MaterialSite, invalid},
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const DRAWS: [&str; 2] = ["body", "nails"];

#[derive(Clone, Copy)]
struct Address {
    draw: usize,
    triangle: usize,
}

impl Address {
    fn at(self, barycentric: Point) -> Subpatch {
        Subpatch {
            mesh: DRAWS[self.draw].into(),
            triangle: self.triangle,
            barycentric,
        }
    }
}

struct Child {
    address: Address,
    /// Coordinates of the three child corners in the parent chart.
    columns: [Point; 3],
}

impl Child {
    fn at(&self, b: Point) -> Option<Subpatch> {
        let [p, q, r] = self.columns;
        // Cramer's rule in barycentric space. part_along keeps crossings
        // between 4% and 96% of an edge, even near the original corner.
        let det = dot(p, cross(q, r));
        let mut w = [
            dot(b, cross(q, r)),
            dot(b, cross(r, p)),
            dot(b, cross(p, q)),
        ];
        if w.iter().any(|&x| x < -32. * f64::EPSILON) {
            return None;
        }
        for x in &mut w {
            *x = x.max(0.) / det;
        }
        let sum = w.iter().sum::<f64>();
        Some(self.address.at(w.map(|x| x / sum)))
    }
}

pub(super) struct Joined {
    skin: JoinedSkin,
    direct: Vec<Option<Address>>,
    children: BTreeMap<usize, Vec<Child>>,
    pub(super) digest: String,
}

impl Joined {
    pub(super) fn new(body: &Body) -> Result<Self> {
        let skin = joined_skin(body)?;
        let n = body.vertices.len();
        let parents = body.triangles();
        let mut direct = vec![None; parents.len()];
        let mut children = BTreeMap::<usize, Vec<Child>>::new();
        let mut hash = Sha256::new();
        hash.update((skin.first_cut as u64).to_le_bytes());
        for cut in &skin.cuts {
            for i in cut.ends {
                hash.update(i.to_le_bytes());
            }
            hash.update(cut.fraction.to_le_bytes());
        }
        for (draw, stream) in skin.draws.iter().enumerate() {
            // Each draw is produced in source order. All children of a
            // split triangle stay consecutive within their respective draw.
            let mut source = 0;
            hash.update((stream.len() as u64).to_le_bytes());
            for (triangle, &ids) in stream.iter().enumerate() {
                for i in ids {
                    hash.update(i.to_le_bytes());
                }
                if ids
                    .iter()
                    .any(|&k| (n..skin.first_cut).contains(&(k as usize)))
                {
                    continue; // replacement head and collar
                }
                let owns = |face: &[u32; 3]| {
                    ids.iter().all(|&id| {
                        if let Some(k) = (id as usize).checked_sub(skin.first_cut) {
                            skin.cuts[k].ends.iter().all(|i| face.contains(i))
                        } else {
                            face.contains(&id)
                        }
                    })
                };
                while source < parents.len() && !owns(&parents[source]) {
                    source += 1;
                }
                let parent = parents
                    .get(source)
                    .ok_or_else(|| invalid("Joined surface changed the source order"))?;
                let address = Address { draw, triangle };
                if parent == &ids {
                    direct[source] = Some(address);
                    source += 1;
                    continue;
                }
                let columns = ids.map(|id| {
                    let weights = |i| parent.map(|j| if j == i { 1. } else { 0. });
                    if let Some(k) = (id as usize).checked_sub(skin.first_cut) {
                        let cut = &skin.cuts[k];
                        let [a, b] = cut.ends.map(weights);
                        crate::math::mix(a, b, cut.fraction)
                    } else {
                        weights(id)
                    }
                });
                let [p, q, r] = columns;
                if dot(p, cross(q, r)) <= 0. {
                    return Err(invalid("A child triangle reversed its source winding"));
                }
                children
                    .entry(source)
                    .or_default()
                    .push(Child { address, columns });
            }
        }
        if children
            .iter()
            .any(|(&i, v)| direct[i].is_some() || v.len() != 3)
        {
            return Err(invalid("Incomplete correspondence on a split nail edge"));
        }
        Ok(Self {
            skin,
            direct,
            children,
            digest: format!("{:x}", hash.finalize()),
        })
    }

    pub(super) fn locate(&self, site: &MaterialSite) -> Result<Vec<Subpatch>> {
        if let Some(address) = self.direct[site.triangle] {
            return Ok(vec![address.at(site.barycentric)]);
        }
        let Some(children) = self.children.get(&site.triangle) else {
            return Ok(vec![]);
        };
        let hits: Vec<_> = children
            .iter()
            .filter_map(|piece| piece.at(site.barycentric))
            .collect();
        if hits.is_empty() {
            return Err(invalid("A nail cut lost its source point"));
        }
        Ok(hits)
    }

    pub(super) fn vertices(&self, body: &Body, mapped: &MappedSite) -> [Vertex; 3] {
        let draw = usize::from(mapped.mesh == "nails");
        self.skin.draws[draw][mapped.triangle].map(|i| {
            if let Some(k) = (i as usize).checked_sub(self.skin.first_cut) {
                let cut = &self.skin.cuts[k];
                Vertex {
                    rest: cut.point_m,
                    skin: cut.skin,
                    corrected: None,
                }
            } else {
                Vertex::body(body, i, draw == 0)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EXAMPLE_ADULT,
        math::{dist, mix},
        parse,
        site::{Mapping, Target, blend},
    };

    #[test]
    fn cut_ownership_and_coordinates_survive_both_draws() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let map = body.site_map(Target::Person).unwrap();
        let super::super::IndexMap::Joined(joined) = &map.index else {
            panic!("missing joined map")
        };
        let mut seams = 0;
        for (&source, children) in &joined.children {
            let parent = body.triangles()[source].map(|i| body.vertices()[i as usize]);
            let mut area = 0.;
            for child in children {
                let [p, q, r] = child.columns;
                area += dot(p, cross(q, r));
                let barycentric = blend(child.columns, [0.5, 0.25, 0.25]);
                let address = body.material_site(source, barycentric, None).unwrap();
                let Mapping::Mapped(target) = map.forward(&address).unwrap() else {
                    panic!("unmapped cut")
                };
                assert_eq!(map.inverse(&target).unwrap(), address);
                let triangle = joined.vertices(&body, &target).map(|v| v.rest);
                assert!(
                    dist(
                        blend(parent, barycentric),
                        blend(triangle, target.barycentric)
                    ) < 1e-12
                );
                assert_eq!(target.mesh, DRAWS[child.address.draw]);
                assert_eq!(target.triangle, child.address.triangle);
                assert!(target.other_owners.is_empty());
                // The nail boundary has two inserted endpoints.
                if child.address.draw == 0 {
                    let ends: Vec<_> = child.columns.iter().filter(|p| !p.contains(&1.)).collect();
                    if let [a, b] = ends.as_slice() {
                        let edge = body
                            .material_site(source, mix(**a, **b, 0.5), None)
                            .unwrap();
                        let Mapping::Mapped(owner) = map.forward(&edge).unwrap() else {
                            panic!("lost seam")
                        };
                        assert_eq!(owner.mesh, "body");
                        assert_eq!(owner.other_owners.len(), 1);
                        assert_eq!(owner.other_owners[0].mesh, "nails");
                        assert_eq!(map.inverse(&owner).unwrap(), edge);
                        seams += 1;
                    }
                }
            }
            assert!((area - 1.).abs() < 1e-12);
        }
        assert!(seams > 0);
        assert_eq!(seams, joined.children.len());
    }
}
