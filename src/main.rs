use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;
use bevy::window::PresentMode;
use bevy_gaussian_splatting::{GaussianCamera, GaussianSplattingPlugin};

mod camera;
mod generator;
mod generators;
mod gpu_animate;
mod splat_engine;
mod ui;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Splattertoy".to_string(),
                resolution: (1280u32, 720u32).into(),
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(GaussianSplattingPlugin)
        .add_plugins(gpu_animate::GpuAnimatePlugin)
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .insert_resource(splat_engine::SplatToyState::default())
        .init_resource::<gpu_animate::GpuAnimateState>()
        .add_systems(Startup, (setup_scene, splat_engine::spawn_cloud, ui::spawn_ui))
        .add_systems(Update, (
            splat_engine::handle_input,
            splat_engine::switch_scene.after(splat_engine::handle_input),
            splat_engine::regenerate_cloud.after(splat_engine::switch_scene),
            splat_engine::sync_cloud_time.after(splat_engine::regenerate_cloud),
            splat_engine::track_static_count,
            camera::orbit_camera_system,
        ))
        .add_systems(Update, (
            ui::update_info_text,
            ui::update_stats_text,
        ))
        .run();
}

fn setup_scene(mut commands: Commands) {
    // Camera with orbit controls + gaussian rendering.
    commands.spawn((
        Camera3d::default(),
        Tonemapping::None,
        GaussianCamera::default(),
        camera::OrbitCamera::default(),
        Transform::from_xyz(0.0, 2.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Subtle ambient light (helps with dark background contrast).
    commands.spawn((
        DirectionalLight {
            illuminance: 10_000.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.5, 0.3, 0.0)),
    ));
}
