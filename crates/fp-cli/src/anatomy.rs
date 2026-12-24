use crate::{
    args::Anatomy,
    artifact::{checkpoint, publish},
};
use asupersync::Cx;
use franken_people::{Body, Clip, Error, Result, Sample, atlas::*};
use serde_json::{Value, json};

const PACK: &[u8] = include_bytes!("../../../assets/anatomy.fpsolid");

fn usage(message: &str) -> Error {
    Error::new(
        "usage",
        message,
        "Use people anatomy --reference --search femur -o femur.obj or people anatomy --example adult --layer bone --overlay -o bones.glb.",
    )
}
pub(crate) fn run(a: &Anatomy, cx: &Cx, dry: bool) -> Result<Value> {
    let subject = a.subject.supplied();
    if a.reference && subject {
        return Err(usage(
            "Reference anatomy uses the source pose and dimensions.",
        ));
    }
    let posed = a.posture.given();
    if !subject && (posed || a.overlay || a.motion.is_some()) {
        return Err(usage(
            "A pose, animation or overlay requires a fitted person.",
        ));
    }
    if a.out.is_some() && (!subject && !a.reference || a.layer.is_empty() && a.search.is_empty()) {
        return Err(usage(
            "Export needs a subject or --reference, plus a part or layer. Use --layer all for the full atlas.",
        ));
    }
    if a.search.len() > 128 || a.layer.len() > 32 {
        return Err(usage("Use at most 128 terms and 32 layers."));
    }
    let atlas = Atlas::open(PACK)?;
    let layers = a.layer.iter().map(String::as_str).collect::<Vec<_>>();
    let terms = a.search.iter().map(String::as_str).collect::<Vec<_>>();
    let parts = atlas.select(&layers, &terms)?;
    let document = subject.then(|| a.subject.document()).transpose()?;
    let body = document.as_ref().map(|d| d.body()).transpose()?;
    let mut trace = Value::Null;
    let mut samples = Vec::new();
    if let (Some(b), Some(doc)) = (&body, &document) {
        if let Some(m) = a.motion.as_deref() {
            let fps = a.fps.unwrap_or(24);
            let (c, _) = Clip::named(b, m, a.seconds.unwrap_or(Clip::usual_s(m)), fps, None)?;
            let (s, r) = c.sample_with(b, fps, || checkpoint(cx))?;
            samples = s;
            trace = json!(r);
        } else {
            samples.push(Sample {
                time_s: 0.,
                frame: b.pose(&a.posture.evaluate(doc)?)?,
            });
        }
    }
    let reg = body.as_ref().map(Registration::new);
    let collider = match (&body, a.check_vertices) {
        (Some(b), Some(_)) => Some(b.collider(&samples[0].frame)?),
        (None, Some(_)) => return Err(usage("Checking vertices requires a fitted person.")),
        _ => None,
    };
    let mut records = Vec::new();
    for &p in parts.iter().skip(a.offset as usize).take(a.limit as usize) {
        checkpoint(cx)?;
        let mut record = json!(p);
        if a.detail {
            let mesh = atlas.mesh(&p.id)?;
            record["reference_bounds_m"] = json!(mesh.bounds_m());
            record["laterality"] = json!(p.laterality());
            if let (Some(r), Some(b)) = (&reg, &body) {
                let bindings = r.bind(p, &mesh);
                let mut joints = std::collections::BTreeSet::new();
                for point in &bindings {
                    for (&i, &w) in point.joints.iter().zip(&point.weights) {
                        if w > 0. {
                            joints.insert(&b.joints()[i as usize].name);
                        }
                    }
                }
                let mut current = mesh;
                current.vertices = r.pose(&bindings, &samples[0].frame)?;
                if let (Some(c), Some(k)) = (&collider, a.check_vertices) {
                    record["containment"] = json!(c.containment(&current.vertices, k as usize)?);
                }
                record["first_frame_bounds_m"] = json!(current.bounds_m());
                record["bound_joints"] = json!(joints);
            }
        }
        records.push(record);
    }
    let mut artifact = Value::Null;
    if let Some(path) = &a.out {
        let bytes = match path.extension().and_then(|x| x.to_str()) {
            Some("obj") if !a.overlay && samples.len() <= 1 => atlas
                .obj(
                    &parts,
                    body.as_ref().map(|b| (b, &samples[0].frame)),
                    || checkpoint(cx),
                )?
                .into_bytes(),
            Some("glb") => atlas.glb(
                &parts,
                body.as_ref().map(|b| (b, samples.as_slice())),
                a.overlay,
                || checkpoint(cx),
            )?,
            _ => {
                return Err(usage(
                    "Use .glb for an overlay or motion. Static anatomy supports .obj and .glb.",
                ));
            }
        };
        artifact = publish(cx, path, &bytes, dry)?;
    }
    let next = (a.offset as usize).saturating_add(records.len());
    let mut data = json!({
        "source":{"edition":"Sculta 2","credit":CREDIT,"license":LICENSE,"url":SOURCE,"sha256":ATLAS_SHA256,
             "elements":atlas.elements().len(),"groups":atlas.groups().len(),"layers":atlas.layers()},
        "registration":reg.as_ref().map(Registration::report),"id":body.as_ref().map(Body::person).map(|p|&p.id),
        "selection":{"count":parts.len(),"vertices":parts.iter().map(|p|p.vertices).sum::<usize>(),"triangles":parts.iter().map(|p|p.triangles).sum::<usize>()},
        "records":records,"offset":a.offset,"next_offset":(next<parts.len()).then_some(next),
        "space":if subject{"registered"}else{"reference"},"axes":"X left, Y posterior, Z up in metres. GLB maps to [X,Z,-Y].",
        "qualification":"Original Sculta studies. Coverage is partial and structures are schematic. No individual tissue mechanics or injury inference.",
        "motion":trace,"artifact":artifact
    });
    // The catalog alone has no person and no clip.
    if !samples.is_empty() {
        franken_people::add_playback(&mut data, &samples)?;
    }
    Ok(data)
}
