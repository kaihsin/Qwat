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

> All asset paths below are relative to `assets/`.

| Rule | Detail |
|---|---|
| Base model path | `heroes/<slug>/base.glb` |
| Legendary skin path | `heroes/<slug>/skin_<id>.glb` |
| Material slot naming | `<Hero>_<Slot>` — e.g. `Soldier_Body`, `Soldier_Visor`, `Soldier_Weapon` |
| Bone names | Identical across `base.glb` and all legendary skin `.glb` files for the same hero |
| Skin textures | `textures/skins/<hero>/<skin_id>_<slot>.png` |
| Skin registries | `skins/<hero>.skins.ron` |

**Material slot naming is enforced by convention, not by code.** A misnamed slot causes a silent no-op at equip time (the slot keeps its default texture). This is intentional — a swap miss is always preferable to a crash.

**Bone name parity** across mesh variants is required for the `AnimationPlayer` to continue uninterrupted during a legendary skin swap. The armature is never replaced; only the skinned mesh entities change.

### Rationale

Bevy 0.18 attaches a `GltfMaterialName` component to every mesh primitive entity spawned from a `.glb`. This component contains the Blender material slot name as a string. The skin system uses this as its lookup key — no custom tooling or crate required for the material-swap path.

## Design

### Affected Modules

- `src/main.rs` — add `AppState::Loading` variant; wire `bevy_asset_loader` loading state
- `src/heroes/definition.rs` — add `slug: &'static str` field to `HeroDefinition` (lowercase, e.g. `"soldier"`) used as the hero identifier in skin IDs
- `src/heroes/instance.rs` — add `active_skin: SkinId` field to `HeroInstance`
- `src/skins/mod.rs` — new module: `SkinPlugin`, types, swap systems
- `src/skins/registry.rs` — `SkinDefinition`, `SkinRegistryAsset`, `SkinRegistry` resource
- `src/skins/swap.rs` — `apply_material_swap`, `apply_mesh_swap` systems
- `src/ui/mod.rs` — skin picker row in hero select screen; two-step hero→skin→confirm flow
- `assets/skins/<hero>.skins.ron` — one registry file per hero

### New Dependencies

```toml
bevy_asset_loader = "0.25"      # data-driven asset collection loading
bevy_common_assets = "0.11"     # RonAssetPlugin for .skins.ron custom asset type
bevy_mod_skinned_aabb = "0.4"   # AABB fix for animated characters on Bevy 0.18
```

