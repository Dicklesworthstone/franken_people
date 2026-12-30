//! Close-up study of the same neutral Sculta head, with original PBR maps.
//! Mouth, eye, ear and eyelid motion remain subject to separate validation.
mod areola;
mod atlas;
mod detail;
mod express;
mod hair;
mod lake;
mod limbs;
mod mesh;
mod micro;
pub(crate) use micro::noise;
mod pack;
mod person;
mod pigment;
mod sway;
mod visage;
mod wet;

use crate::{
    Body, Error, JOINTS, Point, Result, Sample, Side,
    gltf::{Buffer, animation, joint_nodes, validate_samples},
};
pub use pack::PORTRAIT_SHA256;
use serde_json::{Value, json};

/// Index of the hair in the list below.
const HAIR: usize = 5;
/// Texels along one side of a sheet of skin, as many as FrankenThreeD takes. A browser paints on
/// one thread, and tests look at small ones.
const SHEET: usize = if cfg!(test) {
    512
} else if cfg!(target_arch = "wasm32") {
    1024
} else {
    4096
};

fn materials(hair: f64, glow: Point) -> Value {
    json!([
        {"name":"Epidermis","pbrMetallicRoughness":{"baseColorTexture":{"index":2,"texCoord":1},
          "metallicRoughnessTexture":{"index":0},"metallicFactor":0.,"roughnessFactor":1.},
          // The relief holds the true slope of the skin's heights, so it is drawn at full scale.
          "normalTexture":{"index":3,"texCoord":1},
          // The alpha of the relief scales the specular reflectance by region. See `atlas::GLOSS_TOP`.
          "extensions":{"KHR_materials_ior":{"ior":1.397},"KHR_materials_specular":{
            "specularTexture":{"index":3,"texCoord":1},"specularColorFactor":[atlas::GLOSS_TOP, atlas::GLOSS_TOP, atlas::GLOSS_TOP]}},
          // Red light fades to 1/e in 1.8 mm of skin. Without a shadow map a body counts as thick.
          "extras":{"fpThicknessM":0.1,"fpAttenuationM":0.0018,"fpAttenuationColor":glow}},
        // The tear film is the one surface that mirrors. A clear coat over it would mirror the lamps
        // twice and grey the pupil.
        {"name":"Corneal film and sclera","pbrMetallicRoughness":{"baseColorTexture":{"index":1},"metallicFactor":0.,"roughnessFactor":0.115},
          "extensions":{"KHR_materials_ior":{"ior":1.376}}},
        // Colour follows the two banks. Let the single wet interface catch the light.
        {"name":"Lacrimal caruncle","pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":0.225},
          "extensions":{"KHR_materials_ior":{"ior":1.336}}},
        {"name":"Tear meniscus","pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":0.077},
          "extensions":{"KHR_materials_ior":{"ior":1.336}}},
        {"name":"Crown enamel","pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":0.285},
          "extensions":{"KHR_materials_ior":{"ior":1.56},"KHR_materials_clearcoat":{"clearcoatFactor":0.23,"clearcoatRoughnessFactor":0.138}}},
        {"name":"Hair","doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":hair}}
    ])
}

fn head_part() -> Result<&'static pack::Part> {
    pack::parts()?
        .iter()
        .find(|p| p.sections[0].name == "face")
        .ok_or_else(|| {
            Error::new(
                "portrait_data",
                "The portrait has no face.",
                "Rebuild the Sculta portrait and verify its receipt.",
            )
        })
}

/// The shader seams duplicate vertices but keep each triangle's order.
pub(crate) struct JoinedSkin {
    pub draws: [Vec<[u32; 3]>; 2],
    pub first_cut: usize,
    pub cuts: Vec<NailCut>,
}

pub(crate) struct NailCut {
    pub ends: [u32; 2],
    pub fraction: f64,
    pub point_m: Point,
    pub skin: ([u8; 4], [f64; 4]),
}

pub(crate) fn joined_skin(body: &Body) -> Result<JoinedSkin> {
    let head = head_part()?;
    Ok(person::Weld::new(body, head).addresses(body, head))
}

