use bevy_gaussian_splatting::{
    PlanarGaussian3d,
    gaussian::formats::planar_3d::Gaussian3d,
    material::spherical_harmonics::SphericalHarmonicCoefficients,
};

/// Context passed to generators each frame — mirrors ShaderToy uniforms.
pub struct GeneratorContext {
    /// Seconds since playback started (like `iTime`).
    pub time: f32,
    /// Frame counter (like `iFrame`).
    pub frame: u64,
    /// Delta time this frame.
    pub delta: f32,
    /// Camera orbit distance (zoom level).
    pub camera_distance: f32,
}

/// How a generator updates its cloud after the initial `generate()`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UpdateMode {
    /// No changes after generation — cloud stays on GPU as-is.
    Static,
    /// Per-frame in-place mutation via `animate()`.
    Animate,
    /// Full `generate()` rebuild each frame (splat count may vary).
    Regenerate,
}

/// A procedural splat generator — the gaussian-splat equivalent of a fragment shader.
pub trait SplatGenerator: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    /// Produce the initial set of gaussians (called once on scene switch).
    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d>;

    /// Per-frame update strategy. Override for animated or regenerating scenes.
    fn update_mode(&self) -> UpdateMode { UpdateMode::Static }

    /// Per-frame in-place update. Only called when `update_mode()` returns `Animate`.
    fn animate(&self, _cloud: &mut PlanarGaussian3d, _ctx: &GeneratorContext) {}
}

// ─── Gaussian construction helpers ──────────────────────────────────────────

/// Create a single gaussian splat.
///
/// * `pos`      – world position `[x, y, z]`
/// * `color_dc` – base RGB via 0th-order SH coefficients
/// * `scale`    – linear world-unit scale per axis
/// * `opacity`  – 0.0 … 1.0
/// * `rotation` – unit quaternion `[w, x, y, z]`
pub fn make_gaussian(
    pos: [f32; 3],
    color_dc: [f32; 3],
    scale: [f32; 3],
    opacity: f32,
    rotation: [f32; 4],
) -> Gaussian3d {
    let mut sh = SphericalHarmonicCoefficients::default();
    sh.coefficients[0] = color_dc[0];
    sh.coefficients[1] = color_dc[1];
    sh.coefficients[2] = color_dc[2];

    Gaussian3d {
        position_visibility: [pos[0], pos[1], pos[2], 1.0].into(),
        spherical_harmonic: sh,
        rotation: rotation.into(),
        scale_opacity: [scale[0], scale[1], scale[2], opacity].into(),
    }
}

/// Shorthand: isotropic gaussian (same scale on all axes, identity rotation).
pub fn splat(pos: [f32; 3], color: [f32; 3], size: f32, opacity: f32) -> Gaussian3d {
    make_gaussian(pos, color, [size, size, size], opacity, [1.0, 0.0, 0.0, 0.0])
}
