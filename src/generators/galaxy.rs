use bevy_gaussian_splatting::{
    PlanarGaussian3d,
    gaussian::formats::planar_3d::Gaussian3d,
};
use rand::{Rng, SeedableRng, rngs::StdRng};

use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode, splat};

/// Spiral galaxy with rotating arms and a bright core.
pub struct Galaxy;

impl SplatGenerator for Galaxy {
    fn name(&self) -> &str {
        "Galaxy"
    }
    fn description(&self) -> &str {
        "Spiral galaxy — arms rotate over time"
    }

    fn update_mode(&self) -> UpdateMode { UpdateMode::Animate }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let mut rng = StdRng::seed_from_u64(1337);
        let t = ctx.time * 0.15;
        let arms = 3;
        let points_per_arm = 140_000;
        let core_count = 80_000;

        let mut out = Vec::with_capacity(arms * points_per_arm + core_count);

        // ── Spiral arms ────────────────────────────────────────────
        for arm in 0..arms {
            let arm_offset = std::f32::consts::TAU * arm as f32 / arms as f32;
            for i in 0..points_per_arm {
                let frac = i as f32 / points_per_arm as f32;
                let r = frac * 3.0;
                let theta = arm_offset + frac * 4.0 * std::f32::consts::PI + t;

                // Scatter perpendicular to arm.
                let scatter = rng.random_range(-0.12_f32..0.12) * (1.0 + r * 0.3);
                let y_scatter = rng.random_range(-0.05_f32..0.05) * (1.0 + frac);

                let x = (r + scatter) * theta.cos();
                let z = (r + scatter) * theta.sin();
                let y = y_scatter;

                // Colour gradient: core=warm → tips=cool
                let warmth = 1.0 - frac;
                let color = [
                    0.9 * warmth + 0.2 * (1.0 - warmth),
                    0.5 * warmth + 0.4 * (1.0 - warmth),
                    0.1 * warmth + 0.9 * (1.0 - warmth),
                ];

                let s = 0.02 + frac * 0.02;
                let op = 0.85 - frac * 0.3;
                out.push(splat([x, y, z], color, s, op));
            }
        }

        // ── Bright core ────────────────────────────────────────────
        for _ in 0..core_count {
            let r = rng.random_range(0.0_f32..0.4);
            let theta = rng.random_range(0.0_f32..std::f32::consts::TAU);
            let x = r * theta.cos();
            let z = r * theta.sin();
            let y = rng.random_range(-0.03_f32..0.03);
            let brightness = 1.0 - r / 0.4;
            let color = [
                1.2 * brightness,
                1.0 * brightness,
                0.6 * brightness,
            ];
            out.push(splat([x, y, z], color, 0.025, 0.95));
        }

        out
    }

    fn animate(&self, cloud: &mut PlanarGaussian3d, ctx: &GeneratorContext) {
        let mut rng = StdRng::seed_from_u64(1337);
        let t = ctx.time * 0.15;
        let arms = 3;
        let points_per_arm = 140_000;

        let mut i = 0;
        for arm in 0..arms {
            let arm_offset = std::f32::consts::TAU * arm as f32 / arms as f32;
            for j in 0..points_per_arm {
                let frac = j as f32 / points_per_arm as f32;
                let r = frac * 3.0;
                let theta = arm_offset + frac * 4.0 * std::f32::consts::PI + t;
                let scatter = rng.random_range(-0.12_f32..0.12) * (1.0 + r * 0.3);
                let y_scatter = rng.random_range(-0.05_f32..0.05) * (1.0 + frac);

                let x = (r + scatter) * theta.cos();
                let z = (r + scatter) * theta.sin();
                cloud.position_visibility[i] = [x, y_scatter, z, 1.0].into();
                i += 1;
            }
        }
        // Core points are time-independent — leave untouched.
    }
}
