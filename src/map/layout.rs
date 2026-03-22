use bevy::prelude::*;
use avian3d::prelude::*;
use crate::game::{GameWorld, TeamSide};
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_floor};
use crate::map::zones::{spawn_zone, spawn_outer_lane, spawn_inner_lane, spawn_central_platform};
use crate::map::MapFloor;

pub fn spawn_map(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    palette: Res<SciFiPalette>,
    existing: Query<(), With<MapFloor>>,
) {
    if !existing.is_empty() {
        return;
    }

    // Infinite floor collider — prevents players and physics objects from falling through.
    // MapFloor marker doubles as the idempotency sentinel for this system.
    commands.spawn((
        RigidBody::Static,
        Collider::half_space(Vec3::Y),
        GameWorld,
        MapFloor,
    ));

    // Play area floor (45×63m — spawn zone floors are spawned by spawn_zone)
    spawn_floor(
        &mut commands, &mut meshes, palette.floor.clone(),
        Vec3::new(0.0, 0.0, 0.0),
        45.0, 63.0,
    );

    // 2. Boundary walls
    // North
    spawn_wall(
        &mut commands, &mut meshes, palette.boundary.clone(),
        Vec3::new(0.0, 2.0, 45.0),
        Vec3::new(45.0, 4.0, 0.4),
    );
    // South
    spawn_wall(
        &mut commands, &mut meshes, palette.boundary.clone(),
        Vec3::new(0.0, 2.0, -45.0),
        Vec3::new(45.0, 4.0, 0.4),
    );
    // East
    spawn_wall(
        &mut commands, &mut meshes, palette.boundary.clone(),
        Vec3::new(22.5, 2.0, 0.0),
        Vec3::new(0.4, 4.0, 90.0),
    );
    // West
    spawn_wall(
        &mut commands, &mut meshes, palette.boundary.clone(),
        Vec3::new(-22.5, 2.0, 0.0),
        Vec3::new(0.4, 4.0, 90.0),
    );

    // 3. Spawn zones (both teams)
    spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
    spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Red);

    // 4. Outer lane buildings (4 total — 2 per side, each at X=±19)
    // Blue half (side=1.0)
    spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, 1.0);
    spawn_outer_lane(&mut commands, &mut meshes, &palette, -19.0, 1.0);
    // Red half (side=-1.0)
    spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, -1.0);
    spawn_outer_lane(&mut commands, &mut meshes, &palette, -19.0, -1.0);

    // 5. Inner lane buildings (4 total — 2 per side, each at X=±7.5)
    // Blue half (side=1.0)
    spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, 1.0);
    spawn_inner_lane(&mut commands, &mut meshes, &palette, -7.5, 1.0);
    // Red half (side=-1.0)
    spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, -1.0);
    spawn_inner_lane(&mut commands, &mut meshes, &palette, -7.5, -1.0);

    // 6. Central platform
    spawn_central_platform(&mut commands, &mut meshes, &palette);
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;
    use crate::game::SpawnPoint;

    fn fake_palette() -> SciFiPalette {
        SciFiPalette {
            floor:      Handle::default(),
            wall:       Handle::default(),
            trim:       Handle::default(),
            boundary:   Handle::default(),
            spawn_blue: Handle::default(),
            spawn_red:  Handle::default(),
        }
    }

    fn make_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::scene::ScenePlugin,
            PhysicsPlugins::default(),
        ));
        app.init_asset::<Mesh>();
        app.insert_resource(fake_palette());
        app
    }

    #[test]
    fn spawn_map_is_idempotent() {
        let mut app = make_app();
        app.add_systems(bevy::app::Update, spawn_map);
        // First update — spawns everything
        app.update();
        let count_after_first = app
            .world_mut()
            .query::<&GameWorld>()
            .iter(app.world())
            .count();
        assert!(count_after_first > 0, "first run should spawn entities");
        // Second update — idempotency guard should prevent new spawns
        app.update();
        let count_after_second = app
            .world_mut()
            .query::<&GameWorld>()
            .iter(app.world())
            .count();
        assert_eq!(
            count_after_second, count_after_first,
            "second run spawned extra entities: first={count_after_first} second={count_after_second}"
        );
    }

    #[test]
    fn spawn_map_has_spawn_points() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, spawn_map);
        app.update();
        let count = app
            .world_mut()
            .query::<&SpawnPoint>()
            .iter(app.world())
            .count();
        assert_eq!(count, 10, "expected 10 spawn points (5 per team), got {count}");
    }

    #[test]
    fn spawn_map_total_entity_count() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, spawn_map);
        app.update();
        let count = app
            .world_mut()
            .query::<&GameWorld>()
            .iter(app.world())
            .count();
        // 1 half-space collider + 1 floor + 4 walls + 16 (zones) + 124 (outer lanes) + 72 (inner lanes) + 57 (central) = 275
        assert_eq!(count, 275, "expected 275 GameWorld entities, got {count}");
    }
}
