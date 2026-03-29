---
title: Character Skin System
status: Draft
date: 2026-03-29
---

# Character Skin System — Design Spec

## Motivation

The hero roster currently uses capsule placeholders (`model_path: None`). Before 3D models land, the skin system architecture must be established so it is never retrofitted. Doing it now means:

- Art conventions are set before the first `.glb` is exported
- The model system RFC can reference a stable skin contract
- Adding new skins after launch requires dropping files into `assets/` — no recompile

## Art Pipeline Policy

This policy governs all hero model authoring. It is the contract between Blender and the runtime skin system.

### Conventions

| Rule | Detail |
|---|---|
| Base model path | `assets/heroes/<slug>/base.glb` |
| Legendary skin path | `assets/heroes/<slug>/skin_<id>.glb` |
| Material slot naming | `<Hero>_<Slot>` — e.g. `Soldier_Body`, `Soldier_Visor`, `Soldier_Weapon` |
| Bone names | Identical across `base.glb` and all legendary skin `.glb` files for the same hero |
| Skin textures | `assets/textures/skins/<hero>/<skin_id>_<slot>.png` |

**Material slot naming is enforced by convention, not by code.** A misnamed slot causes a silent no-op at equip time (the slot keeps its default texture). This is intentional — a swap miss is always preferable to a crash.

**Bone name parity** across mesh variants is required for the `AnimationPlayer` to continue uninterrupted during a legendary skin swap. The armature is never replaced; only the skinned mesh entities change.

### Rationale

Bevy 0.18 attaches a `GltfMaterialName` component to every mesh primitive entity spawned from a `.glb`. This component contains the Blender material slot name as a string. The skin system uses this as its lookup key — no custom tooling or crate required for the material-swap path.

## Design

### Affected Modules

- `src/heroes/definition.rs` — no changes (skin is orthogonal to hero stats)
- `src/heroes/instance.rs` — add `active_skin: SkinId` field to `HeroInstance`
- `src/skins/mod.rs` — new module: `SkinPlugin`, types, swap systems
- `src/skins/registry.rs` — `SkinDefinition`, `SkinRegistry` resource, `.ron` asset loader
- `src/skins/swap.rs` — `apply_material_swap`, `apply_mesh_swap` systems
- `src/ui/mod.rs` — skin picker row in hero select screen
- `assets/skins/<hero>.skins.ron` — one registry file per hero

### New Dependencies

```toml
bevy_asset_loader = "0.25"      # data-driven asset collection loading
bevy_mod_skinned_aabb = "0.4"   # AABB fix for animated characters on Bevy 0.18
```

