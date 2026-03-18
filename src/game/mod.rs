use avian3d::prelude::*;
use bevy::ecs::message::MessageReader;
use bevy::prelude::*;

use crate::player::controller::Player;
use crate::player::controller::spawn_player;
use crate::map::spawn_test_map;
use crate::map::spawn_lights;
use crate::ai::spawn_bots;
use crate::weapons::damage::{DeathEvent, Health, SpawnShield};
use crate::AppState;

// ── Team ─────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TeamSide {
    Blue,
    Red,
}

#[derive(Component, Clone, Copy)]
pub struct Team(pub TeamSide);

// ── Spatial markers ───────────────────────────────────────────────────────────

/// Marker for every entity spawned as part of an active match.
/// All entities with this component are despawned when leaving `AppState::InGame`.
#[derive(Component)]
pub struct GameWorld;

#[derive(Component)]
pub struct SpawnPoint {
    pub team: TeamSide,
}

// ── Despawn after timer ───────────────────────────────────────────────────────

/// Despawn this entity after the timer elapses.
/// Used by ragdoll corpses and one-shot VFX entities.
#[derive(Component)]
pub struct DespawnAfter(pub Timer);

pub fn tick_despawn(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut DespawnAfter)>,
) {
    for (entity, mut marker) in &mut query {
        marker.0.tick(time.delta());
        if marker.0.just_finished() {
            commands.entity(entity).despawn();
        }
    }
}

// ── Respawn ───────────────────────────────────────────────────────────────────

#[derive(Component)]
pub struct Respawning {
    pub timer: f32,
}

// ── Display name (used for kill feed + scoreboard) ────────────────────────────

#[derive(Component)]
pub struct DisplayName(pub String);

// ── Scoreboard ────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct ScoreEntry {
    pub entity: Entity,
    pub name: String,
    pub team: TeamSide,
    pub kills: u32,
    pub deaths: u32,
}

#[derive(Resource, Default)]
pub struct Scoreboard {
    pub entries: Vec<ScoreEntry>,
    pub blue_kills: u32,
    pub red_kills: u32,
}

impl Scoreboard {
    pub fn register(&mut self, entity: Entity, name: impl Into<String>, team: TeamSide) {
        self.entries.push(ScoreEntry {
            entity,
            name: name.into(),
            team,
            kills: 0,
            deaths: 0,
        });
    }

    pub fn record_kill(&mut self, killer: Entity, victim: Entity) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.entity == killer) {
            e.kills += 1;
            match e.team {
                TeamSide::Blue => self.blue_kills += 1,
                TeamSide::Red => self.red_kills += 1,
            }
        }
        if let Some(e) = self.entries.iter_mut().find(|e| e.entity == victim) {
            e.deaths += 1;
        }
    }
}

// ── Kill feed ─────────────────────────────────────────────────────────────────

pub struct KillEntry {
    pub text: String,
    pub timer: f32,
}

#[derive(Resource, Default)]
pub struct KillFeed(pub Vec<KillEntry>);

// ── Match state ───────────────────────────────────────────────────────────────

pub enum MatchPhase {
    InProgress,
    EndScreen { timer: f32, winning_team: TeamSide },
}

impl Default for MatchPhase {
    fn default() -> Self {
        MatchPhase::InProgress
    }
}

#[derive(Resource)]
pub struct MatchState {
    pub phase: MatchPhase,
    pub kill_limit: u32,
}

impl Default for MatchState {
    fn default() -> Self {
        Self {
            phase: MatchPhase::InProgress,
            kill_limit: 30,
        }
    }
}

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Scoreboard>()
            .init_resource::<MatchState>()
            .init_resource::<KillFeed>()
            .add_systems(
                OnEnter(AppState::InGame),
                (
                    reset_match_state,
                    register_entities
                        .after(spawn_player)
                        .after(spawn_test_map)
                        .after(spawn_bots),
                    spawn_player.after(reset_match_state),
                    spawn_test_map.after(reset_match_state),
                    spawn_lights.after(reset_match_state),
                    spawn_bots.after(reset_match_state),
                ),
            )
            .add_systems(
                Update,
                (track_deaths, tick_respawning, tick_spawn_shield, tick_match, tick_kill_feed, tick_despawn)
                    .run_if(in_state(AppState::InGame)),
            )
            // Despawn only when returning to MainMenu (covers both InGame→Menu and Paused→Menu).
            .add_systems(OnEnter(AppState::MainMenu), despawn_game_world);
    }
}

// ── Systems ───────────────────────────────────────────────────────────────────

fn reset_match_state(
    game_world: Query<(), With<GameWorld>>,
    mut scoreboard: ResMut<Scoreboard>,
    mut match_state: ResMut<MatchState>,
    mut kill_feed: ResMut<KillFeed>,
) {
    // Skip reset when resuming from Paused (world entities still alive).
    if !game_world.is_empty() { return; }
    *scoreboard = Scoreboard::default();
    *match_state = MatchState::default();
    *kill_feed = KillFeed::default();
}

fn despawn_game_world(mut commands: Commands, query: Query<Entity, With<GameWorld>>) {
    for e in &query {
        commands.entity(e).despawn();
    }
}

