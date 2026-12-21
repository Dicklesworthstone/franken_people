//! An opaque practice suit, boots and fitted facial materials.
//! Use the neutral surface to parameterize the texture once per subject.
//! The same UVs move with the skinned mesh in every frame.
use crate::{Appearance, Body, Error, Frame, Result, math::*};
use std::fmt::Write;

impl Body {
    pub(crate) fn suit_uv(&self) -> Vec<[f64; 2]> {
        let h = self.report.height_m;
        let neck = self.joints[100].head_m[2];
        let belt = self.joints[42].head_m[2] - 0.010 * h;
        let eyes = self.joints[143].head_m[0].abs();
        self.vertices
            .iter()
            .zip(self.skin())
            .map(|(&p, w)| {
                let j = w.joints[0] as usize;
                let side = usize::from(p[0] < 0.);
                let wrist = self.joints[54 + 26 * side].head_m;
                let elbow = self.joints[52 + 26 * side].head_m;
                let ankle = self.joints[6 + 20 * side].head_m;
                let u = 0.225 + (1.35 * p[0].abs() / h).min(0.21);
                let z = p[2];
                if j == 143 || j == 148 {
                    let delta = sub(p, self.joints[j].head_m);
                    return [
                        0.87 + (0.17 * delta[0] / eyes).clamp(-0.1, 0.1),
                        0.5 - (0.17 * delta[2] / eyes).clamp(-0.11, 0.11),
                    ];
                }
                if (50..=73).contains(&j) || (76..=99).contains(&j) {
                    let t = dot(sub(p, wrist), unit(sub(elbow, wrist))) / h;
                    // Both sides of the shoulder seam stay in the same jersey colour.
                    if t > 0.135 {
                        return [0.53, 0.685];
                    }
                    return [0.60, (0.755 - 1.4 * t).clamp(0.59, 0.90)];
                }
                if j >= 103 {
                    return [0.23, 0.86];
                }
                let v = if z < belt {
                    let ground = ankle[2] + 0.012 * h;
                    0.075 + 0.405 * (z - ground) / (belt - ground)
                } else {
                    let opening = neck + 0.002 * h + 0.33 * p[0].abs();
                    0.48 + 0.27 * (z - belt) / (opening - belt)
                };
                [u, v.clamp(0.01, 0.88)]
            })
            .collect()
    }

    pub(crate) fn modulation(&self) -> Vec<Point> {
        const MASKS: &[u8; 6 * crate::VERTICES] = include_bytes!("../../../assets/palette.fpmasks");
        MASKS
            .as_chunks::<6>()
            .0
            .iter()
            .zip(self.skin())
            .map(|(m, w)| {
                if (112..=122).contains(&w.joints[0]) {
                    return [0.41, 0.18, 0.22];
                }
                let [lip, mouth, eye, ear, nail, _] = m.map(|v| f64::from(v) / 255.);
                let mut c = mix([1.; 3], [0.97, 0.79, 0.75], ear);
                c = mix(c, [0.75, 0.56, 0.52], eye);
                c = mix(c, [0.27, 0.11, 0.12], mouth);
                c = mix(c, [0.92, 0.47, 0.57], lip);
                mix(c, [1., 0.95, 0.97], nail)
            })
            .collect()
    }

    /// Sample the GLB material at the original vertices for plain OBJ exchange.
    pub fn surface_colors(&self) -> Vec<[u8; 3]> {
        self.suit_uv()
            .into_iter()
            .zip(self.modulation())
            .map(|(uv, m)| {
                let c = self.appearance.texel(uv);
                std::array::from_fn(|i| (m[i].sqrt() * f64::from(c[i])).round() as u8)
            })
            .collect()
    }

    pub fn obj(&self, frame: &Frame) -> Result<String> {
        let v = self.skin_frame(frame)?;
        let ns = normals(&v, self.triangles());
        let colors = self.surface_colors();
        let mut out = String::with_capacity(2_500_000);
        writeln!(
            out,
            "# FrankenPeople {}\n# metres, +X anatomical left, -Y anterior, +Z up\no practice_suit",
            self.person.id
        )
        .expect("writing a String");
        for ([x, y, z], c) in v.into_iter().zip(colors) {
            let [r, g, b] = c.map(|b| f64::from(b) / 255.);
            writeln!(out, "v {x:.8} {y:.8} {z:.8} {r:.5} {g:.5} {b:.5}").expect("writing a String");
        }
        for [x, y, z] in ns {
            writeln!(out, "vn {x:.8} {y:.8} {z:.8}").expect("writing a String");
        }
        for &[a, b, c] in self.triangles() {
            let [a, b, c] = [a + 1, b + 1, c + 1];
            writeln!(out, "f {a}//{a} {b}//{b} {c}//{c}").expect("writing a String");
        }
        Ok(out)
    }
}

impl Appearance {
    fn texel(self, [u, v]: [f64; 2]) -> [u8; 3] {
        let gold = [242, 155, 61];
        let ink = [31, 44, 64];
        let piping = [230, 229, 207];
        let jersey = self.jersey();
        if u > 0.73 {
            let x = u - 0.87;
            let y = v - 0.5;
            let r = x.hypot(y);
            if (x + 0.009).hypot(y + 0.012) < 0.004 {
                return [252, 247, 228];
            }
            if r < 0.015 {
                return [20, 17, 18];
            }
            if r < 0.032 {
                let light = 0.85 + 0.15 * (y.atan2(x) * 19.).cos() + y * 5.;
                return [101., 69., 42.].map(|c| (c * light) as u8);
            }
            if r < 0.037 {
                return [42, 34, 30];
            }
            return [235, 223, 208];
        }
        if v > 0.75 {
            return self.skin();
        }
        if v > 0.746 {
            return gold;
        }
        if v > 0.724 {
            return ink;
        }
        if u > 0.485 {
            return if v > 0.704 {
                jersey.map(|c| (0.71 * f64::from(c)) as u8)
            } else {
                jersey
            };
        }
        let x = (u - 0.225).abs();
        if v > 0.499 {
            let band = v - 0.17 * x;
            if (0.577..0.584).contains(&band) && x < 0.174 {
                return piping;
            }
            if v < 0.566 + 0.17 * x && x < 0.158 {
                return jersey.map(|c| (0.78 * f64::from(c)) as u8);
            }
            if (0.157..0.162).contains(&x) && v < 0.575 {
                return gold;
            }
            return jersey;
        }
        if v > 0.492 {
            return gold;
        }
        if v > 0.474 {
            return [21, 31, 50];
        }
        if v > 0.078 {
            return ink;
        }
        if v > 0.071 {
            return gold;
        }
        if v > 0.051 {
            return [48, 68, 87];
        }
        [25, 34, 46]
    }
    pub(crate) fn suit_texture(self) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        const N: u32 = 512;
        let texels = (0..N * N)
            .flat_map(|i| {
                self.texel([
                    (f64::from(i % N) + 0.5) / f64::from(N),
                    (f64::from(i / N) + 0.5) / f64::from(N),
                ])
            })
            .collect::<Vec<_>>();
        {
            let mut png = png::Encoder::new(&mut data, N, N);
            png.set_color(png::ColorType::Rgb);
            png.set_depth(png::BitDepth::Eight);
            png.set_compression(png::Compression::Fast);
            let failure =
                |e: png::EncodingError| Error::new("texture", e.to_string(), "Try OBJ export.");
            let mut writer = png.write_header().map_err(failure)?;
            writer.write_image_data(&texels).map_err(failure)?;
            writer.finish().map_err(failure)?;
        }
        Ok(data)
    }
}
