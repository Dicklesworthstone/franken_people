//! Serialize the fitted pose correction before skinning, using standard
//! glTF sparse morph targets. Omit channels that never engage in the clip.
use super::{Buffer, y_up};
use crate::{Body, JOINTS, Point, Sample, flexion::NAMES, math::sub};
use serde_json::{Value, json};

impl Buffer {
    pub(crate) fn sparse_delta(
        &mut self,
        deltas: impl Iterator<Item = Point>,
        count: usize,
        bounds: bool,
    ) -> usize {
        let mut indices = Vec::new();
        let mut values = Vec::new();
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for (i, d) in deltas.enumerate() {
            if d == [0.; 3] {
                continue;
            }
            indices.push(i as u32);
            for (k, t) in y_up(d).into_iter().enumerate() {
                let t = t as f32;
                values.extend_from_slice(&t.to_le_bytes());
                low[k] = low[k].min(t);
                high[k] = high[k].max(t);
            }
        }
        // Zero belongs in the bounds only when at least one row is implicit.
        if indices.len() < count {
            low = low.map(|x| x.min(0.));
            high = high.map(|x| x.max(0.));
        }
        // A shared morph channel can leave one whole primitive still. Keep
        // the target slot aligned with its weights. glTF requires a positive
        // sparse count, so store one exact zero instead of two empty views.
        if indices.is_empty() {
            indices.push(0);
            values.extend_from_slice(&[0; 12]);
        }
        let (component, bytes) = super::element_bytes(&indices, count);
        let ids = self.blob(&bytes);
        let data = self.blob(&values);
        let mut accessor = json!({"componentType":5126,"count":count,"type":"VEC3",
          "sparse":{"count":indices.len(),"indices":{"bufferView":ids,"componentType":component},
          "values":{"bufferView":data}}});
        if bounds {
            accessor["min"] = json!(low);
            accessor["max"] = json!(high);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }
}

impl Body {
    /// The fitted body and the optional atlas overlay both use mesh zero
    /// on the node immediately after the joints. Omit channels that never
    /// engage, including the entire neutral bind pose.
    pub(crate) fn write_flexion(&self, data: &mut Buffer, doc: &mut Value, samples: &[Sample]) {
        self.write_flexion_in(data, doc, samples, None);
    }