> **Bevy 0.19 migration (tracked):** `bevy_mod_skinned_aabb` is being upstreamed as
> `DynamicSkinnedMeshBounds` (Bevy PR #21837, merged 2026-01-26, ships in 0.19).
> When upgrading to Bevy 0.19: `cargo remove bevy_mod_skinned_aabb`, insert
> `DynamicSkinnedMeshBounds` on all `SkinnedMesh` entities at spawn. No swap logic changes.
> Every usage site is tagged `// MIGRATE: bevy_mod_skinned_aabb → DynamicSkinnedMeshBounds`.

### AppState: Adding a `Loading` State

The current `AppState` is `MainMenu → HeroSelect → InGame → Paused`. `bevy_asset_loader` requires a dedicated loading state to park in while assets resolve. A new `Loading` variant is inserted as the initial state:

```
Loading → MainMenu → HeroSelect → InGame → Paused
```

`AppState::Loading` becomes `#[default]`. `bevy_asset_loader`'s `LoadingState::new(AppState::Loading).continue_to_state(AppState::MainMenu)` transitions automatically when all declared asset collections finish loading. This is a one-time startup cost — all skin assets are resident before the main menu appears.

### Data Layer

#### `SkinRegistryAsset` and `SkinDefinition`

`SkinRegistryAsset` is the typed asset loaded from `.skins.ron`. `bevy_common_assets` registers a `RonAssetPlugin::<SkinRegistryAsset>::new(&["skins.ron"])` to handle the extension.

```rust
/// Top-level asset loaded from assets/skins/<hero>.skins.ron
#[derive(Asset, TypePath, Deserialize, Clone)]
pub struct SkinRegistryAsset(pub Vec<SkinDefinition>);

#[derive(Deserialize, Clone)]
pub enum SkinTier { Base, Legendary }

#[derive(Deserialize, Clone)]
pub enum SkinVariant {
    /// Same mesh, swap named material slots. Empty map = use embedded glb textures (default skin).
    MaterialSwap {
        /// GltfMaterialName → texture asset path (relative to assets/)
        slots: HashMap<String, String>,
    },
    /// Full mesh replacement. Must share armature bone names with base.glb.
    MeshSwap {
        /// Path to the replacement scene, relative to assets/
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
([ // SkinRegistryAsset wraps a Vec<SkinDefinition>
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
])
```

One `.skins.ron` file per hero. Adding a new skin = edit the `.ron` and drop texture/model files in `assets/`. No Rust changes required.

#### `SkinId` Type

```rust
/// Newtype over String to prevent stringly-typed mix-ups with other IDs.
/// Values match the `id` field in SkinDefinition — e.g. `"soldier_arctic"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct SkinId(pub String);

impl SkinId {
    pub fn default_for(hero_slug: &str) -> Self {
        SkinId(format!("{}_default", hero_slug))
    }
}
```

Used consistently in `HeroInstance::active_skin`, `ChangeSkin::skin_id`, `SelectedSkinId::skin_id`, and the `SkinRegistry` key.

#### `SkinRegistry` Resource

Resolved at the end of the `Loading` state from the raw `SkinRegistryAsset` handles:

```rust
#[derive(Resource)]
pub struct SkinRegistry {
    // skin_id → resolved skin. IDs are globally unique by convention
    // (namespaced by hero prefix: "soldier_arctic", "breacher_default", etc.)
    pub skins: HashMap<SkinId, ResolvedSkin>,
}

#[derive(Debug, Clone)]
pub enum ResolvedSkin {
    MaterialSwap {
        /// GltfMaterialName → pre-built StandardMaterial handle
        slots: HashMap<String, Handle<StandardMaterial>>,
    },
    MeshSwap {
        scene: Handle<Scene>,
    },
}
```

**Material resolution**: For each `MaterialSwap` slot, the resolution system:
1. Loads the texture via `asset_server.load::<Image>(path)` → `Handle<Image>`
2. Constructs a `StandardMaterial { base_color_texture: Some(image_handle), ..default() }`
3. Inserts it into `Assets<StandardMaterial>` → `Handle<StandardMaterial>`
4. Stores that handle in `ResolvedSkin::MaterialSwap::slots`

All handles are **strong** — assets stay resident for the session. No async loading triggered at equip time.

### Asset Loading

`bevy_asset_loader` v0.25 loads all skin registries during `AppState::Loading`:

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

An `OnEnter(AppState::MainMenu)` system resolves these into the `SkinRegistry` resource. Using `OnEnter(MainMenu)` rather than `OnExit(Loading)` avoids any ordering ambiguity with `bevy_asset_loader`'s own internal completion systems — by the time `MainMenu` is entered, all asset collections are fully resolved. The loading state does not complete until all declared assets resolve — missing files surface as load-time errors, not runtime panics.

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
  → query.iter_descendants::<ChildOf>(hero_entity)
      → for each descendant with GltfMaterialName:
          → if slots.get(mat_name.as_str()) has a handle → insert MeshMaterial3d(handle)
          → otherwise → leave unchanged (default texture stays)
  → update HeroInstance::active_skin
```

The "Default" skin definition uses an empty `slots` map — it is a no-op pass, no special-casing needed.

#### `PendingMeshSwap` Component

```rust
/// Inserted on the armature root by Frame N of the mesh-swap path.
/// Consumed and removed by the Frame N+1 system after spawning the new scene.
#[derive(Component)]
pub struct PendingMeshSwap {
    pub scene_handle: Handle<Scene>,
}
```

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
  → re-associate SkinnedMesh::inverse_bindposes from the new scene's asset
  → update HeroInstance::active_skin
```

The `AnimationPlayer` lives on the armature root and is never touched — animations continue across the swap. Both `SkinnedMesh::joints` (entity references) and `SkinnedMesh::inverse_bindposes` (the bind-pose matrix handle) must be re-associated for the new mesh to deform correctly.

### UI Integration

The current hero select screen transitions directly to `InGame` on hero click (single-click confirm). This must become a two-step flow to accommodate skin selection:

**New flow:**
1. Player clicks a hero → hero is highlighted, skin picker row appears below
2. Player selects a skin from the row (defaults to "Default" if skipped) → `SelectedSkinId` resource is updated
3. Player clicks a **"Confirm"** button → `AppState` transitions to `InGame`

**`SelectedSkinId` resource** (replaces a hypothetical "preview entity"):

```rust
#[derive(Resource, Default)]
pub struct SelectedSkinId {
    pub skin_id: Option<SkinId>,
}
```

`SelectedSkinId` is a **companion to the existing `SelectedHero` resource** — it does not replace it. `SelectedHero(pub &'static HeroDefinition)` continues to carry the hero definition choice. `SelectedSkinId` carries only the skin choice for that hero.

`spawn_player` (in `src/player/controller.rs`) is updated to also read `Option<Res<SelectedSkinId>>` and set `HeroInstance::active_skin = selected_skin.and_then(|s| s.skin_id.clone()).unwrap_or_else(|| SkinId::default_for(selected_hero.0.slug))`. `HeroDefinition::slug` is the lowercase identifier (e.g. `"soldier"`), not `name` (which is the display string `"Soldier"`) — this ensures the default ID `"soldier_default"` matches the `.skins.ron` entry. `ChangeSkin` is then fired once on the freshly-spawned hero entity to apply the skin. There is no hero entity during `HeroSelect` — the skin choice is carried via resources until spawn.

**Skin picker row:**
- Shown after a hero is highlighted
- Displays skin `display_name` labels; portrait images added when art ships
- Legendary skins display a gold border indicator
- No new screens required — extends the existing `draw_hero_select` egui system

### Error Handling

| Failure | Handling |
|---|---|
| `ChangeSkin` with unknown `SkinId` | `warn!`, no-op — hero keeps current skin |
| Missing texture in `.skins.ron` | Load-time asset error during `Loading` state (caught before main menu) |
| Bone name mismatch on mesh swap | Joint re-link finds no match, logs `warn!` per missing bone — partial joints remain |
| Missing `inverse_bindposes` on mesh swap | Logs `warn!`, mesh deformation will be incorrect — treated as art error |
| `.skins.ron` file missing | Load-time asset error — hero skin system does not initialize |

### Testing

| Test | Type | Description |
|---|---|---|
| `SkinRegistryAsset` deserializes from `.ron` | Unit | No Bevy needed |
| `SkinRegistry` builds correct `ResolvedSkin` map | Unit | Mock asset handles |
| Material resolution constructs `StandardMaterial` correctly | Unit | Assert `base_color_texture` set |
| Material swap applies to correct `GltfMaterialName` entities | Integration | Minimal scene with tagged mesh children |
| Unmatched slot is left unchanged | Integration | Assert default handle survives |
| Unknown `SkinId` fires warning, no-op | Integration | Assert `HeroInstance::active_skin` unchanged |
| Mesh swap re-links joints and inverse_bindposes correctly | Integration | Two minimal `.glb` files with identical bone names |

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

1. Add `AppState::Loading`; wire `bevy_asset_loader` + `bevy_common_assets` in `main.rs`; add `slug` field to `HeroDefinition` and all three hero statics
2. `SkinId` newtype + `SkinRegistryAsset` + `SkinDefinition` types + `.ron` deserialization (unit tested)
3. `SkinRegistry` resource + load-time material resolution (texture → `StandardMaterial`)
4. `HeroSkinRoot` marker + `HeroInstance::active_skin` field + `ChangeSkin` event
5. `SkinPlugin` + material-swap path (Path 1) + default skin on spawn
6. Mesh-swap path (Path 2) + joint and inverse_bindposes re-linking
7. `SelectedSkinId` resource + two-step hero→skin→confirm flow in hero select UI
8. Placeholder `.skins.ron` files for Soldier, Breacher, Phantom (default skin only)