> **Bevy 0.19 migration (tracked):** `bevy_mod_skinned_aabb` is being upstreamed as
> `DynamicSkinnedMeshBounds` (Bevy PR #21837, merged 2026-01-26, ships in 0.19).
> When upgrading to Bevy 0.19: `cargo remove bevy_mod_skinned_aabb`, insert
> `DynamicSkinnedMeshBounds` on all `SkinnedMesh` entities at spawn. No swap logic changes.
> Every usage site is tagged `// MIGRATE: bevy_mod_skinned_aabb → DynamicSkinnedMeshBounds`.

### Data Layer

#### `SkinDefinition`

```rust
#[derive(Deserialize, Clone)]
pub enum SkinTier { Base, Legendary }

#[derive(Deserialize, Clone)]
pub enum SkinVariant {
    /// Same mesh, swap named material slots. Empty map = use embedded glb textures (default skin).
    MaterialSwap {
        slots: HashMap<String, String>, // GltfMaterialName → texture asset path
    },
    /// Full mesh replacement. Must share armature bone names with base.glb.
    MeshSwap {
        glb_path: String,
    },
}

#[derive(Deserialize, Clone)]
pub struct SkinDefinition {
    pub id: String,
    pub display_name: String,
    pub tier: SkinTier,
    pub variant: SkinVariant,
}
```

#### `assets/skins/soldier.skins.ron` (example)

```ron
[
    SkinDefinition(
        id: "soldier_default",
        display_name: "Default",
        tier: Base,
        variant: MaterialSwap(slots: {}),
    ),
    SkinDefinition(
        id: "soldier_arctic",
        display_name: "Arctic",
        tier: Base,
        variant: MaterialSwap(slots: {
            "Soldier_Body": "textures/skins/soldier/arctic_body.png",
            "Soldier_Visor": "textures/skins/soldier/arctic_visor.png",
        }),
    ),
    SkinDefinition(
        id: "soldier_blackwatch",
        display_name: "Blackwatch",
        tier: Legendary,
        variant: MeshSwap(glb_path: "heroes/soldier/skin_blackwatch.glb"),
    ),
]
```

One `.skins.ron` file per hero. Adding a new skin = edit the `.ron` and drop texture/model files in `assets/`. No Rust changes required.

#### `SkinRegistry` Resource

Loaded from `.skins.ron` files during the `Loading` state. Resolves into a flat map at startup:

```rust
#[derive(Resource)]
pub struct SkinRegistry {
    // (hero_slug, skin_id) → resolved skin with pre-loaded asset handles
    pub skins: HashMap<(String, String), ResolvedSkin>,
}

pub enum ResolvedSkin {
    MaterialSwap { slots: HashMap<String, Handle<StandardMaterial>> },
    MeshSwap { scene: Handle<Scene> },
}
```

All handles are **strong** — assets stay resident for the session. No async loading triggered at equip time.

### Asset Loading

`bevy_asset_loader` v0.25 loads all skin registries during the existing `Loading` state:

```rust
#[derive(AssetCollection, Resource)]
pub struct SkinAssets {
    #[asset(path = "skins/soldier.skins.ron")]
    pub soldier: Handle<SkinRegistryAsset>,
    #[asset(path = "skins/breacher.skins.ron")]
    pub breacher: Handle<SkinRegistryAsset>,
    #[asset(path = "skins/phantom.skins.ron")]
    pub phantom: Handle<SkinRegistryAsset>,
}
```

A post-load startup system resolves `SkinRegistryAsset` handles into pre-loaded `Handle<StandardMaterial>` and `Handle<Scene>` entries and inserts the `SkinRegistry` resource. Loading state does not complete until all declared assets resolve — missing files surface as load-time errors, not runtime panics.

### Runtime Components & Events

#### `HeroInstance` extension

```rust
#[derive(Component)]
pub struct HeroInstance {
    pub def: &'static HeroDefinition,
    pub abilities: AbilitySet,
    pub ultimate_charge: f32,
    pub active_skin: SkinId,  // new; defaults to "<hero>_default"
}
```

#### `HeroSkinRoot` marker

```rust
/// Placed on the scene root entity when a hero spawns.
/// Used to find mesh children for skin targeting.
#[derive(Component)]
pub struct HeroSkinRoot {
    pub hero_slug: &'static str,
}
```

#### `ChangeSkin` event

```rust
#[derive(Event)]
pub struct ChangeSkin {
    pub hero_entity: Entity,
    pub skin_id: SkinId,
}
```

The only public API for equipping a skin. Callers (hero select UI, future loadout screen) fire this event and are decoupled from which swap path runs. Unknown `SkinId` logs a warning and no-ops — the hero keeps their current skin.

### Swap Paths

#### Path 1 — Material Swap (Base tier)

Runs in a single system on the same frame `ChangeSkin` is received. No asset loading triggered — all handles are pre-loaded.

```
ChangeSkin received
  → look up ResolvedSkin::MaterialSwap { slots } in SkinRegistry
  → iterate_descendants(HeroSkinRoot entity)
      → for each child with GltfMaterialName:
          → if slots.get(mat_name) has a handle → insert MeshMaterial3d(handle)
          → otherwise → leave unchanged (default texture stays)
  → update HeroInstance::active_skin
```

The "Default" skin definition uses an empty `slots` map — it is a no-op pass, no special-casing needed.

#### Path 2 — Mesh Swap (Legendary tier)

Runs across two frames to avoid a one-frame pop.

```
Frame N:
  ChangeSkin received
  → look up ResolvedSkin::MeshSwap { scene } in SkinRegistry
  → despawn all SkinnedMesh entities under HeroSkinRoot
  → insert PendingMeshSwap { scene_handle } on the armature root entity

Frame N+1:
  → spawn SceneRoot(scene_handle) as child of armature root

On Added<SkinnedMesh>:
  → re-link SkinnedMesh::joints by walking bone hierarchy
  → match bone entities by Name component string
  → update HeroInstance::active_skin
```

The `AnimationPlayer` lives on the armature root and is never touched — animations continue across the swap.

### UI Integration

The existing hero select screen (RFC 003) is extended with a skin picker row below the hero list:

- Shown after a hero is selected
- Displays skin `display_name` labels (placeholder); portrait images added when art ships
- Selecting a skin fires `ChangeSkin` on the preview entity immediately
- On match confirm, `HeroInstance::active_skin` carries the choice into the match
- Legendary skins display a visual indicator (e.g. gold border) in the picker row

No new screens are required.

### Error Handling

| Failure | Handling |
|---|---|
| `ChangeSkin` with unknown `SkinId` | `warn!`, no-op — hero keeps current skin |
| Missing texture in `.skins.ron` | Load-time asset error (caught before match starts) |
| Bone name mismatch on mesh swap | Joint re-link finds no match, logs `warn!` per missing bone, partial joints remain |
| `.skins.ron` file missing | Load-time asset error — hero falls back to default skin entry |

### Testing

| Test | Type | Description |
|---|---|---|
| `SkinDefinition` deserializes from `.ron` | Unit | No Bevy needed |
| `SkinRegistry` builds correct `ResolvedSkin` map | Unit | Mock asset handles |
| Material swap applies to correct `GltfMaterialName` entities | Integration | Minimal scene with tagged mesh children |
| Unmatched slot is left unchanged | Integration | Assert default handle survives |
| Unknown `SkinId` fires warning, no-op | Integration | Assert `HeroInstance::active_skin` unchanged |
| Mesh swap re-links joints correctly | Integration | Two minimal `.glb` files with identical bone names |

## Alternatives Considered

### A — Compile-time Rust statics
Skin variants as additional `HeroDefinition` statics. Rejected: adding a skin requires a recompile. Does not scale.

### C — glTF-embedded metadata (`bevy_skein` style)
All skin data as Blender Custom Properties / `extras` JSON, injected as Bevy components at spawn via reflection. Rejected for now: `bevy_skein` targets Bevy 0.15, not 0.18. Worth revisiting once it catches up — the runtime swap logic in Approach B is compatible with extras-based metadata; the data layer could be swapped without touching swap systems.

## Unresolved Questions

- **Multi-mesh modular assembly**: Bevy issue #17114 (one skeleton driving multiple simultaneous skinned meshes) is architecturally unsolved upstream. Workaround: merge all skin mesh parts in Blender before export. This is sufficient for full-outfit hero skins.
- **Skin unlocking / ownership**: Should skins be gated (unlock on progression, purchased)? Deferred — this RFC covers the rendering and data plumbing only. Ownership state can be layered on top of `SkinId` later.
- **Lobby skin preview**: Isolated render scene + camera for a rotating hero preview. Not in scope for this RFC; deferred to a UI polish RFC.

## Implementation Slices

1. `SkinDefinition` + `SkinVariant` types + `.ron` deserialization (unit tested)
2. `SkinRegistry` resource + `bevy_asset_loader` integration + load-time resolution
3. `HeroSkinRoot` marker + `HeroInstance::active_skin` field + `ChangeSkin` event
4. `SkinPlugin` + material-swap path (Path 1) + default skin on spawn
5. Mesh-swap path (Path 2) + joint re-linking
6. Skin picker row in hero select UI
7. Placeholder `.skins.ron` files for Soldier, Breacher, Phantom (default skin only)
