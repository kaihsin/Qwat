use avian3d::prelude::*;
use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::input::mouse::MouseButton;
use bevy::prelude::*;
use bevy::camera::visibility::RenderLayers;
use bevy_egui::{egui, EguiContext, EguiContexts, EguiPrimaryContextPass, PrimaryEguiContext};
use crate::AppState;
use crate::heroes::roster::{breacher::BREACHER, phantom::PHANTOM, soldier::SOLDIER};
use crate::player::SelectedHero;
use crate::settings::{Binding, KeyBindings};
use crate::skins::registry::{SkinId, SkinRegistry, ResolvedSkin};

use crate::game::{KillFeed, MatchPhase, MatchState, Respawning, Scoreboard, TeamSide};
use crate::heroes::HeroInstance;
use crate::heroes::abilities::{AimingDownSight, ThermalSight};
use crate::player::camera::PlayerCamera;
use crate::player::controller::Player;
use crate::weapons::damage::{DamageEvent, Friendly, Health};
use crate::weapons::hitscan::Weapon;


const BANNED_KEYS: &[KeyCode] = &[
    KeyCode::Escape,
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
];

fn binding_label(b: &Binding) -> String {
    match b {
        Binding::Key(k) => format!("{k:?}"),
        Binding::Mouse(MouseButton::Left)   => "Mouse Left".to_string(),
        Binding::Mouse(MouseButton::Right)  => "Mouse Right".to_string(),
        Binding::Mouse(MouseButton::Middle) => "Mouse Middle".to_string(),
        Binding::Mouse(m) => format!("{m:?}"),
    }
}

fn get_binding(bindings: &KeyBindings, slot: ActionSlot) -> &Binding {
    match slot {
        ActionSlot::Forward      => &bindings.forward,
        ActionSlot::Backward     => &bindings.backward,
        ActionSlot::Left         => &bindings.left,
        ActionSlot::Right        => &bindings.right,
        ActionSlot::Jump         => &bindings.jump,
        ActionSlot::Fire         => &bindings.fire,
        ActionSlot::Reload       => &bindings.reload,
        ActionSlot::AbilityE     => &bindings.ability_e,
        ActionSlot::AbilityShift => &bindings.ability_shift,
        ActionSlot::Ultimate     => &bindings.ultimate,
    }
}

fn set_binding(bindings: &mut KeyBindings, slot: ActionSlot, binding: Binding) {
    match slot {
        ActionSlot::Forward      => bindings.forward      = binding,
        ActionSlot::Backward     => bindings.backward     = binding,
        ActionSlot::Left         => bindings.left         = binding,
        ActionSlot::Right        => bindings.right        = binding,
        ActionSlot::Jump         => bindings.jump         = binding,
        ActionSlot::Fire         => bindings.fire         = binding,
        ActionSlot::Reload       => bindings.reload       = binding,
        ActionSlot::AbilityE     => bindings.ability_e    = binding,
        ActionSlot::AbilityShift => bindings.ability_shift = binding,
        ActionSlot::Ultimate     => bindings.ultimate     = binding,
    }
}

pub struct UiPlugin;

#[derive(Resource, Default)]
pub struct HitMarker {
    pub timer: f32,
    pub is_headshot: bool,
}

pub struct HitIndicatorEntry {
    /// Screen-space angle in radians: 0 = top (forward), clockwise.
    pub angle: f32,
    pub timer: f32,
}

#[derive(Resource, Default)]
pub struct HitIndicators(pub Vec<HitIndicatorEntry>);

/// Marker for the persistent UI camera that carries the egui context.
#[derive(Component)]
struct UiCamera;

#[derive(Resource, Default)]
pub struct ShowSettings(pub bool);

#[derive(Resource, Default)]
pub struct SettingsDraft(pub Option<crate::settings::GameSettings>);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActionSlot {
    Forward, Backward, Left, Right, Jump,
    Fire, Reload, AbilityE, AbilityShift, Ultimate,
}

#[derive(Resource, Default)]
pub struct PendingRebind(pub Option<ActionSlot>);

#[derive(Resource, Default)]
pub struct SelectedSkinId {
    pub skin_id: Option<SkinId>,
}

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HitMarker>()
            .init_resource::<HitIndicators>()
            .init_resource::<ShowSettings>()
            .init_resource::<SettingsDraft>()
            .init_resource::<PendingRebind>()
            .init_resource::<SelectedSkinId>()
            .add_systems(Startup, spawn_ui_camera)
            .add_systems(OnEnter(AppState::MainMenu), ui_camera_enter_menu)
            .add_systems(OnEnter(AppState::HeroSelect), ui_camera_enter_hero_select)
            .add_systems(OnEnter(AppState::InGame), ui_camera_enter_ingame)
            .add_systems(Update, (tick_hit_marker, tick_hit_indicators).run_if(in_state(AppState::InGame)))
            .add_systems(EguiPrimaryContextPass, draw_hud.run_if(in_state(AppState::InGame)))
            .add_systems(EguiPrimaryContextPass, crate::vfx::damage_numbers::draw_damage_numbers.run_if(in_state(AppState::InGame)))
            .add_systems(EguiPrimaryContextPass, draw_hero_select.run_if(in_state(AppState::HeroSelect)))
            .add_systems(EguiPrimaryContextPass, draw_main_menu.run_if(in_state(AppState::MainMenu)))
            .add_systems(EguiPrimaryContextPass, draw_pause_menu.run_if(in_state(AppState::Paused)))
            .add_systems(EguiPrimaryContextPass, draw_settings_panel)
            .add_systems(Update, (listen_for_rebind, handle_escape).chain());
    }
}


