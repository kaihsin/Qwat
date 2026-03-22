use bevy::prelude::*;

#[derive(Resource)]
pub struct SciFiPalette {
    pub floor:        Handle<StandardMaterial>,
    pub wall:         Handle<StandardMaterial>,
    pub trim:         Handle<StandardMaterial>,
    pub boundary:     Handle<StandardMaterial>,
    pub spawn_blue:   Handle<StandardMaterial>,
    pub spawn_red:    Handle<StandardMaterial>,
}

pub fn init_palette(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let trim_color = Color::srgb(0.1, 0.4, 1.0);
    let palette = SciFiPalette {
        floor: materials.add(StandardMaterial {
            base_color: Color::srgb(0.75, 0.78, 0.82),
            ..default()
        }),
        wall: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.58, 0.62),
            ..default()
        }),
        trim: materials.add(StandardMaterial {
            base_color: trim_color,
            emissive: LinearRgba::from(trim_color) * 3.0,
            ..default()
        }),
        boundary: materials.add(StandardMaterial {
            base_color: Color::srgb(0.35, 0.38, 0.42),
            ..default()
        }),
        spawn_blue: materials.add(StandardMaterial {
            base_color: Color::srgb(0.15, 0.25, 0.55),
            ..default()
        }),
        spawn_red: materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.15, 0.15),
            ..default()
        }),
    };
    commands.insert_resource(palette);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert_test_palette(mut commands: Commands) {
        commands.insert_resource(SciFiPalette {
            floor:      Handle::default(),
            wall:       Handle::default(),
            trim:       Handle::default(),
            boundary:   Handle::default(),
            spawn_blue: Handle::default(),
            spawn_red:  Handle::default(),
        });
    }

    #[test]
    fn scifi_palette_resource_can_be_inserted() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(bevy::app::Startup, insert_test_palette);
        app.update();
        assert!(app.world().get_resource::<SciFiPalette>().is_some());
    }
}
