use avian3d::prelude::LinearVelocity;
use bevy::animation::prelude::*;
use bevy::prelude::*;
use crate::player::controller::{Player, SprintAbility};
use crate::ai::bot::BotController;

/// Pre-built animation graph for the soldier GLB, shared by player and all bots.
#[derive(Resource)]
pub struct SoldierAnimationAssets {
    pub graph:     Handle<AnimationGraph>,
    pub walk_node: AnimationNodeIndex,
    pub run_node:  AnimationNodeIndex,
}

/// Tracks current animation state to avoid restarting a clip every frame.
#[derive(Component, PartialEq, Eq)]
pub enum HeroAnimState { Idle, Walk, Run }

/// Inserted on an `AnimationPlayer` entity to link it back to its owning hero entity.
#[derive(Component)]
pub struct HeroAnimPlayer {
    pub owner: Entity,
}

/// Startup: load walk/run clips and build the shared `AnimationGraph`.
///
/// Animation indices in `models/soldier.glb`:
///   0 = Run_02 | 1 = Run_and_Shoot | 2 = Running | 3 = Walking
pub fn setup_soldier_animations(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let walk: Handle<AnimationClip> = asset_server.load("models/soldier.glb#Animation3");
    let run:  Handle<AnimationClip> = asset_server.load("models/soldier.glb#Animation2");

    let mut graph = AnimationGraph::new();
    let walk_node = graph.add_clip(walk, 1.0, graph.root);
    let run_node  = graph.add_clip(run,  1.0, graph.root);
    let graph_handle = graphs.add(graph);

    commands.insert_resource(SoldierAnimationAssets { graph: graph_handle, walk_node, run_node });
}

/// Observer: fires whenever an `AnimationPlayer` is added to the world.
/// Walks up the hierarchy to find the owning player/bot entity, then wires
/// the animation graph and starts the walk clip.
pub fn on_animation_player_added(
    trigger: On<Add, AnimationPlayer>,
    parent_query: Query<&ChildOf>,
    player_query: Query<Entity, With<Player>>,
    bot_query: Query<Entity, With<BotController>>,
    assets: Option<Res<SoldierAnimationAssets>>,
    mut anim_players: Query<&mut AnimationPlayer>,
    mut commands: Commands,
) {
    let Some(assets) = assets else { return };
    let anim_entity = trigger.entity;

    // Walk up the hierarchy to find the player or bot root entity.
    let mut cursor = anim_entity;
    let owner = loop {
        if player_query.get(cursor).is_ok() { break Some(cursor); }
        if bot_query.get(cursor).is_ok()    { break Some(cursor); }
        match parent_query.get(cursor) {
            Ok(child_of) => cursor = child_of.0,
            Err(_) => break None,
        }
    };
    let Some(owner) = owner else { return };

    commands.entity(anim_entity)
        .insert(AnimationGraphHandle(assets.graph.clone()))
        .insert(HeroAnimPlayer { owner })
        .insert(HeroAnimState::Walk);

    if let Ok(mut player) = anim_players.get_mut(anim_entity) {
        player.play(assets.walk_node).repeat();
    }
}

/// Update: checks the owning entity's horizontal velocity and sprint state,
/// then switches the animation clip when the desired state changes.
pub fn tick_hero_animations(
    assets: Option<Res<SoldierAnimationAssets>>,
    mut anim_query: Query<(&mut AnimationPlayer, &HeroAnimPlayer, &mut HeroAnimState)>,
    velocity_query: Query<(&LinearVelocity, Option<&SprintAbility>)>,
) {
    let Some(assets) = assets else { return };

    for (mut anim_player, hero_anim, mut state) in &mut anim_query {
        let Ok((vel, sprint)) = velocity_query.get(hero_anim.owner) else { continue };

        let horiz_speed = Vec2::new(vel.x, vel.z).length();
        let is_sprinting = sprint.map(|s| s.active).unwrap_or(false);

        let desired = if horiz_speed > 0.5 {
            if is_sprinting { HeroAnimState::Run } else { HeroAnimState::Walk }
        } else {
            HeroAnimState::Idle
        };

        if *state == desired { continue; }
        *state = desired;

        match *state {
            HeroAnimState::Walk => { anim_player.stop_all(); anim_player.play(assets.walk_node).repeat(); }
            HeroAnimState::Run  => { anim_player.stop_all(); anim_player.play(assets.run_node).repeat(); }
            HeroAnimState::Idle => { anim_player.stop_all(); }
        }
    }
}
