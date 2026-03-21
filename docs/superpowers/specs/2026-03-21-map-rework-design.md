---
title: Map Rework — Sci-Fi 5-Lane with Vertical Buildings
status: Draft
date: 2026-03-21
project: Qwat (Bevy 0.18 FPS)
rfc: 013
---

# RFC 013 — Map Rework: Sci-Fi 5-Lane with Vertical Buildings

## Goal

Replace the current placeholder flat arena with a production-quality sci-fi themed map that is 1.5× larger, features a 5-lane layout, and introduces meaningful verticality through multi-floor traversable buildings.

## Scope

- **In:** Map geometry, materials, lighting, code structure, spawn points
- **Out:** Network replication, audio, minimap, destructible geometry, animated elements, GLTF assets (deferred — see Section 3)

---

## 1. Dimensions & Zone Layout

**Team convention:** Blue team at +Z, Red team at −Z. Mirrored symmetrically.

**Z boundaries:**
- Play area: Z = −31.5 to +31.5 (63m total)
- Spawn zones: Z = ±31.5 to ±45 (13.5m deep each)
- Back boundary walls: Z = ±45
- Spawn divider walls: Z = ±31.5 (full-width with 6m center gap, same pattern as current map)
- Spawn points: Z = ±38 (7m inside the spawn zone, well clear of the back wall)

**X boundaries:** Play area and spawn zones both 45m wide. Boundary walls at X = ±22.5.

**5-lane + transition structure** (left to right):

| Region | X range | Width | Role |
|---|---|---|---|
| Outer Left | −22.5 to −16 | 6.5m | Flanking route, 2-floor building |
| Transition Left | −16 to −11 | 5m | Open ground, floor panels only, no cover |
| Inner Left | −11 to −4 | 7m | Main duel corridor, ramp building |
| Central | −4 to +4 | 8m (platform) | High-risk elevation control |
| Inner Right | +4 to +11 | 7m | Mirror of Inner Left |
| Transition Right | +11 to +16 | 5m | Open ground, floor panels only, no cover |
| Outer Right | +16 to +22.5 | 6.5m | Mirror of Outer Left |

The transition alleys (±11 to ±16) are intentionally bare — open sightline corridors that reward fast movement but offer no cover. They connect the outer flank to the inner lane without additional geometry.

---

## 2. Buildings & Verticality

### Outer Lane Buildings (×4 total — one per outer lane per team half)

- **Position:** Centered at X = ±19, Z = ±20 (10m inside the divider wall, outer lane center)
- **Footprint:** ~6×8m, **height:** 6m (2 floors)
- Floor 1: open archway passthrough — players can run through along the outer lane
- Floor 2: accessible via external staircase on the inner-facing wall (facing the transition alley)
- Roof: flat, traversable, with a 1m parapet for cover
- Purpose: elevation control on outer lane; rooftop provides peek angle into transition alley and inner lane

### Inner Lane Buildings (×4 total — one per inner lane per team half)

- **Position:** Centered at X = ±7.5, Z = ±16 (15m inside the divider wall, inner lane center)
- **Footprint:** ~5×6m, **height:** 4m (solid block + ramp)
- No interior — solid structure with one ramp on the side facing the divider wall (toward own spawn)
- Roof: 1–2 cover boxes on top
- Purpose: mid-range elevation control, breaks inner lane sightlines

### Central Platform (×1 — map center at Z = 0)

- **Footprint:** ~10×10m flat top, **height:** 3m
- Four ramp access points (N/S/E/W, each ~2m wide)
- 1m parapet walls on all edges — cover when crouched, not when standing
- Purpose: high-risk/high-reward position with sightlines into all 5 lanes

### Staircase Implementation

`spawn_staircase` builder: a **single invisible ramp collider** (Avian3D `Collider::cuboid` angled) with a **visible stepped mesh** (series of `Cuboid` meshes, no colliders). Each visible step: 0.3m rise × 0.6m run. This avoids step-catching on the player capsule controller while preserving the visual stair appearance.

---

## 3. Sci-Fi Theming

### Material Palette (`SciFiPalette` resource)

| Role | sRGB | Notes |
|---|---|---|
| Floor panels | `(0.75, 0.78, 0.82)` | Light grey base |
| Structural walls | `(0.55, 0.58, 0.62)` | Buildings, cover blocks |
| Energy trim | `(0.1, 0.4, 1.0)` + emissive ×3.0 | Glowing blue accent strips |
| Boundary walls | `(0.35, 0.38, 0.42)` | Dark outer walls |
| Spawn floor Blue | `(0.15, 0.25, 0.55)` | Blue team tile (+Z) |
| Spawn floor Red | `(0.45, 0.15, 0.15)` | Red team tile (−Z) |

