use bevy::prelude::*;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_floor};
use crate::game::{GameWorld, SpawnPoint, TeamSide};

pub fn spawn_zone(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    team: TeamSide,
) {
    let side = match team {
        TeamSide::Blue =>  1.0_f32,
        TeamSide::Red  => -1.0_f32,
    };

    let floor_mat = match team {
        TeamSide::Blue => palette.spawn_blue.clone(),
        TeamSide::Red  => palette.spawn_red.clone(),
    };

    // Spawn floor — 45m wide × 13.5m deep, centred at (0, 0, side*38.25)
    spawn_floor(
        commands,
        meshes,
        floor_mat,
        Vec3::new(0.0, 0.0, side * 38.25),
        45.0,
        13.5,
    );

    // Divider wall — two segments at Z = side * 31.5
    // Left segment: X = -22.5 to -3, width 19.5m
    spawn_wall(
        commands,
        meshes,
        palette.wall.clone(),
        Vec3::new((-22.5 + -3.0) / 2.0, 1.5, side * 31.5),
        Vec3::new(19.5, 3.0, 0.4),
    );
    // Right segment: X = +3 to +22.5, width 19.5m
    spawn_wall(
        commands,
        meshes,
        palette.wall.clone(),
        Vec3::new((3.0 + 22.5) / 2.0, 1.5, side * 31.5),
        Vec3::new(19.5, 3.0, 0.4),
    );

    // 5 spawn points
    let spawn_x_positions = [-18.0_f32, -9.0, 0.0, 9.0, 18.0];
    for x in spawn_x_positions {
        let pos = Vec3::new(x, 2.0, side * 38.0); // Y=2.0: player capsule spawns above floor level
        commands.spawn((
            Transform::from_translation(pos),
            SpawnPoint { team },
            GameWorld,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;

    fn make_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::scene::ScenePlugin,
            PhysicsPlugins::default(),
        ));
        app.init_asset::<Mesh>();
        app
    }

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

    #[test]
    fn blue_spawn_zone_has_5_spawn_points() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&SpawnPoint>()
            .iter(app.world())
            .count();
        assert_eq!(count, 5);
    }

    #[test]
    fn blue_spawn_points_are_at_positive_z() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
        });
        app.update();
        let translations: Vec<Vec3> = app
            .world_mut()
            .query::<(&SpawnPoint, &Transform)>()
            .iter(app.world())
            .map(|(_, t)| t.translation)
            .collect();
        assert!(!translations.is_empty(), "expected spawn points");
        for t in &translations {
            assert!(t.z > 0.0, "expected Z > 0, got {}", t.z);
        }
    }

    #[test]
    fn red_spawn_points_are_at_negative_z() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Red);
        });
        app.update();
        let translations: Vec<Vec3> = app
            .world_mut()
            .query::<(&SpawnPoint, &Transform)>()
            .iter(app.world())
            .map(|(_, t)| t.translation)
            .collect();
        assert!(!translations.is_empty(), "expected spawn points");
        for t in &translations {
            assert!(t.z < 0.0, "expected Z < 0, got {}", t.z);
        }
    }

    #[test]
    fn blue_spawn_points_have_correct_team() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
        });
        app.update();
        let teams: Vec<TeamSide> = app
            .world_mut()
            .query::<&SpawnPoint>()
            .iter(app.world())
            .map(|sp| sp.team)
            .collect();
        assert!(!teams.is_empty(), "expected spawn points");
        for team in &teams {
            assert_eq!(*team, TeamSide::Blue, "expected Blue team, got {:?}", team);
        }
    }

    #[test]
    fn red_spawn_points_have_correct_team() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Red);
        });
        app.update();
        let teams: Vec<TeamSide> = app
            .world_mut()
            .query::<&SpawnPoint>()
            .iter(app.world())
            .map(|sp| sp.team)
            .collect();
        assert!(!teams.is_empty(), "expected spawn points");
        for team in &teams {
            assert_eq!(*team, TeamSide::Red, "expected Red team, got {:?}", team);
        }
    }

    #[test]
    fn red_spawn_zone_has_5_spawn_points() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Red);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&SpawnPoint>()
            .iter(app.world())
            .count();
        assert_eq!(count, 5);
    }
}