impl Body {
    /// Export the isolated head, cervical region and shoulder transition. The
    /// neutral inspection body and this study share the fitted kinematic rig.
    pub fn portrait_glb(&self, samples: &[Sample]) -> Result<Vec<u8>> {
        self.figure(samples, false, SHEET)
    }

    /// Export the whole person: the posable body with the detailed head, eyes, teeth, hair
    /// and skin of the study welded to it. Knees and hips keep their pose correctives.
    pub fn person_glb(&self, samples: &[Sample]) -> Result<Vec<u8>> {
        self.figure(samples, true, SHEET)
    }

    fn figure(&self, samples: &[Sample], whole: bool, sheet: usize) -> Result<Vec<u8>> {
        validate_samples(self, samples)?;
        let parts = pack::parts()?;
        let head = head_part()?;
        let face = whole.then_some(head);
        let weld = face.map(|f| person::Weld::new(self, f));
        let skin = pigment::Skin::new(self);
        let acting = express::Acting::new(self, head, samples);
        // Node, mesh and shapes of everything that a facial action moves.
        let mut shaped = Vec::new();
        let growth = hair::Growth::new(self);
        let (pieces, [colour, relief]) =
            visage::Visage::new(self, &growth).paint(head, whole, sheet)?;
        let mut b = Buffer::default();
        let mut nodes = joint_nodes(self, &samples[0].frame);
        let mut meshes = Vec::new();
        let mut skins = vec![
            json!({"name":"Fitted rig","inverseBindMatrices":self.inverse_binds(&mut b),
            "skeleton":0,"joints":(0..JOINTS).collect::<Vec<_>>()}),
        ];
        let mut roots = vec![0];
        let mut clip = (samples.len() > 1).then(|| animation(&mut b, samples));
        // The pose correctives act on mesh zero, on the node after the joints.
        let mut order = Vec::new();
        let mut sheets = None;
        if let (Some(weld), Some(face)) = (&weld, face) {
            let person::Drawn {
                primitive,
                order: from,
                images,
            } = weld.body(self, face, &skin, sheet, &mut b)?;
            (order, sheets) = (from, images);
            roots.push(nodes.len());
            nodes.push(json!({"name":"FrankenPeople / surface","skin":0,"mesh":0}));
            meshes.push(json!({"name":"body","primitives":[primitive]}));
            if let Some(primitive) = weld.nails(self, face, &mut b) {
                roots.push(nodes.len());
                nodes.push(json!({"name":"FrankenPeople / nails","skin":0,"mesh":meshes.len()}));
                meshes.push(json!({"name":"nails","primitives":[primitive]}));
            }
        }
        let mut hair = None;
        let mut face_bends = Vec::new();
        for part in parts {
            let lift = lake::lift(self, part, samples)?;
            let look = mesh::Look {
                lift: lift.as_ref(),
                face_bends: &face_bends,
                skin: &skin,
                growth: &growth,
                weld: weld.as_ref(),
                acting: acting.as_ref(),
                sheet: &pieces,
            };
            let drawn = mesh::primitives(self, part, &look, &mut b);
            if std::ptr::eq(part, head) {
                // Lashes and wet margins share the final fitted facial shapes.
                let motion = acting.as_ref().map(|a| (a, drawn.bends.as_slice()));
                hair = hair::primitive(self, parts, &growth, motion, HAIR, &mut b);
                face_bends = drawn.bends;
            }
            for (name, primitive, shapes) in drawn.sections {
                shaped.push(([nodes.len(), meshes.len()], shapes));
                roots.push(nodes.len());
                nodes.push(
                    json!({"name":format!("Portrait / {name}"),"skin":0,"mesh":meshes.len()}),
                );
                meshes.push(json!({"name":name,"primitives":[primitive]}));
            }
        }
        if let Some(hair::Drawn { fixed, moving }) = hair {
            if let Some((primitive, shapes)) = moving {
                shaped.push(([nodes.len(), meshes.len()], shapes));
                roots.push(nodes.len());
                nodes.push(
                    json!({"name":"Portrait / brows and lashes","skin":0,"mesh":meshes.len()}),
                );
                meshes.push(json!({"name":"brows","primitives":[primitive]}));
            }
            if let Some((primitive, sway)) = fixed {
                // Loose hair hangs from joints of its own.
                if sway.joints() > 0 {
                    let turns = sway.swing(self, samples);
                    let first = sway.attach(self, &turns, &mut nodes);
                    skins.push(sway.skin(self, first, &mut b));
                    if let Some(clip) = &mut clip {
                        sway.animate(&turns, first, clip, &mut b);
                    }
                }
                roots.push(nodes.len());
                nodes.push(
                    json!({"name":"Portrait / hair","skin":skins.len() - 1,"mesh":meshes.len()}),
                );
                meshes.push(json!({"name":"hair","primitives":[primitive]}));
            }
        }
        let mut images = Vec::new();
        let mut textures = Vec::new();
        let mut maps = vec![
            ("Oil", micro::oil()?),
            ("Left iris and sclera", micro::iris(self, Side::Left)?),
            ("Face colour", colour),
            ("Face relief", relief),
        ];
        let sheeted = sheets.is_some();
        if let Some([colour, relief]) = sheets {
            debug_assert_eq!(maps.len(), person::SHEET);
            maps.extend([("Body colour", colour), ("Body relief", relief)]);
        }
        // Keep the existing body and face sheets in their original slots.
        let right_chart = maps.len();
        maps.push(("Right iris and sclera", micro::iris(self, Side::Right)?));
        for (name, map) in maps {
            let view = b.blob(&map);
            textures.push(json!({"sampler":0,"source":images.len()}));
            images.push(json!({"name":name,"mimeType":"image/png","bufferView":view}));
        }
        let mut doc = json!({
            "asset":{"version":"2.0","generator":"FrankenPeople","extras":{"id":self.person().id,
                "model":self.report().model,"shapeBasis":self.report().basis_sha256,
                "portrait":PORTRAIT_SHA256,"appearance":self.appearance,"hair":growth.style,
                "irisChart":"frankenpeople.iris/1",
                "source":"Original Sculta construction and procedural materials"}},
            "extensionsUsed":["KHR_materials_ior","KHR_materials_clearcoat","KHR_materials_specular"],
            "scene":0,"scenes":[{"nodes":roots}],"nodes":nodes,"meshes":meshes,
            "skins":skins,
            "textures":textures,"images":images,"samplers":[{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}],
            "materials":materials(growth.roughness(), limbs::glow(self.appearance.tone))
        });
        if whole {
            let list = doc["materials"].as_array_mut().unwrap();
            debug_assert_eq!(list.len(), person::LAST);
            list.push(person::last_material(self));
            if sheeted {
                // The skin of the face, with a colour and a relief of its own.
                let mut skin = list[pigment::Surface::Face.material()].clone();
                let on_sheet = |index: usize| json!({"index":index,"texCoord":1});
                skin["name"] = json!("Body skin");
                skin["pbrMetallicRoughness"]["baseColorTexture"] = on_sheet(person::SHEET);
                skin["normalTexture"] = on_sheet(person::SHEET + 1);
                skin["extensions"]["KHR_materials_specular"]["specularTexture"] =
                    on_sheet(person::SHEET + 1);
                debug_assert_eq!(list.len(), person::SKIN);
                list.push(skin);
            }
        }
        // Both globes keep the same 32 mm coordinates, optics and rigid
        // joints. Only the colour chart differs. Add the second material
        // after any nails or body skin so their indices stay put.
        let list = doc["materials"].as_array_mut().unwrap();
        let mut iris = list[pigment::Surface::Globe.material()].clone();
        iris["pbrMetallicRoughness"]["baseColorTexture"]["index"] = json!(right_chart);
        let right = list.len();
        list.push(iris);
        for mesh in doc["meshes"].as_array_mut().unwrap() {
            if mesh["name"] == "globe_R" {
                mesh["primitives"][0]["material"] = json!(right);
            }
        }
        if let Some(clip) = clip {
            doc["animations"] = json!([clip]);
        }
        if whole {
            self.write_flexion_in(&mut b, &mut doc, samples, Some(&order));
        }
        for (place, shapes) in &shaped {
            shapes.attach(&mut doc, *place, samples, &mut b);
        }
        crate::add_playback(&mut doc["asset"]["extras"], samples)?;
        b.pack(doc)
    }
}
