// ============================================================================
// Splattertoy — GPU Scene Shader
// ============================================================================
//
// This compute shader runs every frame. Each thread controls one splat.
// Edit the `generate()` function below to create your scene.
//
// Available inputs:
//   uniforms.time       — seconds since scene start (pauses when paused)
//   uniforms.count      — total splat count
//   globals.time        — absolute engine time (never pauses)
//   globals.delta_time  — frame delta in seconds
//   uniforms.time_start — effective delta (0 when paused)
//
// Grid helpers:
//   index_to_grid(index) → vec3<u32>   linear index to 3D grid coordinate
//   grid_to_world(grid)  → vec3<f32>   grid coordinate to [-1, 1]³ world pos
//
// Per-splat outputs (write these for each index):
//   set_position(index, pos)              xyz world position
//   set_visible(index, v)                 1.0 = visible, 0.0 = hidden
//   set_color(index, rgb)                 base color (vec3, 0–1 range)
//   set_scale(index, s)                   xyz radius per axis
//   set_opacity(index, a)                 0.0–1.0
//   set_rotation(index, quat)             orientation quaternion (w,x,y,z)
// ============================================================================

// --- Grid resolution (splats per axis — total = GRID_RES³) -----------------
const GRID_RES: u32 = 80u;

// --- Bindings (match the bevy_gaussian_splatting pipeline layout) -----------

struct Globals {
    time: f32,
    delta_time: f32,
    frame_count: u32,
}

struct GaussianUniforms {
    transform: mat4x4<f32>,
    global_opacity: f32,
    global_scale: f32,
    count: u32,
    count_root_ceil: u32,
    time: f32,
    time_start: f32,
    time_stop: f32,
    num_classes: u32,
    color_space: u32,
    min: vec4<f32>,
    max: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> uniforms: GaussianUniforms;

@group(2) @binding(0) var<storage, read_write> position_visibility: array<vec4<f32>>;
@group(2) @binding(1) var<storage, read_write> spherical_harmonics: array<array<f32, 48>>;
@group(2) @binding(2) var<storage, read_write> rotation_quat: array<vec4<f32>>;
@group(2) @binding(3) var<storage, read_write> scale_opacity: array<vec4<f32>>;

// --- Helper functions -------------------------------------------------------

fn index_to_grid(index: u32) -> vec3<u32> {
    let z = index % GRID_RES;
    let y = (index / GRID_RES) % GRID_RES;
    let x = index / (GRID_RES * GRID_RES);
    return vec3<u32>(x, y, z);
}

fn grid_to_world(grid: vec3<u32>) -> vec3<f32> {
    return (vec3<f32>(grid) + 0.5) / f32(GRID_RES) * 2.0 - 1.0;
}

fn set_position(index: u32, pos: vec3<f32>) {
    let vis = position_visibility[index].w;
    position_visibility[index] = vec4<f32>(pos, vis);
}

fn set_visible(index: u32, v: f32) {
    let pos = position_visibility[index].xyz;
    position_visibility[index] = vec4<f32>(pos, v);
}

fn set_color(index: u32, color: vec3<f32>) {
    spherical_harmonics[index][0] = color.x;
    spherical_harmonics[index][1] = color.y;
    spherical_harmonics[index][2] = color.z;
}

fn set_scale(index: u32, s: vec3<f32>) {
    let opacity = scale_opacity[index].w;
    scale_opacity[index] = vec4<f32>(s, opacity);
}

fn set_opacity(index: u32, a: f32) {
    let s = scale_opacity[index].xyz;
    scale_opacity[index] = vec4<f32>(s, a);
}

fn set_rotation(index: u32, q: vec4<f32>) {
    rotation_quat[index] = q;
}

// ============================================================================
// YOUR SCENE — edit below
// ============================================================================

@compute @workgroup_size(256)
fn generate(@builtin(global_invocation_id) gid: vec3<u32>) {
    let index = gid.x;
    if index >= uniforms.count { return; }

    let grid = index_to_grid(index);
    let p    = grid_to_world(grid);      // normalised position in [-1, 1]³
    
    let t    = uniforms.time;

    // --- Pulsating sphere with ripple displacement --------------------------
    let radius = 0.5 + 0.08 * (sin(t) * 2.0);
    let d      = length(p) - radius;
    let ripple = 0.03 * (p.y * 12.0 - cos(p.y*t) * 4.0);
    let shell  = smoothstep(0.06, 0.0, abs(d + ripple));

    // Position: expand into a 4-unit cube centred at origin.
    let world_pos = p * 2.0;

    // Color: map XYZ to RGB.
    let color = p * 1.5 + 0.5 + 0.5;

    // Splat size: uniform, proportional to grid spacing.
    let size = 4.0 / f32(GRID_RES) * 0.55;

    // Write outputs.
    position_visibility[index] = vec4<f32>(world_pos, shell);
    set_color(index, color);
    scale_opacity[index] = vec4<f32>(size, size, size, shell * 0.9999);
}
