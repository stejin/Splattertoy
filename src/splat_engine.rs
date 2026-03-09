use std::path::Path;

use bevy::prelude::*;
use bevy_gaussian_splatting::{
    CloudSettings, PlanarGaussian3d, PlanarGaussian3dHandle,
    gaussian::formats::planar_3d::Gaussian3d,
    material::spherical_harmonics::SphericalHarmonicCoefficients,
};

use crate::gpu_animate::GpuAnimateState;

use crate::camera::OrbitCamera;
use crate::generator::{GeneratorContext, SplatGenerator, UpdateMode};
use crate::generators;

/// Pad a gaussian vec to exactly `capacity` entries with invisible filler.
fn pad_to_capacity(mut v: Vec<Gaussian3d>, capacity: usize) -> Vec<Gaussian3d> {
    v.truncate(capacity);
    let filler = Gaussian3d {
        position_visibility: [0.0, 0.0, 0.0, 0.0].into(),
        spherical_harmonic: SphericalHarmonicCoefficients::default(),
        rotation: [1.0, 0.0, 0.0, 0.0].into(),
        scale_opacity: [0.0, 0.0, 0.0, 0.0].into(),
    };
    v.resize(capacity, filler);
    v
}

/// Choose a buffer capacity for a generator that produced `count` splats.
/// Uses next power of two with a minimum of 1024.
fn capacity_for(count: usize) -> usize {
    count.next_power_of_two().max(1024)
}

// ─── Scene entries ──────────────────────────────────────────────────────────

/// A scene is either a procedural generator, a static PLY/gcloud file, or a GPU compute shader.
pub enum SceneEntry {
    Procedural(Box<dyn SplatGenerator>),
    StaticFile { name: String, asset_path: String },
    GpuShader { name: String, description: String, grid_resolution: u32 },
}

impl SceneEntry {
    pub fn name(&self) -> &str {
        match self {
            Self::Procedural(g) => g.name(),
            Self::StaticFile { name, .. } => name,
            Self::GpuShader { name, .. } => name,
        }
    }
    pub fn description(&self) -> &str {
        match self {
            Self::Procedural(g) => g.description(),
            Self::StaticFile { asset_path, .. } => asset_path,
            Self::GpuShader { description, .. } => description,
        }
    }
    pub fn is_static(&self) -> bool {
        matches!(self, Self::StaticFile { .. })
    }
    pub fn is_gpu_shader(&self) -> bool {
        matches!(self, Self::GpuShader { .. })
    }
}

// ─── Resources ──────────────────────────────────────────────────────────────

/// Holds the scene registry and playback state.
#[derive(Resource)]
pub struct SplatToyState {
    pub scenes: Vec<SceneEntry>,
    pub active_index: usize,
    pub time: f32,
    pub frame: u64,
    pub paused: bool,
    pub splat_count: usize,
    /// GPU sort-buffer capacity for the current LiveCloud entity.
    pub buffer_capacity: usize,
    /// Set to `true` when a full entity despawn/respawn is needed.
    pub scene_dirty: bool,
}

impl Default for SplatToyState {
    fn default() -> Self {
        let scenes: Vec<SceneEntry> = vec![
            SceneEntry::GpuShader {
                name: "GPU Scene".to_string(),
                description: "Edit shaders/scene.wgsl".to_string(),
                grid_resolution: 80, // 80³ = 512,000 splats
            },
        ];

        Self {
            scenes,
            active_index: 0,
            time: 0.0,
            frame: 0,
            paused: false,
            splat_count: 0,
            buffer_capacity: 0,
            scene_dirty: false,
        }
    }
}