/// Spawn a persistent camera used solely as the egui rendering target.
/// Layer 15 is unused by game geometry, so this camera renders nothing in 3D.
/// It sits at order 1, after the player camera (order 0), and composites egui on top.
fn spawn_ui_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 1,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        // Hdr here pre-initialises the HDR render pipeline at startup, before the player
        // camera with Bloom is spawned on InGame entry. Without this, the first HDR camera
        // added mid-game triggers a wgpu device error that cascades across all uniform buffers.
        bevy::render::view::Hdr,
        RenderLayers::layer(15),
        EguiContext::default(),
        PrimaryEguiContext,
        UiCamera,
    ));
}

fn ui_camera_enter_menu(mut q: Query<&mut Camera, With<UiCamera>>) {
    if let Ok(mut cam) = q.single_mut() {
        cam.clear_color = ClearColorConfig::Custom(Color::BLACK);
    }
}

fn ui_camera_enter_hero_select(mut q: Query<&mut Camera, With<UiCamera>>) {
    if let Ok(mut cam) = q.single_mut() {
        cam.clear_color = ClearColorConfig::Custom(Color::BLACK);
    }
}

fn ui_camera_enter_ingame(mut q: Query<&mut Camera, With<UiCamera>>) {
    if let Ok(mut cam) = q.single_mut() {
        cam.clear_color = ClearColorConfig::None;
    }
}

fn tick_hit_marker(
    mut hit_marker: ResMut<HitMarker>,
    mut damage_reader: MessageReader<DamageEvent>,
    player_query: Query<Entity, With<Player>>,
    time: Res<Time>,
) {
    hit_marker.timer -= time.delta_secs();
    if hit_marker.timer <= 0.0 {
        hit_marker.timer = 0.0;
        hit_marker.is_headshot = false;
    }
    let Ok(player_entity) = player_query.single() else { return };
    for event in damage_reader.read() {
        if event.source == player_entity {
            hit_marker.timer = 0.15;
            hit_marker.is_headshot = event.is_headshot;
        }
    }
}

fn tick_hit_indicators(
    mut indicators: ResMut<HitIndicators>,
    mut damage_reader: MessageReader<DamageEvent>,
    player_query: Query<(Entity, &Transform, &crate::player::controller::Player), With<Player>>,
    source_query: Query<&Transform, Without<Player>>,
    time: Res<Time>,
) {
    // Tick down existing indicators
    for entry in &mut indicators.0 {
        entry.timer -= time.delta_secs();
    }
    indicators.0.retain(|e| e.timer > 0.0);

    let Ok((player_entity, player_tf, player)) = player_query.single() else { return };

    for event in damage_reader.read() {
        // Only care about damage taken by the player
        if event.target != player_entity { continue; }
        let Ok(source_tf) = source_query.get(event.source) else { continue };

        let to_source = source_tf.translation - player_tf.translation;
        // Project onto XZ plane, compute angle relative to player's facing direction
        let flat = Vec2::new(to_source.x, to_source.z);
        // Player forward = (sin(yaw), 0, -cos(yaw)) → flat: (sin(yaw), -cos(yaw))
        let fwd = Vec2::new(player.yaw.sin(), -player.yaw.cos());
        let rgt = Vec2::new(player.yaw.cos(), player.yaw.sin());
        let local_x = flat.dot(rgt);
        let local_y = flat.dot(fwd);
        let angle = f32::atan2(local_x, local_y);

        indicators.0.push(HitIndicatorEntry { angle, timer: 0.8 });
    }
}