All materials are procedural `StandardMaterial` — no GLTF assets are required for this RFC. GLTF floor tiles and wall trim panels are deferred to a future visual polish pass once the map geometry is stable.

### Emissive Accents (procedural)

- Thin horizontal trim strips (0.1m tall `Cuboid`) on building edges, spaced every ~2m vertically — emissive blue
- Central platform: full perimeter emissive trim strip along the base
- Spawn divider walls: one emissive stripe along the top edge

### Lighting

- `DirectionalLight`: cool white, `illuminance: 8000`, `shadows_enabled: true`
- `AmbientLight`: white, `brightness: 150` (slightly reduced from current 200 to avoid washing out the grey palette)
- `PointLight` entities on central platform corners and outer building rooftops: blue tint (`Color::srgb(0.3, 0.5, 1.0)`), `intensity: 800`, `radius: 6m`

---

## 4. Code Structure

### File Layout

```
src/map/
  mod.rs            — MapPlugin (registers palette + spawn systems), re-exports
  palette.rs        — SciFiPalette resource and its init system
  layout.rs         — spawn_map: top-level zone orchestrator
  zones/
    mod.rs
    outer_lane.rs   — spawn_outer_lane(commands, meshes, palette, side: f32)
    inner_lane.rs   — spawn_inner_lane(commands, meshes, palette, side: f32)
    central.rs      — spawn_central_platform(commands, meshes, palette)
    spawn_zone.rs   — spawn_zone(commands, meshes, palette, team: TeamSide)
  builders.rs       — spawn_wall, spawn_staircase, spawn_trim_strip
```

### System Signatures

```rust
// palette.rs
pub fn init_palette(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
)

// layout.rs
pub fn spawn_map(
    mut commands: Commands,    // passed as &mut commands into zone functions
    mut meshes: ResMut<Assets<Mesh>>,
    palette: Res<SciFiPalette>,
    existing: Query<(), With<GameWorld>>,
)

// mod.rs (unchanged signature, but idempotency guard fixed — see below)
pub fn spawn_lights(
    mut commands: Commands,
    lights: Query<(), With<MapLight>>,   // dedicated marker, not GameWorld
)
```

`spawn_map` retains the idempotency guard (`if !existing.is_empty() { return; }`). `spawn_lights` switches its guard from `With<GameWorld>` to a new `MapLight` marker component — the current `GameWorld`-based guard would fire immediately after `spawn_map` runs and prevent lights from ever spawning.

### MapPlugin Wiring

```rust
impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app
            .add_systems(OnEnter(AppState::InGame), (
                init_palette,
                spawn_map.after(init_palette),
                spawn_lights.after(init_palette),
            ));
    }
}
```

`SciFiPalette` is inserted as a `Resource` during `OnEnter(AppState::InGame)` (no `AppState::Loading` exists in the current state machine). Zone functions receive `&SciFiPalette` by reference and read material handles from it.

### Required Changes to `game/mod.rs`

`GamePlugin` currently registers both `spawn_test_map` and `spawn_lights` and uses `spawn_test_map` as an ordering anchor. These must be removed as part of this RFC:

- Delete the `spawn_test_map` system registration from `GamePlugin::build`
- Delete the `spawn_lights` system registration from `GamePlugin::build`
- Replace `.after(spawn_test_map)` with `.after(spawn_map)` in the `register_entities` ordering constraint
- Remove the `use crate::map::{spawn_lights, spawn_test_map}` import (replace with `use crate::map::spawn_map`)

### Zone Function Pattern

Each zone function takes `side: f32` (1.0 = Blue/+Z half, −1.0 = Red/−Z half) and multiplies all Z coordinates by `side` to achieve symmetric mirroring. `spawn_central_platform` takes no `side` parameter as it lives at Z = 0. `TeamSide` is imported from `crate::game`.

`spawn_test_map` is deleted entirely — no backwards-compat shim.

---

## 5. Spawn Points

5 spawn points per team, evenly spaced across the 45m width:

| Team | X positions | Z | Notes |
|---|---|---|---|
| Blue (+Z) | −18, −9, 0, +9, +18 | +38 | 7m inside Blue spawn zone |
| Red (−Z) | −18, −9, 0, +9, +18 | −38 | 7m inside Red spawn zone |

All spawn points placed at Y = 2.0 (above floor level, consistent with current pattern).
