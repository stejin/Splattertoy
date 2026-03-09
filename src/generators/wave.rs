use bevy_gaussian_splatting::{
    PlanarGaussian3d,
    gaussian::formats::planar_3d::Gaussian3d,
};

use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode, make_gaussian};

/// Animated sine-wave grid — demonstrates time-varying height fields.
pub struct Wave;

impl SplatGenerator for Wave {
    fn name(&self) -> &str {
        "Wave"
    }
    fn description(&self) -> &str {
        "Sine-wave surface — height & color from displacement"
    }

    fn update_mode(&self) -> UpdateMode { UpdateMode::Animate }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let res = 707; // 707² ≈ 500K splats
        let extent = 3.0_f32;
        let spacing = 2.0 * extent / res as f32;
        let size_uv = spacing * 0.5;
        let size_thin = 0.005;
        let t = ctx.time;

        let mut out = Vec::with_capacity(res * res);
        for ix in 0..res {
            for iz in 0..res {
                let x = -extent + (ix as f32 + 0.5) * spacing;
                let z = -extent + (iz as f32 + 0.5) * spacing;

                // Compound wave.
                let d = (x * x + z * z).sqrt();
                let y = 0.4 * (x * 1.5 + t * 2.0).sin()
                    * (z * 1.5 + t * 1.3).cos()
                    + 0.15 * (d * 3.0 - t * 4.0).sin();

                // Color: cool → warm based on height.
                let ny = (y + 0.6) / 1.2; // approx 0..1
                let color = [
                    ny * 1.3 - 0.1,
                    0.3 + 0.4 * (1.0 - (ny - 0.5).abs()),
                    (1.0 - ny) * 1.3 - 0.1,
                ];

                // Flat disc (thick in X/Z, thin in Y).
                out.push(make_gaussian(
                    [x, y, z],
                    color,
                    [size_uv, size_thin, size_uv],
                    0.95,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }
        out
    }

    fn animate(&self, cloud: &mut PlanarGaussian3d, ctx: &GeneratorContext) {
        let res = 707;
        let extent = 3.0_f32;
        let spacing = 2.0 * extent / res as f32;
        let t = ctx.time;

        let mut i = 0;
        for ix in 0..res {
            for iz in 0..res {
                let x = -extent + (ix as f32 + 0.5) * spacing;
                let z = -extent + (iz as f32 + 0.5) * spacing;
                let d = (x * x + z * z).sqrt();
                let y = 0.4 * (x * 1.5 + t * 2.0).sin()
                    * (z * 1.5 + t * 1.3).cos()
                    + 0.15 * (d * 3.0 - t * 4.0).sin();

                cloud.position_visibility[i] = [x, y, z, 1.0].into();
                let ny = (y + 0.6) / 1.2;
                cloud.spherical_harmonic[i].coefficients[0] = ny * 1.3 - 0.1;
                cloud.spherical_harmonic[i].coefficients[1] =
                    0.3 + 0.4 * (1.0 - (ny - 0.5).abs());
                cloud.spherical_harmonic[i].coefficients[2] = (1.0 - ny) * 1.3 - 0.1;

                i += 1;
            }
        }
    }
}