    /// `order` names the body point behind each point of mesh zero, when that mesh has an
    /// order of its own. Points without one never move.
    pub(crate) fn write_flexion_in(
        &self,
        data: &mut Buffer,
        doc: &mut Value,
        samples: &[Sample],
        order: Option<&[Option<usize>]>,
    ) {
        let frames: Vec<_> = samples
            .iter()
            .map(|s| self.envelope_weights(&s.frame))
            .collect();
        let active: Vec<_> = (0..NAMES.len())
            .filter(|&i| frames.iter().any(|f| f[i] != 0.))
            .collect();
        if active.is_empty() {
            return;
        }
        let count = order.map_or(self.vertices.len(), <[_]>::len);
        let mut directions = [None; NAMES.len()];
        self.normal_targets(&active, |channel, field| {
            let delta = |k: usize| match order {
                Some(from) => from[k].map_or([0.; 3], |i| field[i]),
                None => field[k],
            };
            directions[channel] = Some(data.sparse_delta((0..count).map(delta), count, false));
        });
        let gap = |k: usize, a: &[Point], b: &[Point]| match order {
            Some(from) => from[k].map_or([0.; 3], |i| sub(a[i], b[i])),
            None => sub(a[k], b[k]),
        };
        let mut targets = Vec::new();
        let mut names = Vec::new();
        for &i in &active {
            let mut basis = [0.; NAMES.len()];
            basis[i] = 1.;
            let bent = self.envelope_bind(basis);
            let positions = data.sparse_delta(
                (0..count).map(|k| gap(k, &bent, &self.vertices)),
                count,
                true,
            );
            let directions = directions[i].expect("normal field for each active position target");
            targets.push(json!({"POSITION":positions,"NORMAL":directions}));
            names.push(NAMES[i]);
        }
        let mesh = &mut doc["meshes"][0];
        mesh["primitives"][0]["targets"] = json!(targets);
        mesh["extras"]["targetNames"] = json!(names);
        mesh["weights"] = json!(active.iter().map(|&i| frames[0][i]).collect::<Vec<_>>());
        if frames.len() > 1 && frames.windows(2).any(|w| w[0] != w[1]) {
            let output = data.floats(
                frames
                    .iter()
                    .flat_map(|f| active.iter().map(move |&i| [f[i]])),
                "SCALAR",
                false,
                false,
            );
            super::extra_channel(doc, JOINTS, "weights", output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, Pose, Weights, parse};

    #[test]
    fn sparse_bounds_distinguish_no_motion_from_motion_of_every_row() {
        let mut data = Buffer::default();
        let still = data.sparse_delta([[0.; 3]; 2].into_iter(), 2, true);
        let a = &data.accessors[still];
        assert_eq!(a["count"], 2);
        assert_eq!(a["sparse"]["count"], 1);
        assert_eq!(a["min"], json!([0., 0., 0.]));
        assert_eq!(a["max"], a["min"]);
        assert_eq!(data.bin, [0; 16]);
        for (first, low, high) in [
            ([1., 1., 1.], [1., 1., -2.], [2., 2., -1.]),
            ([0., 0., 0.], [0., 0., -2.], [2., 2., 0.]),
        ] {
            let i = data.sparse_delta([first, [2.; 3]].into_iter(), 2, true);
            assert_eq!(data.accessors[i]["min"], json!(low));
            assert_eq!(data.accessors[i]["max"], json!(high));
        }
    }

    #[test]
    fn index_width_keeps_the_last_vertex_and_aligns_the_following_values() {
        let (kind, narrow) = super::super::element_bytes(&[0, 258, 65534], 65535);
        assert_eq!(kind, 5123);
        assert_eq!(narrow, [0, 0, 2, 1, 254, 255]);
        for corner in [65535, 65536] {
            let (kind, wide) = super::super::element_bytes(&[0, corner, 1], corner as usize + 1);
            assert_eq!(kind, 5125);
            assert_eq!(wide.len(), 12);
            assert_eq!(wide[4..8], corner.to_le_bytes());
        }
        let mut data = Buffer::default();
        let mut shifts = vec![[0.; 3]; 65535];
        shifts[65534][0] = 1.;
        let i = data.sparse_delta(shifts.into_iter(), 65535, true);
        let rows = &data.accessors[i]["sparse"];
        assert_eq!(rows["indices"]["componentType"], 5123);
        assert_eq!(rows["count"], 1);
        assert_eq!(data.views[0]["byteLength"], 2);
        assert_eq!(data.views[1]["byteOffset"], 4);
        assert_eq!(data.bin[..4], [254, 255, 0, 0]);
        assert_eq!(data.bin[4..8], 1_f32.to_le_bytes());
    }

    #[test]
    fn sparse_rows_do_not_wrap_above_the_first_65536_vertices() {
        // The standard hip and knee targets can live low in the vertex
        // stream. Exercise the boundary even if the atlas order changes.
        let mut data = Buffer::default();
        let count = 65540;
        let deltas = (0..count).map(|i| match i {
            1 | 65535 | 65536 | 65539 => [0.002, 0., 0.],
            _ => [0.; 3],
        });
        let index = data.sparse_delta(deltas, count, true);
        let sparse = &data.accessors[index]["sparse"];
        assert_eq!(sparse["count"], 4);
        assert_eq!(sparse["indices"]["componentType"], 5125);
        let view = &data.views[sparse["indices"]["bufferView"].as_u64().unwrap() as usize];
        let offset = view["byteOffset"].as_u64().unwrap() as usize;
        let size = view["byteLength"].as_u64().unwrap() as usize;
        assert_eq!(size, 16);
        let (words, tail) = data.bin[offset..offset + size].as_chunks::<4>();
        assert!(tail.is_empty());
        let decoded: Vec<_> = words.iter().copied().map(u32::from_le_bytes).collect();
        assert_eq!(decoded, [1, 65535, 65536, 65539]);
    }

    fn document(glb: &[u8]) -> Value {
        let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&glb[20..20 + length]).unwrap()
    }

    #[test]
    fn a_partial_turn_has_bounded_weights_and_an_arc_correction() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut pose = Pose::default();
        for side in ["left", "right"] {
            pose.set(&format!("{side}.abduct"), 15.).unwrap();
        }
        pose.set("left.pronate", 40.).unwrap();
        let frame = body.pose(&pose).unwrap();
        let single = document(&body.posed_glb(&frame).unwrap());
        let mesh = &single["meshes"][0];
        let targets = &mesh["primitives"][0]["targets"];
        let names = &mesh["extras"]["targetNames"];
        assert_eq!(names, &json!(["StraightRollPos.L", "StraightRollArc.L"]));
        let turn = 20_f64.to_radians();
        let swing = turn.sin() / (2. * turn).sin();
        let shrink = (1. - turn.cos()) / (1. - (2. * turn).cos());
        for (i, expected) in [swing, swing - shrink].into_iter().enumerate() {
            let weight = mesh["weights"][i].as_f64().unwrap();
            assert!((0.0..=1.0).contains(&weight));
            assert!((weight - expected).abs() < 1e-6);
        }
        for i in 0..2 {
            for field in ["POSITION", "NORMAL"] {
                let index = targets[i][field].as_u64().unwrap() as usize;
                assert!(
                    single["accessors"][index]["sparse"]["count"]
                        .as_u64()
                        .unwrap()
                        > 1
                );
            }
        }
    }

