use bevy_gaussian_splatting::{
    PlanarGaussian3d,
    gaussian::formats::planar_3d::Gaussian3d,
};

use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode, splat};

/// A slowly rotating RGB cube — the "Hello World" of Splattertoy.
pub struct HelloSplat;

impl SplatGenerator for HelloSplat {
    fn name(&self) -> &str {
        "Hello Splat"
    }
    fn description(&self) -> &str {
        "RGB cube — color mapped from position"
    }

    fn update_mode(&self) -> UpdateMode { UpdateMode::Animate }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let res = 79; // splats per axis  → 79³ ≈ 493K total
        let half = (res - 1) as f32 / 2.0;
        let spacing = 2.0 / res as f32;
        let size = spacing * 0.45;

        // Slow tumble.
        let angle = ctx.time * 0.3;
        let (sin_a, cos_a) = angle.sin_cos();

        let mut out = Vec::with_capacity(res * res * res);
        for ix in 0..res {
            for iy in 0..res {
                for iz in 0..res {
                    // Normalised coords 0..1
                    let nx = ix as f32 / (res - 1) as f32;
                    let ny = iy as f32 / (res - 1) as f32;
                    let nz = iz as f32 / (res - 1) as f32;

                    // Grid position centred at origin.
                    let gx = (ix as f32 - half) * spacing;
                    let gy = (iy as f32 - half) * spacing;
                    let gz = (iz as f32 - half) * spacing;

                    // Rotate around Y.
                    let rx = gx * cos_a + gz * sin_a;
                    let rz = -gx * sin_a + gz * cos_a;

                    // Map position to SH DC colour (roughly RGB).
                    let color = [nx * 1.2 - 0.1, ny * 1.2 - 0.1, nz * 1.2 - 0.1];

                    out.push(splat([rx, gy, rz], color, size, 0.92));
                }
            }
        }
        out
    }

    fn animate(&self, cloud: &mut PlanarGaussian3d, ctx: &GeneratorContext) {
        let res = 79;
        let half = (res - 1) as f32 / 2.0;
        let spacing = 2.0 / res as f32;
        let angle = ctx.time * 0.3;
        let (sin_a, cos_a) = angle.sin_cos();

        let mut i = 0;
        for ix in 0..res {
            for iy in 0..res {
                let gy = (iy as f32 - half) * spacing;
                for iz in 0..res {
                    let gx = (ix as f32 - half) * spacing;
                    let gz = (iz as f32 - half) * spacing;
                    let rx = gx * cos_a + gz * sin_a;
                    let rz = -gx * sin_a + gz * cos_a;
                    cloud.position_visibility[i] = [rx, gy, rz, 1.0].into();
                    i += 1;
                }
            }
        }
    }
}