/// Scan `assets/` for `.ply` and `.gcloud` files.
fn discover_static_scenes() -> Vec<SceneEntry> {
    let dir = Path::new("assets");
    if !dir.exists() {
        return vec![];
    }
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let supported = path
                .extension()
                .map(|e| e == "ply" || e == "gcloud")
                .unwrap_or(false);
            if supported {
                let filename = path.file_name().unwrap().to_string_lossy().to_string();
                let name = path.file_stem().unwrap().to_string_lossy().to_string();
                out.push(SceneEntry::StaticFile {
                    name,
                    asset_path: filename,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name().cmp(b.name()));
    out
}

// ─── Components ─────────────────────────────────────────────────────────────

/// Marker for a live (procedural) splat cloud entity.
#[derive(Component)]
pub struct LiveCloud;

/// Marker for a static (file-loaded) splat cloud entity.
#[derive(Component)]
pub struct StaticCloud;

// ─── Systems ────────────────────────────────────────────────────────────────

/// Create filler splats for a GPU shader scene (all invisible; the compute shader sets them up).
fn create_gpu_filler(grid_resolution: u32) -> (Vec<Gaussian3d>, usize) {
    let count = (grid_resolution as usize).pow(3);
    let filler = Gaussian3d {
        position_visibility: [0.0, 0.0, 0.0, 0.0].into(),
        spherical_harmonic: SphericalHarmonicCoefficients::default(),
        rotation: [1.0, 0.0, 0.0, 0.0].into(),
        scale_opacity: [0.0, 0.0, 0.0, 0.0].into(),
    };
    (vec![filler; count], count)
}

/// Startup: spawn the initial splat cloud entity.
pub fn spawn_cloud(
    mut commands: Commands,
    mut assets: ResMut<Assets<PlanarGaussian3d>>,
    mut state: ResMut<SplatToyState>,
    mut gpu_state: ResMut<GpuAnimateState>,
) {
    let is_gpu = state.scenes[state.active_index].is_gpu_shader();

    let (gaussians, count, capacity) = match &state.scenes[state.active_index] {
        SceneEntry::Procedural(generator) => {
            let ctx = GeneratorContext {
                time: 0.0,
                frame: 0,
                delta: 0.0,
                camera_distance: OrbitCamera::default().distance,
            };
            let raw = generator.generate(&ctx);
            let count = raw.len();
            let cap = capacity_for(count);
            (pad_to_capacity(raw, cap), count, cap)
        }
        SceneEntry::GpuShader { grid_resolution, .. } => {
            let (raw, count) = create_gpu_filler(*grid_resolution);
            let cap = capacity_for(count);
            (pad_to_capacity(raw, cap), count, cap)
        }
        SceneEntry::StaticFile { .. } => return, // handled elsewhere
    };

    state.buffer_capacity = capacity;
    state.splat_count = count;

    // Update GPU animation state.
    gpu_state.active = is_gpu;
    gpu_state.splat_count = count as u32;

    let cloud: PlanarGaussian3d = gaussians.into();
    let handle = assets.add(cloud);

    commands.spawn((
        PlanarGaussian3dHandle(handle),
        CloudSettings::default(),
        Transform::default(),
        LiveCloud,
    ));
}

/// Update: regenerate or animate the splat cloud from the active generator.
/// Skips when the active scene is a static file or GPU shader.
pub fn regenerate_cloud(
    mut state: ResMut<SplatToyState>,
    time: Res<Time>,
    mut assets: ResMut<Assets<PlanarGaussian3d>>,
    query: Query<&PlanarGaussian3dHandle, With<LiveCloud>>,
    camera_query: Query<&OrbitCamera>,
) {
    let active = state.active_index;
    if !matches!(&state.scenes[active], SceneEntry::Procedural(_)) {
        // GPU shader scenes still advance time (used by sync_cloud_time).
        if matches!(&state.scenes[active], SceneEntry::GpuShader { .. }) {
            if !state.paused {
                state.time += time.delta_secs();
            }
            state.frame += 1;
        }
        return;
    }

    if !state.paused {
        state.time += time.delta_secs();
    }
    state.frame += 1;

    let cam_dist = camera_query
        .iter()
        .next()
        .map(|c| c.distance)
        .unwrap_or(OrbitCamera::default().distance);

    let ctx = GeneratorContext {
        time: state.time,
        frame: state.frame,
        delta: time.delta_secs(),
        camera_distance: cam_dist,
    };

    // Determine per-frame update strategy.
    let mode = match &state.scenes[active] {
        SceneEntry::Procedural(g) => g.update_mode(),
        _ => return,
    };

    match mode {
        UpdateMode::Static => {
            // Cloud is already on the GPU — nothing to do.
        }
        UpdateMode::Animate => {
            // In-place mutation — avoids allocation + AoS→SoA conversion.
            if let Ok(handle) = query.single() {
                if let Some(cloud) = assets.get_mut(&handle.0) {
                    if let SceneEntry::Procedural(generator) = &state.scenes[active] {
                        generator.animate(cloud, &ctx);
                    }
                }
            }
        }
        UpdateMode::Regenerate => {
            // Full rebuild — splat count may vary per frame.
            let capacity = state.buffer_capacity;
            let (gaussians, count) = {
                if let SceneEntry::Procedural(generator) = &state.scenes[active] {
                    let raw = generator.generate(&ctx);
                    let count = raw.len();
                    if count > capacity {
                        (vec![], count)
                    } else {
                        (pad_to_capacity(raw, capacity), count)
                    }
                } else {
                    return;
                }
            };
            if count > capacity {
                state.scene_dirty = true;
                return;
            }
            state.splat_count = count;

            if let Ok(handle) = query.single() {
                if let Some(cloud) = assets.get_mut(&handle.0) {
                    *cloud = gaussians.into();
                }
            }
        }
    }
}

/// Handle keyboard input for switching scenes and playback controls.
pub fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<SplatToyState>,
) {
    let count = state.scenes.len();
    let old_index = state.active_index;

    if keys.just_pressed(KeyCode::ArrowRight) {
        state.active_index = (state.active_index + 1) % count;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        state.active_index = (state.active_index + count - 1) % count;
    }

    if state.active_index != old_index {
        state.time = 0.0;
        state.frame = 0;
        // Always respawn so the new scene gets its own buffer allocation.
        state.scene_dirty = true;
    }

    if keys.just_pressed(KeyCode::Space) {
        state.paused = !state.paused;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        state.time = 0.0;
        state.frame = 0;
    }
}

/// Despawn/respawn the cloud entity when switching between scene types.
pub fn switch_scene(
    mut commands: Commands,
    mut state: ResMut<SplatToyState>,
    asset_server: Res<AssetServer>,
    mut assets: ResMut<Assets<PlanarGaussian3d>>,
    live_query: Query<Entity, With<LiveCloud>>,
    static_query: Query<Entity, With<StaticCloud>>,
    camera_query: Query<&OrbitCamera>,
    mut gpu_state: ResMut<GpuAnimateState>,
) {
    if !state.scene_dirty {
        return;
    }
    state.scene_dirty = false;

    // Despawn existing cloud entities.
    for entity in live_query.iter() {
        commands.entity(entity).despawn();
    }
    for entity in static_query.iter() {
        commands.entity(entity).despawn();
    }

    let active = state.active_index;
    let cam_dist = camera_query
        .iter()
        .next()
        .map(|c| c.distance)
        .unwrap_or(OrbitCamera::default().distance);

    // Compute spawn data in a scoped borrow.
    enum Action {
        Procedural(Vec<Gaussian3d>, usize, usize),
        GpuShader(Vec<Gaussian3d>, usize, usize),
        Static(String),
    }
    let action = match &state.scenes[active] {
        SceneEntry::Procedural(generator) => {
            let ctx = GeneratorContext {
                time: state.time,
                frame: state.frame,
                delta: 0.0,
                camera_distance: cam_dist,
            };
            let raw = generator.generate(&ctx);
            let count = raw.len();
            let cap = capacity_for(count);
            Action::Procedural(pad_to_capacity(raw, cap), count, cap)
        }
        SceneEntry::GpuShader { grid_resolution, .. } => {
            let (raw, count) = create_gpu_filler(*grid_resolution);
            let cap = capacity_for(count);
            Action::GpuShader(pad_to_capacity(raw, cap), count, cap)
        }
        SceneEntry::StaticFile { asset_path, .. } => Action::Static(asset_path.clone()),
    };

    // Update GPU animation state.
    gpu_state.active = state.scenes[active].is_gpu_shader();

    match action {
        Action::Procedural(gaussians, count, cap)
        | Action::GpuShader(gaussians, count, cap) => {
            state.splat_count = count;
            state.buffer_capacity = cap;
            gpu_state.splat_count = count as u32;
            let cloud: PlanarGaussian3d = gaussians.into();
            let handle = assets.add(cloud);
            commands.spawn((
                PlanarGaussian3dHandle(handle),
                CloudSettings::default(),
                Transform::default(),
                LiveCloud,
            ));
        }
        Action::Static(path) => {
            state.splat_count = 0;
            let asset_path: bevy::asset::AssetPath<'static> = path.into();
            let handle: Handle<PlanarGaussian3d> = asset_server.load(asset_path);
            commands.spawn((
                PlanarGaussian3dHandle(handle),
                CloudSettings::default(),
                Transform::default(),
                StaticCloud,
            ));
        }
    }
}

/// Sync `CloudSettings.time` on the live entity so GPU shaders can read `gaussian_uniforms.time`.
pub fn sync_cloud_time(
    state: Res<SplatToyState>,
    time: Res<Time>,
    mut query: Query<&mut CloudSettings, With<LiveCloud>>,
) {
    for mut settings in query.iter_mut() {
        settings.time = state.time;
        // time_start carries effective delta (0 when paused) for incremental GPU animations.
        settings.time_start = if state.paused { 0.0 } else { time.delta_secs() };
    }
}

/// Track splat count for static scenes once they finish loading.
pub fn track_static_count(
    mut state: ResMut<SplatToyState>,
    assets: Res<Assets<PlanarGaussian3d>>,
    query: Query<&PlanarGaussian3dHandle, With<StaticCloud>>,
) {
    if !state.scenes[state.active_index].is_static() {
        return;
    }
    if state.splat_count > 0 {
        return;
    }
    if let Ok(handle) = query.single() {
        if let Some(cloud) = assets.get(&handle.0) {
            state.splat_count = cloud.position_visibility.len();
        }
    }
}
