use bevy::prelude::*;
use crate::AppState;

mod palette;
mod builders;
mod layout;
mod zones;

pub use layout::spawn_map;
pub use palette::init_palette;

pub struct MapPlugin;

/// System set used for cross-plugin ordering.
/// `GamePlugin` constrains `register_entities` to run after `MapSet::Spawned`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapSet {
    Spawned,
}

/// Marker placed on the directional light entity.
/// Used by spawn_lights idempotency guard.
#[derive(Component)]
pub struct MapLight;

/// Marker placed on the infinite floor collider spawned by spawn_map.
/// Used as the idempotency guard — avoids false positives from GameWorld
/// entities created by spawn_lights or spawn_player in the same schedule.
#[derive(Component)]
pub struct MapFloor;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(OnEnter(AppState::InGame), MapSet::Spawned);
        app.add_systems(
            OnEnter(AppState::InGame),
            (
                init_palette,
                spawn_map.after(init_palette).in_set(MapSet::Spawned),
                spawn_lights.after(init_palette), // lights excluded from MapSet::Spawned — not needed for entity registration
            ),
        );
    }
}

pub(crate) fn spawn_lights(
    mut commands: Commands,
    lights: Query<(), With<MapLight>>,
) {
    if !lights.is_empty() { return; }

    use crate::game::GameWorld;

    commands.spawn((
        GameWorld,
        MapLight,
        DirectionalLight {
            illuminance: 8_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, -0.4, 0.0)),
    ));

    commands.spawn((
        GameWorld,
        MapLight,
        AmbientLight {
            color: Color::WHITE,
            brightness: 150.0,
            affects_lightmapped_meshes: false,
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_lights_is_idempotent() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.world_mut().spawn(MapLight);
        app.add_systems(bevy::app::Startup, spawn_lights);
        app.update();
        let count = app.world_mut().query::<&MapLight>().iter(app.world()).count();
        assert_eq!(count, 1, "idempotency guard should prevent second spawn");
    }

    #[test]
    fn spawn_lights_spawns_on_first_call() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(bevy::app::Startup, spawn_lights);
        app.update();
        // Now both the DirectionalLight and AmbientLight entities carry MapLight
        let count = app.world_mut().query::<&MapLight>().iter(app.world()).count();
        assert_eq!(count, 2, "first call should spawn two MapLight entities (directional + ambient)");
    }
}
