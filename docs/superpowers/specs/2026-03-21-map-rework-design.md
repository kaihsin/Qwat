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
- **Out:** Network replication, audio, minimap, destructible geometry, animated elements

---

## 1. Dimensions & Zone Layout

**Play area:** 45×63m (up from 30×42m). Spawn zones 13.5m deep at each end. Total length ~90m.

**5-lane structure** (symmetric, Blue at +Z, Red at −Z):

| Lane | X range | Width | Role |
|---|---|---|---|
| Outer Left | −22.5 to −16 | ~6.5m | Flanking route, building elevation |
| Inner Left | −11 to −4 | ~7m | Main duel corridor, ramp access |
| Central | −4 to +4 | ~8m (platform) / ~17m open | High-risk elevation control |
| Inner Right | +4 to +11 | ~7m | Mirror of Inner Left |
| Outer Right | +16 to +22.5 | ~6.5m | Mirror of Outer Left |

**Spawn zones:** Full-width divider walls with a 6m center gap at Z = ±31.5. Spawn tiles behind them. 5 spawn points per team spread across the 45m width.

---

## 2. Buildings & Verticality

### Outer Lane Buildings (×4 total, one per outer lane per team half)

- **Footprint:** ~6×8m, **height:** 6m (2 floors)
- Floor 1: open archway passthrough — players can run through
- Floor 2: accessible via external staircase on the inner-facing wall
- Roof: flat, traversable, with a 1m parapet for cover
- Purpose: elevation control on outer lane; rooftop provides peek angle into inner lane

### Inner Lane Buildings (×4 total, one per inner lane per team half)

- **Footprint:** ~5×6m, **height:** 4m (solid block + ramp)
- No interior — solid structure with one ramp leading to roof
- Roof: 1–2 cover boxes on top
- Purpose: mid-range elevation, breaks inner lane sightlines

### Central Platform (×1, map center)

- **Footprint:** ~10×10m flat top, **height:** 3m
- Four ramp access points (N/S/E/W)
- 1m parapet walls on all edges (cover when crouched, not standing)
- Purpose: high-risk/high-reward position with sightlines into all 5 lanes

### Staircase Implementation

A `spawn_staircase` builder: series of stepped cuboids, each step 0.3m rise × 0.6m run, collider per step.

---

## 3. Sci-Fi Theming

### Material Palette (`SciFiPalette` resource)

| Role | sRGB | Notes |
|---|---|---|
| Floor panels | `(0.75, 0.78, 0.82)` | Light grey base |
| Structural walls | `(0.55, 0.58, 0.62)` | Buildings, cover |
| Energy trim | `(0.1, 0.4, 1.0)` + emissive ×3.0 | Glowing blue accent |
| Boundary walls | `(0.35, 0.38, 0.42)` | Dark outer walls |
| Spawn floor Blue | `(0.15, 0.25, 0.55)` | Blue team tile |
| Spawn floor Red | `(0.45, 0.15, 0.15)` | Red team tile |

### Emissive Accents (procedural)

- Horizontal trim strips (`0.1m tall`) on building edges, every ~2m vertically — emissive blue
- Central platform: full perimeter emissive trim strip
- Spawn divider walls: one emissive stripe along the top

### GLTF Assets (`assets/map/`)

- `floor_panel.glb` — 1×1m sci-fi floor tile with panel lines. Tiled across the play area.
- `wall_trim.glb` — 1m wall trim panel. Used on building facades.

Plain `StandardMaterial` fallback works if assets are not yet available — no code changes needed.

### Lighting

- `DirectionalLight`: cool white, `illuminance: 8000`, shadows enabled
- `PointLight` entities on central platform and building rooftops: blue tint, low radius (~6m), for energy conduit ambience

---

## 4. Code Structure

### File Layout

```
src/map/
  mod.rs            — MapPlugin, re-exports
  palette.rs        — SciFiPalette resource (StandardMaterial handles)
  layout.rs         — spawn_map: top-level zone orchestrator
  zones/
    outer_lane.rs   — spawn_outer_lane(side: f32)
    inner_lane.rs   — spawn_inner_lane(side: f32)
    central.rs      — spawn_central_platform()
    spawn_zone.rs   — spawn_zone(team: TeamSide)
  builders.rs       — spawn_wall, spawn_staircase, spawn_trim_strip
```

### Key Patterns

- `spawn_map` calls each zone function, passing `side: 1.0` or `-1.0` for symmetric mirroring
- `SciFiPalette` inserted as a resource during `AppState::Loading`, passed by reference into zone functions
- All spawned entities carry the `GameWorld` marker for round-end cleanup (existing pattern)
- `spawn_test_map` replaced entirely — no backwards-compat shim

---

## 5. Spawn Points

5 spawn points per team at evenly spaced X positions across the 45m width (X = −18, −9, 0, +9, +18), placed 2m above ground at Z = ±35.