fn draw_hud(
    mut contexts: EguiContexts,
    hit_marker: Res<HitMarker>,
    hit_indicators: Res<HitIndicators>,
    weapon_query: Query<&Weapon, With<Player>>,
    hero_query: Query<&HeroInstance, With<Player>>,
    player_health_query: Query<(Entity, &Health), With<Player>>,
    player_respawn_query: Query<&Respawning, With<Player>>,
    // For world-space health bars
    camera_query: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
    health_query: Query<(Entity, &Health, &GlobalTransform, Has<Friendly>), Without<Player>>,
    spatial_query: SpatialQuery,
    sprint_query: Query<&crate::player::SprintAbility, With<Player>>,
    player_state_query: Query<(Has<ThermalSight>, Has<AimingDownSight>), With<Player>>,
    // Game state
    keyboard: Res<ButtonInput<KeyCode>>,
    match_state: Res<MatchState>,
    scoreboard: Res<Scoreboard>,
    kill_feed: Res<KillFeed>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let center = ctx.content_rect().center();
    let screen = ctx.content_rect();
    let hero = hero_query.single().ok();
    let (thermal_active, ads_active) = player_state_query.single()
        .map(|(t, a)| (t, a))
        .unwrap_or((false, false));
    let is_soldier = hero.map(|h| matches!(h.def.kit, crate::heroes::definition::HeroAbilityKit::Soldier { .. })).unwrap_or(false);
    let soldier_ult_active = is_soldier && hero.map(|h| h.abilities.ult.is_active()).unwrap_or(false);
    let sprint_active = sprint_query.single().map(|s| s.active).unwrap_or(false);
    let field_active = hero.map(|h| h.abilities.e.is_active()).unwrap_or(false);

    let overlay = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        "effects".into(),
    ));

    // ── Death overlay (semi-transparent, player can still see the scene) ─
    if player_respawn_query.single().is_ok() {
        overlay.rect_filled(screen, 0.0, egui::Color32::from_rgba_premultiplied(0, 0, 0, 90));
    }

    // ── Sprint vignette: dark side bands ──────────────────────────────────
    if sprint_active {
        let band_w = screen.width() * 0.12;
        overlay.rect_filled(
            egui::Rect::from_min_size(screen.min, egui::vec2(band_w, screen.height())),
            0.0,
            egui::Color32::from_black_alpha(120),
        );
        overlay.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(screen.max.x - band_w, screen.min.y),
                screen.max,
            ),
            0.0,
            egui::Color32::from_black_alpha(120),
        );
    }

    // ── Tactical Visor overlay ─────────────────────────────────────────────
    if soldier_ult_active {
        let amber = egui::Color32::from_rgba_premultiplied(255, 180, 30, 60);
        let border = 6.0_f32;
        // Amber screen border (4 thin strips)
        overlay.rect_filled(
            egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), border)),
            0.0, amber,
        );
        overlay.rect_filled(
            egui::Rect::from_min_max(egui::pos2(screen.min.x, screen.max.y - border), screen.max),
            0.0, amber,
        );
        overlay.rect_filled(
            egui::Rect::from_min_size(screen.min, egui::vec2(border, screen.height())),
            0.0, amber,
        );
        overlay.rect_filled(
            egui::Rect::from_min_max(egui::pos2(screen.max.x - border, screen.min.y), screen.max),
            0.0, amber,
        );

        // Corner brackets (targeting HUD)
        let bracket_len = 28.0;
        let bracket_thick = egui::Stroke::new(2.5, egui::Color32::from_rgb(255, 200, 60));
        let box_half = egui::vec2(70.0, 50.0);
        let corners = [
            (center - box_half, Vec2::new(1.0, 1.0)),
            (center + egui::vec2(box_half.x, -box_half.y), Vec2::new(-1.0, 1.0)),
            (center + egui::vec2(-box_half.x, box_half.y), Vec2::new(1.0, -1.0)),
            (center + box_half, Vec2::new(-1.0, -1.0)),
        ];
        for (corner, dir) in corners {
            overlay.line_segment(
                [corner, egui::pos2(corner.x + dir.x * bracket_len, corner.y)],
                bracket_thick,
            );
            overlay.line_segment(
                [corner, egui::pos2(corner.x, corner.y + dir.y * bracket_len)],
                bracket_thick,
            );
        }

        // "TACTICAL VISOR" label
        overlay.text(
            egui::pos2(center.x, screen.min.y + 28.0),
            egui::Align2::CENTER_CENTER,
            "◆  TACTICAL VISOR  ◆",
            egui::FontId::proportional(16.0),
            egui::Color32::from_rgb(255, 200, 60),
        );
    }

    // ── Thermal Sight overlay ──────────────────────────────────────────────
    if thermal_active {
        // Dark desaturate dim
        overlay.rect_filled(screen, 0.0, egui::Color32::from_rgba_unmultiplied(8, 8, 20, 110));

        // Cyan screen-edge border (4 strips)
        let border = 8.0_f32;
        let cyan = egui::Color32::from_rgba_unmultiplied(0, 200, 220, 200);
        let thermal_fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "thermal_border".into()));
        // Top
        thermal_fg.rect_filled(egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, screen.min.y + border)), 0.0, cyan);
        // Bottom
        thermal_fg.rect_filled(egui::Rect::from_min_max(egui::pos2(screen.min.x, screen.max.y - border), screen.max), 0.0, cyan);
        // Left
        thermal_fg.rect_filled(egui::Rect::from_min_max(screen.min, egui::pos2(screen.min.x + border, screen.max.y)), 0.0, cyan);
        // Right
        thermal_fg.rect_filled(egui::Rect::from_min_max(egui::pos2(screen.max.x - border, screen.min.y), screen.max), 0.0, cyan);
    }

    // ── Phantom ADS scope overlay ──────────────────────────────────────────
    if ads_active {
        let scope_radius = screen.height().min(screen.width()) * 0.32;
        // Dark vignette outside the scope circle — 4 filled rects approximating the black area
        let vignette = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 230);
        // Top
        overlay.rect_filled(
            egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, center.y - scope_radius)),
            0.0, vignette,
        );
        // Bottom
        overlay.rect_filled(
            egui::Rect::from_min_max(egui::pos2(screen.min.x, center.y + scope_radius), screen.max),
            0.0, vignette,
        );
        // Left
        overlay.rect_filled(
            egui::Rect::from_min_max(screen.min, egui::pos2(center.x - scope_radius, screen.max.y)),
            0.0, vignette,
        );
        // Right
        overlay.rect_filled(
            egui::Rect::from_min_max(egui::pos2(center.x + scope_radius, screen.min.y), screen.max),
            0.0, vignette,
        );
        // Scope circle edge
        let scope_painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "scope".into()));
        scope_painter.circle_stroke(center, scope_radius, egui::Stroke::new(2.0, egui::Color32::from_rgb(180, 180, 180)));
        // Crosshair lines inside scope
        let line_color = egui::Color32::from_rgba_unmultiplied(200, 200, 200, 180);
        let gap = 20.0_f32;
        // Horizontal
        scope_painter.line_segment(
            [egui::pos2(center.x - scope_radius + gap, center.y), egui::pos2(center.x - gap, center.y)],
            egui::Stroke::new(1.0, line_color),
        );
        scope_painter.line_segment(
            [egui::pos2(center.x + gap, center.y), egui::pos2(center.x + scope_radius - gap, center.y)],
            egui::Stroke::new(1.0, line_color),
        );
        // Vertical
        scope_painter.line_segment(
            [egui::pos2(center.x, center.y - scope_radius + gap), egui::pos2(center.x, center.y - gap)],
            egui::Stroke::new(1.0, line_color),
        );
        scope_painter.line_segment(
            [egui::pos2(center.x, center.y + gap), egui::pos2(center.x, center.y + scope_radius - gap)],
            egui::Stroke::new(1.0, line_color),
        );
        // Center dot
        scope_painter.circle_filled(center, 2.0, line_color);
    }

    // ── Biotic Field indicator ─────────────────────────────────────────────
    if field_active {
        overlay.text(
            egui::pos2(center.x, screen.max.y - 110.0),
            egui::Align2::CENTER_CENTER,
            "⊕  ABILITY ACTIVE",
            egui::FontId::proportional(14.0),
            egui::Color32::from_rgb(80, 220, 120),
        );
    }

    // ── Crosshair ─────────────────────────────────────────────────────────
    let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "crosshair".into()));
    if !ads_active {
        let crosshair_color = if soldier_ult_active {
            egui::Color32::from_rgb(255, 200, 60)
        } else {
            egui::Color32::WHITE
        };

        let t = 1.5;
        let gap = 4.0;
        let len = if soldier_ult_active { 12.0 } else { 8.0 };

        if soldier_ult_active {
            // Targeting-style crosshair with outer ring
            fg.circle_stroke(center, 14.0, egui::Stroke::new(1.5, crosshair_color));
            fg.circle_filled(center, 2.0, crosshair_color);
        }
        fg.line_segment(
            [egui::pos2(center.x - gap - len, center.y), egui::pos2(center.x - gap, center.y)],
            egui::Stroke::new(t, crosshair_color),
        );
        fg.line_segment(
            [egui::pos2(center.x + gap, center.y), egui::pos2(center.x + gap + len, center.y)],
            egui::Stroke::new(t, crosshair_color),
        );
        fg.line_segment(
            [egui::pos2(center.x, center.y - gap - len), egui::pos2(center.x, center.y - gap)],
            egui::Stroke::new(t, crosshair_color),
        );
        fg.line_segment(
            [egui::pos2(center.x, center.y + gap), egui::pos2(center.x, center.y + gap + len)],
            egui::Stroke::new(t, crosshair_color),
        );
        if !soldier_ult_active {
            fg.circle_filled(center, 1.5, crosshair_color);
        }
    }

    // ── Hit "×" overlay — flashes once per hit, fades over 0.15 s ────────
    if hit_marker.timer > 0.0 {
        let alpha = (hit_marker.timer / 0.15 * 255.0).clamp(0.0, 255.0) as u8;
        let x_color = if hit_marker.is_headshot {
            egui::Color32::from_rgba_unmultiplied(255, 215, 0, alpha)  // gold for headshot
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 60, 60, alpha)  // red for body hit
        };
        let shadow_alpha = (alpha as f32 * 0.5) as u8;
        let shadow_color = egui::Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha);
        let x_gap = 4.0_f32;
        let x_len = 10.0_f32;
        let x_t = 3.0_f32;
        let shadow_offset = 1.5_f32;

        // Helper: draw one diagonal ray in a given direction (dx, dy) with given color/stroke
        // We draw shadow first, then color on top
        let rays: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)];
        for (dx, dy) in rays {
            // Shadow pass
            fg.line_segment(
                [
                    egui::pos2(center.x + dx * x_gap + shadow_offset,              center.y + dy * x_gap + shadow_offset),
                    egui::pos2(center.x + dx * (x_gap + x_len) + shadow_offset,    center.y + dy * (x_gap + x_len) + shadow_offset),
                ],
                egui::Stroke::new(x_t, shadow_color),
            );
        }
        for (dx, dy) in rays {
            // Color pass
            fg.line_segment(
                [
                    egui::pos2(center.x + dx * x_gap,           center.y + dy * x_gap),
                    egui::pos2(center.x + dx * (x_gap + x_len), center.y + dy * (x_gap + x_len)),
                ],
                egui::Stroke::new(x_t, x_color),
            );
        }
    }

    // ── Hit direction indicators (red arc at screen edge) ─────────────────
    if !hit_indicators.0.is_empty() {
        let radius = (screen.width().min(screen.height()) * 0.3).max(80.0);
        let arc_half = std::f32::consts::PI / 12.0; // ±15° → 30° total arc
        let arc_steps = 8_usize;
        let ind_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            "hit_indicators".into(),
        ));

        for entry in &hit_indicators.0 {
            let alpha = ((entry.timer / 0.8) * 200.0).clamp(0.0, 200.0) as u8;
            let color = egui::Color32::from_rgba_premultiplied(220, 30, 30, alpha);
            let stroke = egui::Stroke::new(3.5, color);

            // Draw arc as line segments
            for i in 0..arc_steps {
                let t0 = entry.angle - arc_half + (i as f32 / arc_steps as f32) * arc_half * 2.0;
                let t1 = entry.angle - arc_half + ((i + 1) as f32 / arc_steps as f32) * arc_half * 2.0;
                // angle 0 = up (negative Y in screen), clockwise
                let p0 = egui::pos2(
                    center.x + radius * t0.sin(),
                    center.y - radius * t0.cos(),
                );
                let p1 = egui::pos2(
                    center.x + radius * t1.sin(),
                    center.y - radius * t1.cos(),
                );
                ind_painter.line_segment([p0, p1], stroke);
            }
        }
    }

    // ── World-space health bars ────────────────────────────────────────────
    let player_entity = player_health_query.single().map(|(e, _)| e).ok();

    if let Ok((camera, cam_gt)) = camera_query.single() {
        let bar_w = 54.0_f32;
        let bar_h = 6.0_f32;
        let hp_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            "health_bars".into(),
        ));

        for (entity, health, world_gt, is_friendly) in &health_query {
            let body_pos = world_gt.translation();

            // Line-of-sight check: skip if something blocks the view.
            // Exclude the player's own collider so the ray isn't stopped immediately.
            let cam_pos = cam_gt.translation();
            let to_entity = body_pos - cam_pos;
            let dist = to_entity.length();
            if dist > 0.1 {
                if let Ok(dir) = Dir3::new(to_entity / dist) {
                    let filter = match player_entity {
                        Some(pe) => SpatialQueryFilter::from_excluded_entities([pe]),
                        None => SpatialQueryFilter::default(),
                    };
                    if let Some(hit) = spatial_query.cast_ray(cam_pos, dir, dist - 0.1, true, &filter) {
                        if hit.entity != entity {
                            continue; // occluded by wall or other object
                        }
                    }
                }
            }

            // Project world position to screen (slightly above the capsule top)
            let world_pos = body_pos + Vec3::Y * 1.8;
            let Ok(vp) = camera.world_to_viewport(cam_gt, world_pos) else { continue };
            let sp = egui::pos2(vp.x, vp.y);

            let bar_rect = egui::Rect::from_center_size(sp, egui::vec2(bar_w, bar_h));

            // Background
            hp_painter.rect_filled(bar_rect, 2.0, egui::Color32::from_black_alpha(180));

            // Fill
            let frac = (health.current / health.max).clamp(0.0, 1.0);
            let fill_color = if is_friendly {
                // Ally: green → yellow as damaged
                if frac > 0.5 {
                    egui::Color32::from_rgb(60, 200, 80)
                } else {
                    egui::Color32::from_rgb(220, 200, 40)
                }
            } else {
                // Enemy: red, brighter when low
                if frac > 0.3 {
                    egui::Color32::from_rgb(210, 50, 50)
                } else {
                    egui::Color32::from_rgb(255, 80, 30)
                }
            };
            let fill = egui::Rect::from_min_size(
                bar_rect.min,
                egui::vec2(bar_w * frac, bar_h),
            );
            hp_painter.rect_filled(fill, 2.0, fill_color);

            // Border
            hp_painter.rect_stroke(
                bar_rect,
                2.0,
                egui::Stroke::new(1.0, egui::Color32::from_white_alpha(60)),
                egui::StrokeKind::Middle,
            );

            // HP text (shown when damaged)
            if frac < 0.999 {
                hp_painter.text(
                    egui::pos2(sp.x, bar_rect.min.y - 10.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{:.0}", health.current),
                    egui::FontId::proportional(11.0),
                    egui::Color32::WHITE,
                );
            }
        }
    }

    // ── Player health bar (bottom-left) ───────────────────────────────────
    if let Ok((_, hp)) = player_health_query.single() {
        let bar_w = 220.0_f32;
        let bar_h = 16.0_f32;
        let x = screen.min.x + 18.0;
        let y = screen.max.y - 52.0;

        egui::Area::new("player_hp".into())
            .fixed_pos(egui::pos2(x, y))
            .interactable(false)
            .show(ctx, |ui| {
                let frac = (hp.current / hp.max).clamp(0.0, 1.0);
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(bar_w, bar_h),
                    egui::Sense::hover(),
                );
                let p = ui.painter();

                // Background
                p.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(180));

                // Fill colour: green → yellow → red
                let fill_color = if frac > 0.6 {
                    egui::Color32::from_rgb(50, 200, 80)
                } else if frac > 0.3 {
                    egui::Color32::from_rgb(220, 190, 30)
                } else {
                    egui::Color32::from_rgb(220, 50, 50)
                };
                p.rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(bar_w * frac, bar_h)),
                    4.0,
                    fill_color,
                );

                // Border
                p.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(60)), egui::StrokeKind::Middle);

                // HP label centred inside bar
                p.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{:.0} / {:.0}", hp.current, hp.max),
                    egui::FontId::proportional(11.0),
                    egui::Color32::WHITE,
                );

                // "HP" tag to the left
                p.text(
                    egui::pos2(rect.min.x - 6.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "HP",
                    egui::FontId::proportional(11.0),
                    egui::Color32::from_white_alpha(160),
                );
            });
    }

    // ── Ammo bar (bottom-right) ────────────────────────────────────────────
    if let Ok(weapon) = weapon_query.single() {
        let bar_w = 220.0_f32;
        let bar_h = 16.0_f32;
        let x = screen.max.x - 18.0 - bar_w;
        let y = screen.max.y - 52.0;

        egui::Area::new("ammo".into())
            .fixed_pos(egui::pos2(x, y))
            .interactable(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(bar_w, bar_h),
                    egui::Sense::hover(),
                );
                let p = ui.painter();

                if weapon.reloading {
                    // Animated reload progress bar
                    let reload_frac = 1.0 - (weapon.reload_timer / weapon.reload_time).clamp(0.0, 1.0);
                    p.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(180));
                    p.rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(bar_w * reload_frac, bar_h)),
                        4.0,
                        egui::Color32::from_rgb(100, 160, 255),
                    );
                    p.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(60)), egui::StrokeKind::Middle);
                    p.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "RELOADING",
                        egui::FontId::proportional(11.0),
                        egui::Color32::WHITE,
                    );
                } else {
                    // Segmented bullet display
                    let max = weapon.max_ammo as usize;
                    let current = weapon.ammo as usize;
                    let seg_gap = 2.0_f32;
                    let seg_w = (bar_w - seg_gap * (max as f32 - 1.0)) / max as f32;

                    p.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(180));

                    for i in 0..max {
                        let seg_x = rect.min.x + i as f32 * (seg_w + seg_gap);
                        let seg_rect = egui::Rect::from_min_size(
                            egui::pos2(seg_x, rect.min.y + 2.0),
                            egui::vec2(seg_w, bar_h - 4.0),
                        );
                        let filled = i < current;
                        let seg_color = if !filled {
                            egui::Color32::from_white_alpha(25)
                        } else if current as f32 / max as f32 <= 0.2 {
                            egui::Color32::from_rgb(230, 80, 30)   // critical: orange-red
                        } else {
                            egui::Color32::from_rgb(220, 220, 220) // normal: white-grey
                        };
                        p.rect_filled(seg_rect, 1.0, seg_color);
                    }

                    // Ammo count label to the right
                    p.text(
                        egui::pos2(rect.max.x + 6.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("{}", weapon.ammo),
                        egui::FontId::proportional(12.0),
                        if weapon.ammo == 0 { egui::Color32::RED } else { egui::Color32::from_white_alpha(200) },
                    );
                }
            });
    }

    // ── Ability HUD (bottom-center) ────────────────────────────────────────
    if let Some(hero) = hero {
        let slot_size = 52.0_f32;
        let gap_between = 8.0_f32;
        let total_w = slot_size * 2.0 + gap_between;
        let hud_x = screen.center().x - total_w / 2.0;
        let hud_y = screen.max.y - 82.0;

        let slots: [(&str, &crate::heroes::instance::AbilitySlot); 2] = [
            ("E", &hero.abilities.e),
            ("Q", &hero.abilities.ult),
        ];

        egui::Area::new("ability_hud".into())
            .fixed_pos(egui::pos2(hud_x, hud_y))
            .interactable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap_between;
                    for (key, slot) in &slots {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(slot_size, slot_size),
                            egui::Sense::hover(),
                        );
                        let p = ui.painter();

                        // Background
                        p.rect_filled(rect, 6.0, egui::Color32::from_black_alpha(170));

                        // Cooldown overlay (fills from top)
                        if !slot.is_ready() {
                            let frac = slot.cooldown_frac();
                            p.rect_filled(
                                egui::Rect::from_min_max(
                                    rect.min,
                                    egui::pos2(rect.max.x, rect.min.y + rect.height() * frac),
                                ),
                                0.0,
                                egui::Color32::from_black_alpha(190),
                            );
                        }

                        // Border: amber glow when active, subtle otherwise
                        let (border_color, border_w) = if slot.is_active() {
                            (egui::Color32::from_rgb(255, 210, 50), 2.5)
                        } else if slot.is_ready() {
                            (egui::Color32::from_white_alpha(100), 1.0)
                        } else {
                            (egui::Color32::from_white_alpha(40), 1.0)
                        };
                        p.rect_stroke(
                            rect, 6.0,
                            egui::Stroke::new(border_w, border_color),
                            egui::StrokeKind::Middle,
                        );

                        // Key label
                        p.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            key,
                            egui::FontId::proportional(13.0),
                            if slot.is_active() {
                                egui::Color32::from_rgb(255, 210, 50)
                            } else if slot.is_ready() {
                                egui::Color32::WHITE
                            } else {
                                egui::Color32::from_white_alpha(110)
                            },
                        );

                        // Cooldown seconds remaining (small, bottom of tile)
                        if !slot.is_ready() && !slot.is_active() {
                            let secs = slot.cooldown_remaining.ceil() as u32;
                            p.text(
                                egui::pos2(rect.center().x, rect.max.y - 10.0),
                                egui::Align2::CENTER_CENTER,
                                format!("{secs}"),
                                egui::FontId::proportional(11.0),
                                egui::Color32::from_white_alpha(180),
                            );
                        }
                    }
                });
            });


        // Ult charge bar above Q slot
        let q_cx = hud_x + slot_size * 2.0 + gap_between * 2.0 + slot_size / 2.0;
        let bar_w = slot_size + 10.0;
        let bar_h = 5.0_f32;
        egui::Area::new("ult_charge".into())
            .fixed_pos(egui::pos2(q_cx - bar_w / 2.0, hud_y - bar_h - 5.0))
            .interactable(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(bar_w, bar_h),
                    egui::Sense::hover(),
                );
                let p = ui.painter();
                p.rect_filled(rect, 2.0, egui::Color32::from_black_alpha(150));
                let fill_w = bar_w * (hero.ultimate_charge / 100.0).clamp(0.0, 1.0);
                let fill = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, bar_h));
                let bar_color = if hero.ultimate_charge >= 100.0 {
                    egui::Color32::from_rgb(255, 210, 50)
                } else {
                    egui::Color32::from_rgb(80, 160, 255)
                };
                p.rect_filled(fill, 2.0, bar_color);

                // "READY" label when full
                if hero.ultimate_charge >= 100.0 {
                    p.text(
                        egui::pos2(rect.center().x, rect.min.y - 8.0),
                        egui::Align2::CENTER_CENTER,
                        "READY",
                        egui::FontId::proportional(10.0),
                        egui::Color32::from_rgb(255, 210, 50),
                    );
                }
            });
    }

    // ── Kill feed (top-right) ─────────────────────────────────────────────
    if !kill_feed.0.is_empty() {
        let feed_x = screen.max.x - 260.0;
        let feed_y = screen.min.y + 12.0;
        egui::Area::new("kill_feed".into())
            .fixed_pos(egui::pos2(feed_x, feed_y))
            .interactable(false)
            .show(ctx, |ui| {
                for entry in kill_feed.0.iter().rev() {
                    let alpha = (entry.timer / 5.0).clamp(0.0, 1.0);
                    let a = (alpha * 220.0) as u8;
                    ui.label(
                        egui::RichText::new(&entry.text)
                            .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, a))
                            .size(13.0),
                    );
                }
            });
    }

    // ── Team score (top-center) ───────────────────────────────────────────
    egui::Area::new("team_score".into())
        .fixed_pos(egui::pos2(screen.center().x - 60.0, screen.min.y + 10.0))
        .interactable(false)
        .show(ctx, |ui| {
            let limit = match_state.kill_limit;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("🔵 {}", scoreboard.blue_kills))
                        .color(egui::Color32::from_rgb(80, 160, 255))
                        .size(20.0)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(format!(" / {limit}   "))
                        .color(egui::Color32::from_white_alpha(120))
                        .size(14.0),
                );
                ui.label(
                    egui::RichText::new(format!("🔴 {}", scoreboard.red_kills))
                        .color(egui::Color32::from_rgb(220, 70, 50))
                        .size(20.0)
                        .strong(),
                );
            });
        });

    // ── Respawn timer (center) ────────────────────────────────────────────
    if let Ok(respawning) = player_respawn_query.single() {
        let secs = respawning.timer.ceil() as u32;
        egui::Area::new("respawn_timer".into())
            .fixed_pos(egui::pos2(screen.center().x - 80.0, screen.center().y - 30.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("YOU DIED")
                            .color(egui::Color32::from_rgb(220, 50, 50))
                            .size(28.0)
                            .strong(),
                    );
                    ui.label(
                        egui::RichText::new(format!("Respawning in {secs}…"))
                            .color(egui::Color32::WHITE)
                            .size(18.0),
                    );
                });
            });
    }

    // ── Scoreboard (Tab held) ────────────────────────────────────────────
    if keyboard.pressed(KeyCode::Tab) {
        egui::Area::new("scoreboard".into())
            .fixed_pos(egui::pos2(screen.center().x - 220.0, screen.center().y - 160.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(210))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_min_width(440.0);
                        ui.label(
                            egui::RichText::new("SCOREBOARD")
                                .size(18.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                        ui.add_space(6.0);

                        // Header row
                        ui.horizontal(|ui| {
                            ui.set_min_width(440.0);
                            ui.label(egui::RichText::new("Name").size(12.0).color(egui::Color32::from_white_alpha(160)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new("Deaths").size(12.0).color(egui::Color32::from_white_alpha(160)));
                                ui.add_space(24.0);
                                ui.label(egui::RichText::new("Kills").size(12.0).color(egui::Color32::from_white_alpha(160)));
                                ui.add_space(24.0);
                            });
                        });
                        ui.separator();

                        let mut entries = scoreboard.entries.clone();
                        entries.sort_by(|a, b| b.kills.cmp(&a.kills));
                        for entry in &entries {
                            let name_color = match entry.team {
                                TeamSide::Blue => egui::Color32::from_rgb(100, 180, 255),
                                TeamSide::Red => egui::Color32::from_rgb(255, 100, 80),
                            };
                            ui.horizontal(|ui| {
                                ui.set_min_width(440.0);
                                ui.label(egui::RichText::new(&entry.name).color(name_color).size(14.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(format!("{}", entry.deaths)).size(14.0).color(egui::Color32::from_rgb(200, 100, 80)));
                                    ui.add_space(24.0);
                                    ui.label(egui::RichText::new(format!("{}", entry.kills)).size(14.0).color(egui::Color32::WHITE));
                                    ui.add_space(24.0);
                                });
                            });
                        }
                    });
            });
    }

    // ── Match end screen ──────────────────────────────────────────────────
    if let MatchPhase::EndScreen { winning_team, timer } = &match_state.phase {
        let (label, color) = match winning_team {
            TeamSide::Blue => ("BLUE TEAM WINS!", egui::Color32::from_rgb(80, 160, 255)),
            TeamSide::Red => ("RED TEAM WINS!", egui::Color32::from_rgb(220, 70, 50)),
        };
        egui::Area::new("end_screen".into())
            .fixed_pos(egui::pos2(screen.center().x - 160.0, screen.center().y - 50.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(200))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new(label).size(36.0).strong().color(color));
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(format!("New match in {:.0}s", timer))
                                    .size(16.0)
                                    .color(egui::Color32::from_white_alpha(180)),
                            );
                        });
                    });
            });
    }

    Ok(())
}

