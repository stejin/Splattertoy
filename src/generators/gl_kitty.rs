use bevy_gaussian_splatting::gaussian::formats::planar_3d::Gaussian3d;

use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode, make_gaussian};

/// Animated noisy hollow sphere with deformations — port of GLKITTY 2016 (Shadertoy).
pub struct GlKitty;

impl SplatGenerator for GlKitty {
    fn name(&self) -> &str {
        "GL Kitty"
    }
    fn description(&self) -> &str {
        "Noisy hollow sphere with animated deformations"
    }

    fn update_mode(&self) -> UpdateMode { UpdateMode::Regenerate }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let t = ctx.time;
        let res = 126_usize; // 126³ ≈ 2M candidates, ~500K surface splats
        let extent = 5.0_f32;
        let step = 2.0 * extent / res as f32;
        let threshold = 0.3_f32;
        let splat_size = step * 0.42;

        let mut out = Vec::with_capacity(600_000);

        for ix in 0..res {
            for iy in 0..res {
                for iz in 0..res {
                    let x = -extent + (ix as f32 + 0.5) * step;
                    let y = -extent + (iy as f32 + 0.5) * step;
                    let z = -extent + (iz as f32 + 0.5) * step;

                    // Deform world position then evaluate SDF in deformed space.
                    let p = deform([x, y, z], t);
                    let d = map(p, t);

                    if d.abs() < threshold {
                        let color = compute_color(p, t);
                        let opacity = (1.0 - d.abs() / threshold).sqrt() * 0.92;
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

// ─── Noise helpers ─────────────────────────────────────────────────────────

fn hash(x: f32, y: f32, z: f32) -> f32 {
    let h = x * 127.1 + y * 311.7 + z * 74.7;
    let h = h.sin() * 43758.5453;
    h - h.floor()
}

fn noise3d(x: f32, y: f32, z: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let iz = z.floor();
    let fx = x - ix;
    let fy = y - iy;
    let fz = z - iz;

    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);

    let n000 = hash(ix, iy, iz);
    let n100 = hash(ix + 1.0, iy, iz);
    let n010 = hash(ix, iy + 1.0, iz);
    let n110 = hash(ix + 1.0, iy + 1.0, iz);
    let n001 = hash(ix, iy, iz + 1.0);
    let n101 = hash(ix + 1.0, iy, iz + 1.0);
    let n011 = hash(ix, iy + 1.0, iz + 1.0);
    let n111 = hash(ix + 1.0, iy + 1.0, iz + 1.0);

    let x00 = n000 + (n100 - n000) * ux;
    let x10 = n010 + (n110 - n010) * ux;
    let x01 = n001 + (n101 - n001) * ux;
    let x11 = n011 + (n111 - n011) * ux;

    let xy0 = x00 + (x10 - x00) * uy;
    let xy1 = x01 + (x11 - x01) * uy;

    xy0 + (xy1 - xy0) * uz
}

/// Bi-planar noise on a normalised direction — mirrors the shader's `noise()`.
fn noise_bp(p: [f32; 3], time: f32) -> f32 {
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2])
        .sqrt()
        .max(0.001);
    let np = [p[0] / len, p[1] / len, p[2] / len];

    let st = time / 20.0;

    let a = noise3d(st + np[0] * 3.0, st + np[1] * 3.0, 0.0);
    let b = noise3d(st + 0.77 + np[1] * 3.0, st + 0.77 + np[2] * 3.0, 0.5);

    let a = a + (0.5 - a) * np[0].abs();
    let b = b + (0.5 - b) * np[2].abs();

    let n = a + b - 0.4;
    n + (0.5 - n) * (np[1].abs() / 2.0)
}

// ─── SDF ───────────────────────────────────────────────────────────────────

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn map(p: [f32; 3], time: f32) -> f32 {
    let n = noise_bp(p, time);
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();

    // Hollow noisy sphere: outer shell ≈ r3, inner shell ≈ r1.5
    let mut d = (-len + 3.0) + 1.5 * n;
    d = d.min((len - 1.5) + 1.5 * n);

    // Links — thin planar structures blended with smooth min
    let m = 1.5_f32;
    let s = 0.03_f32;
    d = smin(d, (p[0].abs() - s).max((p[1] + p[2] * 0.2).abs() - 0.07), m);
    d = smin(
        d,
        (p[2].abs() - s).max((p[0] + p[1] / 2.0).abs() - 0.07),
        m,
    );
    d = smin(
        d,
        ((p[2] - p[1] * 0.4).abs() - s).max((p[0] - p[1] * 0.2).abs() - 0.07),
        m,
    );
    d = smin(
        d,
        ((p[2] * 0.2 - p[1]).abs() - s).max((p[0] + p[2]).abs() - 0.07),
        m,
    );
    d = smin(
        d,
        ((p[2] * -0.2 + p[1]).abs() - s).max((-p[0] + p[2]).abs() - 0.07),
        m,
    );

    d
}

// ─── Deformation (matches the shader's space warp) ─────────────────────────

fn rotate_y(v: [f32; 3], t: f32) -> [f32; 3] {
    let (s, c) = t.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

fn deform(p: [f32; 3], time: f32) -> [f32; 3] {
    // Slow global rotation
    let mut p = rotate_y(p, time / 3.0);

    // Mask-weighted twist
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let mask = (1.0 - len / 3.0).max(0.0);
    p = rotate_y(p, mask * (time / 2.0).sin() * 1.2);

    // Vertical wobble
    p[1] += (time + p[0]).sin() * mask * 0.5;

    // Breathing scale
    let scale = 1.1 + (time / 2.0).sin() * mask * 0.3;
    [p[0] * scale, p[1] * scale, p[2] * scale]
}

// ─── Coloring (adapted from the shader's raymarch hit colour) ──────────────

fn compute_color(p: [f32; 3], time: f32) -> [f32; 3] {
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();

    // Hue sweeps with angle around Y + radial distance + time
    let angle = p[2].atan2(p[0]); // -PI..PI
    let hue = (angle / std::f32::consts::TAU + 0.5 + len * 0.08 + time * 0.15) % 1.0;
    let hue = if hue < 0.0 { hue + 1.0 } else { hue };

    // HSV → RGB (S=1, V=1)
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

    // Scale into SH DC range (~0..1.2)
    [r * 1.2, g * 1.2, b * 1.2]
}
