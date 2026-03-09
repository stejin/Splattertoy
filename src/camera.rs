use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

/// Marker + state for the orbit camera.
#[derive(Component)]
pub struct OrbitCamera {
    pub focus: Vec3,
    pub distance: f32,
    pub yaw: f32,   // radians
    pub pitch: f32,  // radians (clamped)
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            distance: 5.0,
            yaw: 0.4,
            pitch: 0.4,
        }
    }
}

const ORBIT_SENSITIVITY: f32 = 0.005;
const KEY_ORBIT_SPEED: f32 = 1.5; // radians per second
const PAN_SENSITIVITY: f32 = 0.005;
const ZOOM_SENSITIVITY: f32 = 0.15;
const MIN_DISTANCE: f32 = 0.5;
const MAX_DISTANCE: f32 = 50.0;
const PITCH_MIN: f32 = -std::f32::consts::FRAC_PI_2 + 0.05;
const PITCH_MAX: f32 = std::f32::consts::FRAC_PI_2 - 0.05;

/// System: handle mouse + keyboard input for orbiting, panning, zooming.
pub fn orbit_camera_system(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    mouse_scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    mut query: Query<(&mut OrbitCamera, &mut Transform)>,
) {
    let delta = mouse_motion.delta;
    let scroll = mouse_scroll.delta.y;
    let dt = time.delta_secs();

    for (mut orbit, mut transform) in query.iter_mut() {
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let ctrl_or_cmd = keys.pressed(KeyCode::ControlLeft)
            || keys.pressed(KeyCode::ControlRight)
            || keys.pressed(KeyCode::SuperLeft)
            || keys.pressed(KeyCode::SuperRight);
        let panning = mouse_buttons.pressed(MouseButton::Right)
            || (mouse_buttons.pressed(MouseButton::Left) && (shift || ctrl_or_cmd));

        if panning {
            // Right-drag or Shift/Ctrl/Cmd+left-drag: pan.
            let right = transform.rotation * Vec3::X;
            let up = transform.rotation * Vec3::Y;
            let dist = orbit.distance;
            orbit.focus -= right * delta.x * PAN_SENSITIVITY * dist;
            orbit.focus += up * delta.y * PAN_SENSITIVITY * dist;
        } else if mouse_buttons.pressed(MouseButton::Left) {
            // Left-drag: orbit.
            orbit.yaw -= delta.x * ORBIT_SENSITIVITY;
            orbit.pitch -= delta.y * ORBIT_SENSITIVITY;
            orbit.pitch = orbit.pitch.clamp(PITCH_MIN, PITCH_MAX);
        }

        // WASD: keyboard orbit.
        if keys.pressed(KeyCode::KeyA) { orbit.yaw += KEY_ORBIT_SPEED * dt; }
        if keys.pressed(KeyCode::KeyD) { orbit.yaw -= KEY_ORBIT_SPEED * dt; }
        if keys.pressed(KeyCode::KeyW) { orbit.pitch += KEY_ORBIT_SPEED * dt; }
        if keys.pressed(KeyCode::KeyS) { orbit.pitch -= KEY_ORBIT_SPEED * dt; }
        orbit.pitch = orbit.pitch.clamp(PITCH_MIN, PITCH_MAX);

        // Scroll: zoom.
        if scroll.abs() > 0.0 {
            orbit.distance *= 1.0 - scroll * ZOOM_SENSITIVITY;
            orbit.distance = orbit.distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
        }

        // R: reset camera.
        if keys.just_pressed(KeyCode::KeyR) {
            *orbit = OrbitCamera::default();
        }

        // Apply orbital transform.
        let rot = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
        let offset = rot * Vec3::new(0.0, 0.0, orbit.distance);
        transform.translation = orbit.focus + offset;
        transform.look_at(orbit.focus, Vec3::Y);
    }
}