    #[test]
    fn export_omits_inactive_channels_and_tracks_the_correct_side() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let rest = b.bind_frame();
        let neutral = document(&b.posed_glb(&rest).unwrap());
        assert!(
            neutral["meshes"][0]["primitives"][0]
                .get("targets")
                .is_none()
        );
        let mut p = Pose::default();
        p.set("right.knee", 60.).unwrap();
        // Arms that hang straight down touch the flanks.
        p.set("left.abduct", 15.).unwrap();
        p.set("right.abduct", 15.).unwrap();
        let bent = b.pose(&p).unwrap();
        let single = document(&b.posed_glb(&bent).unwrap());
        assert!(single.get("animations").is_none());
        assert!((single["meshes"][0]["weights"][0].as_f64().unwrap() - 0.5).abs() < 1e-12);
        let keys = [
            Sample {
                time_s: 0.,
                frame: rest,
            },
            Sample {
                time_s: 1.,
                frame: bent,
            },
        ];
        let moving = document(&b.glb(&keys, Weights::All).unwrap());
        let mesh = &moving["meshes"][0];
        assert_eq!(mesh["extras"]["targetNames"], json!(["Knee.R"]));
        assert_eq!(mesh["weights"], json!([0.]));
        let target = &mesh["primitives"][0]["targets"][0];
        for kind in ["POSITION", "NORMAL"] {
            let a = &moving["accessors"][target[kind].as_u64().unwrap() as usize];
            let count = a["sparse"]["count"].as_u64().unwrap() as usize;
            assert_eq!(a["sparse"]["indices"]["componentType"], 5125);
            assert!((1..b.vertices().len()).contains(&count));
            assert_eq!(a["count"], b.vertices().len());
        }
        let animation = &moving["animations"][0];
        let channels: Vec<_> = animation["channels"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["target"]["path"] == "weights")
            .collect();
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0]["target"]["node"], JOINTS);
        let sampler = &animation["samplers"][channels[0]["sampler"].as_u64().unwrap() as usize];
        assert_eq!(sampler["input"], animation["samplers"][0]["input"]);
        assert_eq!(
            moving["accessors"][sampler["output"].as_u64().unwrap() as usize]["count"],
            keys.len()
        );
    }
}