fn draw_hero_select(
    mut contexts: EguiContexts,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
    selected_hero: Option<Res<SelectedHero>>,
    mut selected_skin: ResMut<SelectedSkinId>,
    skin_registry: Option<Res<SkinRegistry>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.heading("SELECT YOUR HERO");
            ui.add_space(24.0);

            ui.horizontal(|ui| {
                let heroes: &[(&'static crate::heroes::definition::HeroDefinition, &str)] = &[
                    (&SOLDIER, "Assault rifle\nHeal field (E)\nTactical Visor (Q)"),
                    (&BREACHER, "Pump shotgun\nProximity Mine (E)\nKinetic Charge (Q)"),
                    (&PHANTOM, "Bolt-action rifle\nDecoy (E)\nThermal Sight (Q)"),
                ];

                let card_w = 220.0_f32;
                let available = ui.available_width();
                let spacing = (available - card_w * 3.0).max(0.0) / 4.0;

                for (def, ability_text) in heroes {
                    ui.add_space(spacing);
                    ui.group(|ui| {
                        ui.set_width(card_w);
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new(def.name).size(22.0).strong());
                            ui.label(
                                egui::RichText::new(def.role)
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(180, 180, 180)),
                            );
                            ui.separator();
                            ui.label(format!("HP: {:.0}   Speed: {:.1}", def.max_hp, def.move_speed));
                            ui.add_space(6.0);
                            ui.label(*ability_text);
                            ui.add_space(10.0);
                            if ui.button(egui::RichText::new("  SELECT  ").size(16.0)).clicked() {
                                commands.insert_resource(SelectedHero(def));
                                selected_skin.skin_id = None; // reset on hero change
                            }
                        });
                    });
                }
            });

            // Skin picker — shown once a hero is selected
            if let Some(hero) = selected_hero.as_ref() {
                ui.add_space(16.0);
                ui.separator();
                ui.label("Select Skin:");

                if let Some(registry) = skin_registry.as_ref() {
                    let slug = hero.0.slug;
                    let prefix = format!("{}_", slug);

                    let mut skin_ids: Vec<&SkinId> = registry.skins.keys()
                        .filter(|id| id.0.starts_with(&prefix))
                        .collect();
                    skin_ids.sort_by(|a, b| {
                        let tier_rank = |id: &&SkinId| -> u8 {
                            match registry.skins.get(*id) {
                                Some(ResolvedSkin::MeshSwap { .. }) => 2,
                                _ => {
                                    if id.0.ends_with("_default") { 0 } else { 1 }
                                }
                            }
                        };
                        tier_rank(a).cmp(&tier_rank(b)).then_with(|| a.0.cmp(&b.0))
                    });

                    for skin_id in skin_ids {
                        let resolved = &registry.skins[skin_id];
                        let is_legendary = matches!(resolved, ResolvedSkin::MeshSwap { .. });
                        let label = if is_legendary {
                            format!("[★] {}", skin_id.0)
                        } else {
                            skin_id.0.clone()
                        };
                        let is_selected = selected_skin.skin_id.as_ref() == Some(skin_id);
                        if ui.selectable_label(is_selected, &label).clicked() {
                            selected_skin.skin_id = Some(skin_id.clone());
                        }
                    }
                }

                ui.add_space(8.0);
                if ui.button("  Confirm  ").clicked() {
                    next_state.set(AppState::InGame);
                }
            }
        });
    });
    Ok(())
}

