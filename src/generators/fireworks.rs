use bevy_gaussian_splatting::gaussian::formats::planar_3d::Gaussian3d;
use rand::{Rng, SeedableRng, rngs::StdRng};

use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode, splat};

/// Repeating firework bursts — particles launched upward, explode, fall with gravity.
pub struct Fireworks;

const BURST_INTERVAL: f32 = 2.5;
const BURST_PARTICLES: usize = 170_000;
const GRAVITY: f32 = -2.0;
const BURST_SPEED: f32 = 2.5;

impl SplatGenerator for Fireworks {
    fn name(&self) -> &str {
        "Fireworks"
    }
    fn description(&self) -> &str {
        "Repeating firework bursts with gravity"
    }

    fn update_mode(&self) -> UpdateMode { UpdateMode::Regenerate }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let t = ctx.time;
        // Show multiple overlapping bursts.
        let num_active = 3;
        let mut out = Vec::with_capacity(num_active * BURST_PARTICLES);

        for burst_idx in 0..num_active {
            let burst_time = (t / BURST_INTERVAL).floor() as i32 - burst_idx as i32;
            if burst_time < 0 {
                continue;
            }
            let burst_start = burst_time as f32 * BURST_INTERVAL;
            let local_t = t - burst_start;
            if local_t > BURST_INTERVAL * 1.5 {
                continue; // faded out
            }

            // Deterministic RNG per burst.
            let mut rng = StdRng::seed_from_u64(burst_time as u64 * 7919);

            // Burst origin: slight horizontal variation.
            let ox = rng.random_range(-1.0_f32..1.0);
            let oz = rng.random_range(-1.0_f32..1.0);

            // Burst colour hue.
            let hue = rng.random_range(0.0_f32..1.0);
            let base_color = hue_to_sh(hue);

            for _ in 0..BURST_PARTICLES {
                // Random direction on sphere.
                let phi = rng.random_range(0.0_f32..std::f32::consts::TAU);
                let cos_theta = rng.random_range(-1.0_f32..1.0);
                let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();
                let speed = BURST_SPEED * rng.random_range(0.3_f32..1.0);

                let vx = speed * sin_theta * phi.cos();
                let vy = speed * sin_theta * phi.sin().abs(); // bias upward
                let vz = speed * cos_theta;

                // Physics integration.
                let x = ox + vx * local_t;
                let y = 1.5 + vy * local_t + 0.5 * GRAVITY * local_t * local_t;
                let z = oz + vz * local_t;

                // Fade out.
                let life = (1.0 - local_t / (BURST_INTERVAL * 1.5)).max(0.0);
                let opacity = life * 0.9;
                if opacity < 0.05 {
                    continue;
                }

                // Colour dims with lifetime + slight per-particle variation.
                let cv = rng.random_range(0.8_f32..1.2);
                let color = [
                    base_color[0] * life * cv,
                    base_color[1] * life * cv,
                    base_color[2] * life * cv,
                ];

                let size = 0.02 + 0.01 * (1.0 - life);
                out.push(splat([x, y, z], color, size, opacity));
            }
        }

        out
    }
}

/// Simple HSV→SH-DC colour helper (S=1, V=1).
fn hue_to_sh(h: f32) -> [f32; 3] {
    let h6 = h * 6.0;
    let f = h6.fract();
    match h6 as u32 % 6 {
        0 => [1.2, f * 1.2, 0.0],
        1 => [(1.0 - f) * 1.2, 1.2, 0.0],
        2 => [0.0, 1.2, f * 1.2],
        3 => [0.0, (1.0 - f) * 1.2, 1.2],
        4 => [f * 1.2, 0.0, 1.2],
        _ => [1.2, 0.0, (1.0 - f) * 1.2],
    }
}