/// Register all named entities in the scoreboard once after startup.
fn register_entities(
    query: Query<(Entity, &DisplayName, &Team)>,
    mut scoreboard: ResMut<Scoreboard>,
) {
    for (entity, name, team) in &query {
        scoreboard.register(entity, name.0.clone(), team.0);
    }
}

fn track_deaths(
    mut death_reader: MessageReader<DeathEvent>,
    name_query: Query<&DisplayName>,
    player_check: Query<Has<Player>>,
    mut scoreboard: ResMut<Scoreboard>,
    mut kill_feed: ResMut<KillFeed>,
    mut commands: Commands,
) {
    for event in death_reader.read() {
        scoreboard.record_kill(event.killed_by, event.entity);

        let killer = name_query
            .get(event.killed_by)
            .map(|n| n.0.as_str())
            .unwrap_or("?")
            .to_string();
        let victim = name_query
            .get(event.entity)
            .map(|n| n.0.as_str())
            .unwrap_or("?")
            .to_string();

        kill_feed.0.push(KillEntry {
            text: format!("{killer}  ✕  {victim}"),
            timer: 5.0,
        });
        if kill_feed.0.len() > 5 {
            kill_feed.0.remove(0);
        }

        let is_player = player_check.get(event.entity).unwrap_or(false);
        let mut cmd = commands.entity(event.entity);
        cmd.insert(Respawning { timer: 5.0 });
        // Bots: hide. Player: keep visible (hiding deactivates the camera child).
        if !is_player {
            cmd.insert(Visibility::Hidden);
        }
    }
}

fn tick_respawning(
    mut commands: Commands,
    mut query: Query<(
        Entity,
        &mut Respawning,
        &mut Transform,
        &mut Health,
        &Team,
        &mut LinearVelocity,
        &mut GravityScale,
        Has<Player>,
    )>,
    spawn_points: Query<(&SpawnPoint, &Transform), Without<Respawning>>,
    time: Res<Time>,
) {
    for (entity, mut respawning, mut transform, mut health, team, mut velocity, mut gravity, is_player) in
        &mut query
    {
        velocity.0 = Vec3::ZERO;

        if is_player {
            // Player: freeze in place, disable gravity so they float at death spot.
            gravity.0 = 0.0;
        } else {
            // Bots: move underground so they don't block the play area.
            transform.translation.y = -100.0;
        }

        respawning.timer -= time.delta_secs();
        if respawning.timer > 0.0 {
            continue;
        }

        // Pick a spawn point for this team.
        let spawn_pos = spawn_points
            .iter()
            .filter(|(sp, _)| sp.team == team.0)
            .map(|(_, t)| t.translation)
            .next()
            .unwrap_or(Vec3::new(0.0, 2.0, 0.0));

        transform.translation = spawn_pos;
        health.current = health.max;
        gravity.0 = 2.0; // restore

        commands
            .entity(entity)
            .remove::<Respawning>()
            .remove::<crate::heroes::abilities::KineticCharge>()
            .insert(Visibility::Visible)
            .insert(SpawnShield { timer: 3.0 });
    }
}

fn tick_spawn_shield(
    mut commands: Commands,
    mut query: Query<(Entity, &mut SpawnShield)>,
    time: Res<Time>,
) {
    for (entity, mut shield) in &mut query {
        shield.timer -= time.delta_secs();
        if shield.timer <= 0.0 {
            commands.entity(entity).remove::<SpawnShield>();
        }
    }
}

fn tick_match(
    mut match_state: ResMut<MatchState>,
    scoreboard: Res<Scoreboard>,
    time: Res<Time>,
) {
    match &mut match_state.phase {
        MatchPhase::InProgress => {
            if scoreboard.blue_kills >= match_state.kill_limit {
                match_state.phase = MatchPhase::EndScreen {
                    timer: 10.0,
                    winning_team: TeamSide::Blue,
                };
            } else if scoreboard.red_kills >= match_state.kill_limit {
                match_state.phase = MatchPhase::EndScreen {
                    timer: 10.0,
                    winning_team: TeamSide::Red,
                };
            }
        }
        MatchPhase::EndScreen { timer, .. } => {
            *timer -= time.delta_secs();
            if *timer <= 0.0 {
                match_state.phase = MatchPhase::InProgress;
            }
        }
    }
}

fn tick_kill_feed(mut kill_feed: ResMut<KillFeed>, time: Res<Time>) {
    for entry in &mut kill_feed.0 {
        entry.timer -= time.delta_secs();
    }
    kill_feed.0.retain(|e| e.timer > 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;

    #[test]
    fn despawn_after_removes_entity_when_timer_expires() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, tick_despawn)
            // Each call to app.update() advances time by 60 ms of real (and virtual) time.
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(60),
            ));

        let entity = app
            .world_mut()
            .spawn(DespawnAfter(Timer::from_seconds(0.1, TimerMode::Once)))
            .id();

        // First update: delta is 0 (no previous instant), timer stays at 0 ms
        app.update();
        assert!(app.world().get_entity(entity).is_ok(), "entity should still exist after first tick");

        // Second update: delta = 60 ms, timer reaches 60 ms — not expired yet
        app.update();
        assert!(app.world().get_entity(entity).is_ok(), "entity should still exist after second tick");

        // Third update: delta = 60 ms, timer reaches 120 ms — just_finished fires
        app.update();

        assert!(app.world().get_entity(entity).is_err(), "entity should have been despawned");
    }
}
