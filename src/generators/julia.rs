use bevy_gaussian_splatting::gaussian::formats::planar_3d::Gaussian3d;

use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode, make_gaussian};

/// 3D quaternion Julia set with an animated `c` parameter.
pub struct Julia;

impl SplatGenerator for Julia {
    fn name(&self) -> &str {
        "Julia Set"
    }
    fn description(&self) -> &str {
        "Quaternion Julia fractal — c orbits slowly over time"
    }

    fn update_mode(&self) -> UpdateMode { UpdateMode::Regenerate }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let t = ctx.time;

        // Scale resolution with zoom: closer camera → denser sampling.
        // Default distance is 5.0; at half that we roughly double the res.
        let zoom_factor = (5.0 / ctx.camera_distance.max(0.5)).sqrt();
        let res = (100.0 * zoom_factor).clamp(50.0, 140.0) as usize;
        let extent = 1.8_f32;
        let step = 2.0 * extent / res as f32;
        let splat_size = step * 0.44;
        let max_iter = (10.0 * zoom_factor).clamp(8.0, 20.0) as u32;
        let bailout = 4.0_f32;

        // Animated c parameter — slowly orbits to morph the fractal
        let c = [
            -0.8 + 0.2 * (t * 0.3).cos(),
            0.156 + 0.1 * (t * 0.23).sin(),
            0.1 * (t * 0.17).cos(),
            0.05 * (t * 0.13).sin(),
        ];

        let mut out = Vec::with_capacity(750_000);

        for ix in 0..res {
            for iy in 0..res {
                for iz in 0..res {
                    let x = -extent + (ix as f32 + 0.5) * step;
                    let y = -extent + (iy as f32 + 0.5) * step;
                    let z = -extent + (iz as f32 + 0.5) * step;

                    let (escaped, iter, last_len) = qjulia([x, y, z, 0.0], c, max_iter, bailout);

                    // Keep points near the boundary — not fully escaped, not deep interior
                    if !escaped && last_len > 0.1 {
                        let frac = iter as f32 / max_iter as f32;
                        let color = rainbow(frac, last_len, t);
                        let opacity = 0.85 + 0.1 * (1.0 - frac);
                        out.push(make_gaussian(
                            [x, y, z],
                            color,
                            [splat_size, splat_size, splat_size],
                            opacity,
                            [1.0, 0.0, 0.0, 0.0],
                        ));
                    }
                }
            }
        }

        out
    }
}

// ─── Quaternion Julia iteration ────────────────────────────────────────────

/// Iterate q ← q² + c in quaternion space.
/// Returns (escaped, iterations_used, final |q|).
fn qjulia(mut q: [f32; 4], c: [f32; 4], max_iter: u32, bailout: f32) -> (bool, u32, f32) {
    let mut i = 0;
    let mut len2 = dot4(q, q);

    while i < max_iter && len2 < bailout {
        // q² (quaternion square)
        let nw = q[0] * q[0] - q[1] * q[1] - q[2] * q[2] - q[3] * q[3];
        let nx = 2.0 * q[0] * q[1];
        let ny = 2.0 * q[0] * q[2];
        let nz = 2.0 * q[0] * q[3];

        // + c
        q = [nw + c[0], nx + c[1], ny + c[2], nz + c[3]];
        len2 = dot4(q, q);
        i += 1;
    }

    (len2 >= bailout, i, len2.sqrt())
}

fn dot4(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

// ─── Coloring ──────────────────────────────────────────────────────────────

fn rainbow(frac: f32, len: f32, time: f32) -> [f32; 3] {
    let hue = (frac * 2.0 + len * 0.3 + time * 0.1) % 1.0;
    let hue = if hue < 0.0 { hue + 1.0 } else { hue };

    let h6 = hue * 6.0;
    let f = h6 - h6.floor();
    let (r, g, b) = match h6 as u32 % 6 {
        0 => (1.0, f, 0.0),
        1 => (1.0 - f, 1.0, 0.0),
        2 => (0.0, 1.0, f),
        3 => (0.0, 1.0 - f, 1.0),
        4 => (f, 0.0, 1.0),
        _ => (1.0, 0.0, 1.0 - f),
    };

    [r * 1.2, g * 1.2, b * 1.2]
}
