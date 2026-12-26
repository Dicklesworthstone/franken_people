//! The inspection mesh has no garment, image, clothing mask or baked highlight.
use crate::{Body, Frame, Result, math::*};
use std::fmt::Write;

impl Body {
    pub fn obj(&self, frame: &Frame) -> Result<String> {
        let v = self.skin_frame(frame)?;
        let ns = normals(&v, self.triangles());
        let mut out = String::with_capacity(2_500_000);
        writeln!(
            out,
            "# FrankenPeople {}\n# built from {}\n# metres, +X anatomical left, -Y anterior, +Z up\no surface",
            self.person.id,
            crate::program().source.short()
        )
        .expect("writing a String");
        for [x, y, z] in v {
            writeln!(out, "v {x:.8} {y:.8} {z:.8}").expect("writing a String");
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