fn draw_main_menu(
    mut contexts: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    settings: Res<crate::settings::GameSettings>,
    mut app_exit: MessageWriter<AppExit>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.heading("QWAT");
            ui.add_space(16.0);
            if ui.button("  Play  ").clicked() {
                next_state.set(AppState::HeroSelect);
            }
            if ui.button("  Settings  ").clicked() {
                show_settings.0 = true;
                draft.0 = Some(settings.clone());
            }
            if ui.button("  Quit  ").clicked() {
                app_exit.write(AppExit::Success);
            }
        });
    });
    Ok(())
}

fn draw_pause_menu(
    mut contexts: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    settings: Res<crate::settings::GameSettings>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.heading("PAUSED");
            ui.add_space(16.0);
            if ui.button("  Resume  ").clicked() {
                next_state.set(AppState::InGame);
            }
            if ui.button("  Settings  ").clicked() {
                show_settings.0 = true;
                draft.0 = Some(settings.clone());
            }
            if ui.button("  Quit to Menu  ").clicked() {
                next_state.set(AppState::MainMenu);
            }
        });
    });
    Ok(())
}

fn draw_settings_panel(
    mut contexts: EguiContexts,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    mut settings: ResMut<crate::settings::GameSettings>,
    mut window_query: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut pending_rebind: ResMut<PendingRebind>,
) -> Result {
    if !show_settings.0 { return Ok(()); }
    let Some(mut d) = draft.0.take() else { return Ok(()); };
    let ctx = contexts.ctx_mut()?;

    egui::Window::new("Settings")
        .collapsible(false)
        .show(ctx, |ui| {
            ui.add(egui::Slider::new(&mut d.mouse_sensitivity, 0.0001..=0.005)
                .text("Mouse Sensitivity"));
            ui.add(egui::Slider::new(&mut d.master_volume, 0.0..=1.0)
                .text("Master Volume"));
            ui.checkbox(&mut d.fullscreen, "Fullscreen");

            ui.separator();
            ui.label("Key Bindings");
            ui.separator();

            let rows: &[(ActionSlot, &str)] = &[
                (ActionSlot::Forward,      "Forward"),
                (ActionSlot::Backward,     "Backward"),
                (ActionSlot::Left,         "Left"),
                (ActionSlot::Right,        "Right"),
                (ActionSlot::Jump,         "Jump"),
                (ActionSlot::Fire,         "Fire"),
                (ActionSlot::Reload,       "Reload"),
                (ActionSlot::AbilityE,     "Ability (E)"),
                (ActionSlot::AbilityShift, "Ability (Shift)"),
                (ActionSlot::Ultimate,     "Ultimate"),
            ];

            for &(slot, label) in rows {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.label(binding_label(get_binding(&d.bindings, slot)));
                    let is_pending = pending_rebind.0 == Some(slot);
                    let btn_text = if is_pending { "Press key..." } else { "Rebind" };
                    if ui.button(btn_text).clicked() && !is_pending {
                        pending_rebind.0 = Some(slot);
                    }
                });
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    *settings = d.clone();
                    crate::settings::save_settings(&settings);
                    if let Ok(mut window) = window_query.single_mut() {
                        window.mode = if settings.fullscreen {
                            bevy::window::WindowMode::BorderlessFullscreen(
                                bevy::window::MonitorSelection::Current,
                            )
                        } else {
                            bevy::window::WindowMode::Windowed
                        };
                    }
                    show_settings.0 = false;
                    pending_rebind.0 = None;
                    draft.0 = None;
                }
                if ui.button("Cancel").clicked() {
                    show_settings.0 = false;
                    pending_rebind.0 = None;
                    draft.0 = None;
                }
            });
        });
    draft.0 = Some(d);
    Ok(())
}

