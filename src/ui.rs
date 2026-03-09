use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;

use crate::splat_engine::SplatToyState;

/// Marker for the info text (top-left).
#[derive(Component)]
pub struct InfoText;

/// Marker for the stats text (top-right).
#[derive(Component)]
pub struct StatsText;

/// Marker for the help text (bottom).
#[derive(Component)]
pub struct HelpText;

pub fn spawn_ui(mut commands: Commands) {
    // ── Top-left: generator info ────────────────────────────────────
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(16.0),
            top: Val::Px(16.0),
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::WHITE),
                InfoText,
            ));
        });

    // ── Top-right: stats ────────────────────────────────────────────
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.0),
            top: Val::Px(16.0),
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                TextColor(Color::srgba(0.8, 0.8, 0.8, 0.9)),
                StatsText,
            ));
        });

    // ── Bottom-center: controls help ────────────────────────────────
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(16.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((
                Text::new("[Left/Right] switch  [Space] pause  [R] reset time  [Home] reset camera"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgba(0.6, 0.6, 0.6, 0.7)),
                HelpText,
            ));
        });
}

pub fn update_info_text(
    state: Res<SplatToyState>,
    mut query: Query<&mut Text, With<InfoText>>,
) {
    if let Ok(mut text) = query.single_mut() {
        let scene = &state.scenes[state.active_index];
        let paused = if state.paused { " [PAUSED]" } else { "" };
        **text = format!(
            "{} ({}/{}){}\n{}",
            scene.name(),
            state.active_index + 1,
            state.scenes.len(),
            paused,
            scene.description(),
        );
    }
}

pub fn update_stats_text(
    state: Res<SplatToyState>,
    diagnostics: Res<DiagnosticsStore>,
    mut query: Query<&mut Text, With<StatsText>>,
) {
    if let Ok(mut text) = query.single_mut() {
        let fps = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())
            .unwrap_or(0.0);
        **text = format!(
            "splats: {}  fps: {:.0}  t: {:.1}s",
            state.splat_count, fps, state.time,
        );
    }
}
