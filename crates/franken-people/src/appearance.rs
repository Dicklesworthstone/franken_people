//! Presentation is separate from the measured body and does not change physical identity.
use crate::{Body, Error, Point, Result, Sex, math::*};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Hair {
    #[default]
    Auto,
    Crop,
    Bob,
    Ponytail,
    Coils,
    None,
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Light,
    #[default]
    Warm,
    Brown,
    Deep,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Suit {
    #[default]
    Lagoon,
    Sienna,
    Cobalt,
    Graphite,
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub hair: Hair,
    pub tone: Tone,
    pub suit: Suit,
}

impl Appearance {
    pub(crate) fn skin(self) -> [u8; 3] {
        match self.tone {
            Tone::Light => [239, 196, 168],
            Tone::Warm => [202, 144, 108],
            Tone::Brown => [150, 93, 64],
            Tone::Deep => [100, 62, 47],
        }
    }
    pub(crate) fn jersey(self) -> [u8; 3] {
        match self.suit {
            Suit::Lagoon => [21, 119, 123],
            Suit::Sienna => [191, 71, 44],
            Suit::Cobalt => [51, 87, 166],
            Suit::Graphite => [64, 71, 82],
        }
    }
}

const PACK: &[u8] = include_bytes!("../../../assets/features.fpstyle");
const HASH: &str = "83717fc5def983b778498855f178f96709895fa3a3e219f3f668a6f2fd80c1b3";
#[derive(Deserialize)]
struct Mapping {
    vertices: [usize; 3],
    weights: Point,
    offset: Point,
}
#[derive(Deserialize)]
struct Vertex {
    mapping: Mapping,
    uv: [f64; 2],
}
#[derive(Deserialize)]
struct Part {
    name: String,
    scale: [(usize, usize, f64); 3],
    vertices: Vec<Vertex>,
    triangles: Vec<[u16; 3]>,
}
struct Feature {
    part: Part,
    image: Vec<u8>,
}

// These pinned textures use eight-bit RGBA. glTF base colors are sRGB.
// Copy only critical PNG chunks, without the source editor's display profile
// or private text chunks. The compressed texels themselves stay identical.
fn texture(png: &[u8]) -> Result<Vec<u8>> {
    let (magic, mut input) = png.split_at_checked(8).ok_or_else(invalid)?;
    let mut data = magic.to_vec();
    while !input.is_empty() {
        let len =
            u32::from_be_bytes(input.first_chunk::<4>().copied().ok_or_else(invalid)?) as usize;
        let (chunk, stop) = input
            .split_at_checked(len.checked_add(12).ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        if chunk[4].is_ascii_uppercase() {
            data.extend_from_slice(chunk);
        }
        input = stop;
    }
    Ok(data)
}

fn invalid() -> Error {
    Error::new(
        "asset",
        "A head attachment failed verification",
        "Rebuild assets/features.fpstyle with tools/build_features.py.",
    )
}

fn attachments() -> Result<&'static [Feature]> {
    static DATA: OnceLock<Result<Vec<Feature>>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            if !PACK.starts_with(b"FPSTYLE1") || crate::digest(PACK) != HASH {
                return Err(invalid());
            }
            let mut rest = &PACK[8..];
            let mut items = Vec::new();
            for name in [
                "short01",
                "bob02",
                "afro01",
                "eyebrow001",
                "ponytail01",
                "eyelashes01",
            ] {
                let (lengths, data) = rest.split_at_checked(8).ok_or_else(invalid)?;
                let n =
                    u32::from_le_bytes(lengths[..4].try_into().map_err(|_| invalid())?) as usize;
                let m =
                    u32::from_le_bytes(lengths[4..].try_into().map_err(|_| invalid())?) as usize;
                let (json, data) = data.split_at_checked(n).ok_or_else(invalid)?;
                let (image, remaining) = data.split_at_checked(m).ok_or_else(invalid)?;
                rest = remaining;
                let part: Part = serde_json::from_slice(json).map_err(|_| invalid())?;
                if part.name != name
                    || part.vertices.is_empty()
                    || part
                        .scale
                        .iter()
                        .any(|&(a, b, s)| a >= crate::VERTICES || b >= crate::VERTICES || s <= 0.)
                    || part
                        .vertices
                        .iter()
                        .any(|v| v.mapping.vertices.iter().any(|&idx| idx >= crate::VERTICES))
                    || part
                        .triangles
                        .iter()
                        .flatten()
                        .any(|&i| i as usize >= part.vertices.len())
                    || !image.starts_with(b"\x89PNG")
                {
                    return Err(invalid());
                }
                items.push(Feature {
                    part,
                    image: texture(image)?,
                });
            }
            if !rest.is_empty() {
                return Err(invalid());
            }
            Ok(items)
        })
        .as_ref()
        .map_err(Clone::clone)?;
    Ok(data)
}

pub(crate) struct Attachment {
    pub(crate) name: &'static str,
    pub(crate) vertices: Vec<Point>,
    pub(crate) uv: Vec<[f64; 2]>,
    pub(crate) faces: &'static [[u16; 3]],
    pub(crate) texture: &'static [u8],
}

impl Body {
    pub fn with_appearance(mut self, style: Appearance) -> Self {
        self.appearance = style;
        self
    }
    pub fn appearance(&self) -> Appearance {
        self.appearance
    }

    pub(crate) fn head_parts(&self) -> Result<Vec<Attachment>> {
        let data = attachments()?;
        let hair = match self.appearance.hair {
            Hair::Auto => Some(if self.person().request.sex == Sex::Female {
                4
            } else {
                0
            }),
            Hair::Crop => Some(0),
            Hair::Bob => Some(1),
            Hair::Ponytail => Some(4),
            Hair::Coils => Some(2),
            Hair::None => None,
        };
        let mut output = Vec::new();
        for i in hair.into_iter().chain([3, 5]) {
            let f = &data[i];
            let v = self.vertices();
            let scale: Point = std::array::from_fn(|axis| {
                let (a, b, s) = f.part.scale[axis];
                (v[a][axis] - v[b][axis]).abs() / s
            });
            let vertices = f
                .part
                .vertices
                .iter()
                .map(|p| {
                    let m = &p.mapping;
                    let mut anchor = [0.; 3];
                    for j in 0..3 {
                        anchor = add(anchor, mul(v[m.vertices[j]], m.weights[j]));
                    }
                    let offset = std::array::from_fn(|j| scale[j] * m.offset[j]);
                    sub(add(anchor, offset), self.joints[103].head_m)
                })
                .collect();
            output.push(Attachment {
                name: &f.part.name,
                vertices,
                uv: f.part.vertices.iter().map(|x| x.uv).collect(),
                faces: &f.part.triangles,
                texture: &f.image,
            });
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, parse};
    #[test]
    fn attachments_fit_heads() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            for style in [
                Hair::Bob,
                Hair::Ponytail,
                Hair::Crop,
                Hair::Coils,
                Hair::None,
            ] {
                let body = Body::fit(&parse(desc).unwrap())
                    .unwrap()
                    .with_appearance(Appearance {
                        hair: style,
                        ..Appearance::default()
                    });
                let parts = body.head_parts().unwrap();
                assert_eq!(parts.len(), if style == Hair::None { 2 } else { 3 });
                for p in parts {
                    assert!(p.vertices.iter().all(|&v| length(v) < 0.38));
                    assert_eq!(p.vertices.len(), p.uv.len());
                }
            }
        }
    }
}