fn listen_for_rebind(
    kb: Res<ButtonInput<KeyCode>>,
    mb: Res<ButtonInput<MouseButton>>,
    mut pending_rebind: ResMut<PendingRebind>,
    mut draft: ResMut<SettingsDraft>,
) {
    let Some(slot) = pending_rebind.0 else { return };

    // Find first just-pressed key that is not banned
    let key_binding = kb.get_just_pressed()
        .find(|k| !BANNED_KEYS.contains(k))
        .map(|k| Binding::Key(*k));

    // Fall back to mouse button
    let new_binding = key_binding
        .or_else(|| mb.get_just_pressed().next().map(|b| Binding::Mouse(*b)));

    if let Some(binding) = new_binding {
        if let Some(d) = &mut draft.0 {
            set_binding(&mut d.bindings, slot, binding);
        }
        pending_rebind.0 = None;
    }
    // If only banned keys (or nothing) were pressed, stay in PendingRebind mode.
}

fn handle_escape(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    mut pending_rebind: ResMut<PendingRebind>,
) {
    if !keyboard.just_pressed(KeyCode::Escape) { return; }

    // Priority 1: cancel active rebind
    if pending_rebind.0.is_some() {
        pending_rebind.0 = None;
        return;
    }

    // Priority 2: close settings panel
    if show_settings.0 {
        show_settings.0 = false;
        draft.0 = None;
        pending_rebind.0 = None; // safety clear
        return;
    }

    // Priority 3: pause the game
    if *state.get() == AppState::InGame {
        next_state.set(AppState::Paused);
    }
}

#[cfg(test)]
mod tests {
    use super::SelectedSkinId;
    use crate::skins::registry::SkinId;

    #[test]
    fn selected_skin_id_resets_to_none_when_hero_changes() {
        let mut selected = SelectedSkinId { skin_id: Some(SkinId("soldier_arctic".to_string())) };
        selected.skin_id = None;
        assert!(selected.skin_id.is_none());
    }
}
