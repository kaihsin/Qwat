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
- Adding new skins after launch requires dropping files into `assets/` — no recompile for skins
  (adding a new *hero* still requires adding a `slug` to the roster and a new `.skins.ron` file, but
  does not require touching the skin system code)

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

**Material slot naming is enforced by convention, not by code.** A misnamed slot causes a silent no-op at equip time (the slot keeps its default texture). A startup validation system logs `warn!` for any `.ron` slot key that matches no `GltfMaterialName` found in the hero's base model — see [Slot Name Linting](#slot-name-linting). A slot miss is always preferable to a crash.

**Bone name parity** across mesh variants is required for the `AnimationPlayer` to continue uninterrupted during a legendary skin swap. The armature is never replaced; only the skinned mesh entities change.

### Rationale

Bevy 0.18 attaches a `GltfMaterialName` component to every mesh primitive entity spawned from a `.glb`. This component contains the Blender material slot name as a string. The skin system uses this as its lookup key — no custom tooling or crate required for the material-swap path.

## Design

### Affected Modules

- `src/main.rs` — add `AppState::Loading` variant; wire `bevy_asset_loader` loading state
- `src/heroes/definition.rs` — add `slug: &'static str` field to `HeroDefinition` (lowercase, e.g. `"soldier"`); update existing test static and all three hero roster statics
- `src/heroes/instance.rs` — add `active_skin: SkinId` field to `HeroInstance`
- `src/skins/mod.rs` — new module: `SkinPlugin`, types, swap systems
- `src/skins/registry.rs` — `SkinDefinition`, `SkinRegistryAsset`, `SkinRegistry` resource
- `src/skins/swap.rs` — `apply_material_swap`, `apply_mesh_swap` systems, `OriginalMaterials`, `PendingHeroSkinInit`, `PendingMeshSwap` components
- `src/ui/mod.rs` — skin picker row in hero select screen; two-step hero→skin→confirm flow; clear `SelectedSkinId` on hero change
- `assets/skins/<hero>.skins.ron` — one registry file per hero

### New Dependencies

```toml
bevy_asset_loader = "0.25"      # data-driven asset collection loading
bevy_common_assets = "0.11"     # RonAssetPlugin for .skins.ron custom asset type
bevy_mod_skinned_aabb = "0.4"   # AABB fix for animated characters on Bevy 0.18
```

> **Verify before adding:** confirm `bevy_mod_skinned_aabb = "0.4"` and `bevy_common_assets = "0.11"`
> compile against Bevy 0.18.1 before committing to `Cargo.toml`. Ecosystem crates sometimes lag
> one minor Bevy version.
>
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

`AppState::Loading` becomes `#[default]`. `bevy_asset_loader`'s `LoadingState::new(AppState::Loading).continue_to_state(AppState::MainMenu)` transitions automatically when all declared asset collections finish loading.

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
        /// Optional team-tint multiplied onto base_color at equip time.
        /// None = no tint (default). Hook point for future team-color support.
        tint: Option<[f32; 4]>,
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

The `tint` field on `MaterialSwap` is a hook for future team-color support. It costs nothing to add now and is impossible to retrofit cleanly once material handles are cached as immutable. When `tint` is `None`, behavior is identical to today.

#### `assets/skins/soldier.skins.ron` (example)

```ron
([ // SkinRegistryAsset wraps a Vec<SkinDefinition>
    SkinDefinition(
        id: "soldier_default",
        display_name: "Default",
        tier: Base,
        variant: MaterialSwap(slots: {}, tint: None),
    ),
    SkinDefinition(
        id: "soldier_arctic",
        display_name: "Arctic",
        tier: Base,
        variant: MaterialSwap(
            slots: {
                "Soldier_Body": "textures/skins/soldier/arctic_body.png",
                "Soldier_Visor": "textures/skins/soldier/arctic_visor.png",
            },
            tint: None,
        ),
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

Resolved on `OnEnter(AppState::MainMenu)` from the raw `SkinRegistryAsset` handles:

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
2. Constructs a `StandardMaterial { base_color_texture: Some(image_handle), base_color: tint.map(Color::from).unwrap_or(Color::WHITE), ..default() }`
3. Inserts it into `Assets<StandardMaterial>` → `Handle<StandardMaterial>`
4. Stores that handle in `ResolvedSkin::MaterialSwap::slots`

All handles are **strong** — assets stay resident for the session. No async loading triggered at equip time.

### Asset Loading

Skin registry files are discovered dynamically using `bevy_asset_loader`'s `collection(typed)` attribute. This loads every asset of type `SkinRegistryAsset` found in the `skins/` folder into a `Vec<Handle<SkinRegistryAsset>>` — adding a new hero's `.skins.ron` requires no Rust changes. Because the field is declared inside an `AssetCollection` struct, `bevy_asset_loader` tracks it as part of the loading gate and will not advance to `MainMenu` until the folder resolves.

```rust
#[derive(AssetCollection, Resource)]
pub struct SkinRegistryHandles {
    /// Loads all *.skins.ron files in assets/skins/ as typed handles.
    /// Tracked by bevy_asset_loader — Loading state waits for this to resolve.
    #[asset(path = "skins", collection(typed))]
    pub registries: Vec<Handle<SkinRegistryAsset>>,
}
```

An `OnEnter(AppState::MainMenu)` system iterates `SkinRegistryHandles::registries`, resolves each handle into `ResolvedSkin` entries, and inserts the `SkinRegistry` resource. Using `OnEnter(MainMenu)` (not `OnExit(Loading)`) guarantees `bevy_asset_loader` has fully completed before resolution runs.

> **Note:** `collection(typed)` with `load_folder` is not supported on all platforms (notably Wasm).
> For a desktop-only game this is fine. If Wasm support is ever needed, fall back to a
> hand-authored hero manifest asset (`assets/skins/manifest.ron`) listing registry paths explicitly.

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

#### `OriginalMaterials` Component

Captured at spawn (on `Added<HeroSkinRoot>`) before any skin is applied. Stores the handles that were embedded in the `.glb` so the Default skin can restore them.

```rust
/// Captured on hero spawn. Enables restoring the Default skin after another skin was applied.
#[derive(Component)]
pub struct OriginalMaterials {
    /// GltfMaterialName → the handle embedded in the base .glb
    pub slots: HashMap<String, Handle<StandardMaterial>>,
}
```

The Default skin path (`MaterialSwap` with empty `slots`) uses `OriginalMaterials` to restore each slot to its original handle, rather than no-oping. This correctly handles the sequence: equip Arctic → equip Default → Arctic textures are gone.

#### `ChangeSkin` event

```rust
#[derive(Event)]
pub struct ChangeSkin {
    pub hero_entity: Entity,
    pub skin_id: SkinId,
}
```

The only public API for equipping a skin. Callers (hero select UI, future loadout screen) fire this event and are decoupled from which swap path runs. Unknown `SkinId` logs a warning and no-ops — the hero keeps their current skin.

#### Deferred scene application via Observer

Bevy's `SceneSpawner` processes scenes in `PostUpdate` — scene children are not present on the same frame `SceneRoot` is inserted. `HeroSkinRoot` must not be inserted until children are available.

**Two-component spawn sequence:**

1. Hero spawn inserts `SceneRoot` + a `PendingHeroSkinInit` marker on the scene root entity (no `HeroSkinRoot` yet)
2. A `PostUpdate` system ordered after `SceneSpawner` detects entities with `PendingHeroSkinInit`, removes the marker, and inserts `HeroSkinRoot`
3. The `Added<HeroSkinRoot>` observer fires in the command flush following that system — scene children are guaranteed present

```rust
/// Temporary marker inserted alongside SceneRoot at hero spawn.
/// Removed by the SpawnScene system that inserts HeroSkinRoot once children exist.
#[derive(Component)]
pub struct PendingHeroSkinInit;

// In SkinPlugin::build():
// SceneSpawner runs in the SpawnScene schedule under SceneSpawnerSystems::Spawn.
// promote_pending_skin_init must run after that set in the same schedule.
app.add_systems(SpawnScene,
    promote_pending_skin_init.after(SceneSpawnerSystems::Spawn)
);
app.observe(on_hero_skin_root_added);

fn on_hero_skin_root_added(
    trigger: Trigger<OnAdd, HeroSkinRoot>,
    // query descendants, registry, commands...
) {
    // Capture OriginalMaterials from GltfMaterialName + MeshMaterial3d on children
    // Then apply active_skin from HeroInstance
}
```

### Swap Paths

#### Path 1 — Material Swap (Base tier)

Runs in a single system on the same frame `ChangeSkin` is received. All handles are pre-loaded.

```
ChangeSkin received
  → look up ResolvedSkin::MaterialSwap { slots } in SkinRegistry
  → if slots is empty (Default skin):
      → query.iter_descendants::<ChildOf>(hero_entity)
          → for each descendant with GltfMaterialName:
              → restore handle from OriginalMaterials::slots[mat_name]
  → else:
      → query.iter_descendants::<ChildOf>(hero_entity)
          → for each descendant with GltfMaterialName:
              → if slots.get(mat_name.as_str()) has a handle → insert MeshMaterial3d(handle)
              → otherwise → leave unchanged
  → update HeroInstance::active_skin
```

#### `PendingMeshSwap` Component

```rust
/// Inserted on the armature root by Frame N of the mesh-swap path.
/// Consumed and removed by the Frame N+1 system after spawning the new scene.
#[derive(Component)]
pub struct PendingMeshSwap {
    pub scene_handle: Handle<Scene>,
    /// Bone map built before old mesh entities are despawned.
    /// Carried to the Added<SkinnedMesh> observer for joint re-linking.
    pub original_bones: HashMap<Name, Entity>,
    /// Reference to the player entity carrying HeroInstance.
    /// Used by the Added<SkinnedMesh> observer to update active_skin.
    pub hero_entity: Entity,
}
```

`hero_entity` bridges the armature root (where `PendingMeshSwap` lives) to the player entity (where `HeroInstance` lives). The `Added<SkinnedMesh>` observer reads `hero_entity` from `PendingMeshSwap` on the parent armature root to update `HeroInstance::active_skin` after joint re-linking completes.

#### Path 2 — Mesh Swap (Legendary tier)

**Joint re-linking design decision:** When `SceneRoot(skin.glb)` spawns as a child of the armature root, Bevy creates a *new* set of bone entities from that scene. These duplicate bones are inert — the `AnimationPlayer` drives the *original* bone entities. The swap must:

1. Build a `HashMap<Name, Entity>` of the original live bone entities before despawning anything
2. Spawn the new skin scene; new mesh entities arrive with `SkinnedMesh::joints` pointing at the inert duplicate bones
3. Walk the new `SkinnedMesh::joints`, replacing each entry with the corresponding entity from the original bone map (matched by `Name`)
4. Despawn the duplicate bone hierarchy from the new scene (keep only the `SkinnedMesh` mesh entities)

This is the only correct approach — the `AnimationPlayer` must remain on the original bones throughout.

```
Frame N:
  ChangeSkin received
  → look up ResolvedSkin::MeshSwap { scene } in SkinRegistry
  → build original_bones: HashMap<Name, Entity> from current armature hierarchy
  → despawn all SkinnedMesh entities under HeroSkinRoot
  → insert PendingMeshSwap { scene_handle, original_bones, hero_entity } on armature root

Frame N+1 (on Added<PendingMeshSwap>):
  → spawn SceneRoot(scene_handle) as child of armature root
  → leave PendingMeshSwap in place — it is still needed by Added<SkinnedMesh>

Frame N+2 (on Added<SkinnedMesh>, fires after SceneSpawner populates the new scene):
  → read PendingMeshSwap from parent armature root → get original_bones, hero_entity
  → for each joint in SkinnedMesh::joints:
      → replace with original_bones[joint_name] (matched via Name component)
  → re-associate SkinnedMesh::inverse_bindposes from the new scene's asset
  → despawn the duplicate bone hierarchy from the skin scene
      (implementation detail: identify duplicate root by traversing up from new SkinnedMesh
       until reaching the armature root child that is NOT a SkinnedMesh entity —
       resolve exact traversal logic in the Slice 6 prototype)
  → commands.entity(hero_entity) → mutate HeroInstance::active_skin
  → remove PendingMeshSwap from armature root (consumed; joint re-linking complete)
```

The `AnimationPlayer` on the armature root is never touched — animations continue across the swap.

> **Slice 6 prototype requirement:** Before implementing the full mesh swap path, build a standalone
> Bevy example that spawns a base scene, swaps to a second scene sharing bone names, and verifies
> the `AnimationPlayer` continues to drive the new mesh. The prototype must also validate the
> duplicate bone root identification strategy. Discovering either issue mid-implementation of the
> full system is the most likely cause of stall.

### UI Integration

The current hero select screen transitions directly to `InGame` on hero click (single-click confirm). This must become a two-step flow to accommodate skin selection:

**New flow:**
1. Player clicks a hero → hero is highlighted, skin picker row appears below; **`SelectedSkinId` is reset to `None`**
2. Player selects a skin from the row (defaults to `SkinId::default_for(slug)` if skipped) → `SelectedSkinId` is updated
3. Player clicks a **"Confirm"** button → `AppState` transitions to `InGame`

Resetting `SelectedSkinId` to `None` on hero change (step 1) prevents a stale skin from a previously selected hero carrying over.

**`SelectedSkinId` resource:**

```rust
#[derive(Resource, Default)]
pub struct SelectedSkinId {
    pub skin_id: Option<SkinId>,
}
```

`SelectedSkinId` is a **companion to the existing `SelectedHero` resource** — it does not replace it. `SelectedHero(pub &'static HeroDefinition)` continues to carry the hero definition choice. `SelectedSkinId` carries only the skin choice for that hero.

`spawn_player` (in `src/player/controller.rs`) is updated to also read `Option<Res<SelectedSkinId>>` and set:
```rust
active_skin = selected_skin
    .and_then(|s| s.skin_id.clone())
    .unwrap_or_else(|| SkinId::default_for(selected_hero.0.slug))
```
`HeroDefinition::slug` is the lowercase identifier (e.g. `"soldier"`), not `name` (the display string `"Soldier"`) — this ensures the default ID `"soldier_default"` matches the `.skins.ron` entry.

**Skin picker row:**
- Shown after a hero is highlighted
- Displays skin `display_name` labels; portrait images added when art ships
- Legendary skins display a gold border indicator
- No new screens required — extends the existing `draw_hero_select` egui system

**Skin persistence:** The selected skin is not persisted across sessions in this RFC. When the settings/save system lands, `SelectedSkinId` should be written to the same config file used for keybindings. This is the designated hook point.

### Slot Name Linting

A startup system registered on `OnEnter(AppState::MainMenu)` (after `SkinRegistry` is built) validates each `MaterialSwap` skin against the `GltfMaterialName`s found in the hero's base model:

```
for each hero slug:
  collect all GltfMaterialName values from base.glb scene entities
  for each MaterialSwap skin for that hero:
    for each slot key in skin.slots:
      if slot key not in known GltfMaterialNames → warn!("Skin '{}': slot '{}' matches no material in base.glb", skin_id, slot_key)
```

This surfaces typos (e.g. `"soldier_body"` vs `"Soldier_Body"`) at startup rather than silently no-oping at equip time. It is read-only validation — no behavior changes.

### Error Handling

| Failure | Handling |
|---|---|
| `ChangeSkin` with unknown `SkinId` | `warn!`, no-op — hero keeps current skin |
| Missing texture in `.skins.ron` | Load-time asset error during `Loading` state (caught before main menu) |
| Bone name mismatch on mesh swap | Joint re-link finds no match, logs `warn!` per missing bone — partial joints remain |
| Missing `inverse_bindposes` on mesh swap | Logs `warn!`, mesh deformation will be incorrect — treated as art error |
| `.skins.ron` file missing | Skipped during folder scan — hero gets no skins; `SkinId::default_for` fallback still resolves to no-op |
| `OriginalMaterials` missing on Default skin restore | `warn!`, restore skipped — base `.glb` materials remain |

### Testing

| Test | Type | Description |
|---|---|---|
| `SkinRegistryAsset` deserializes from `.ron` | Unit | No Bevy needed |
| `SkinRegistry` builds correct `ResolvedSkin` map | Unit | Mock asset handles |
| Material resolution constructs `StandardMaterial` with correct texture and tint | Unit | Assert `base_color_texture` and `base_color` |
| Material swap applies to correct `GltfMaterialName` entities | Integration | Minimal scene with tagged mesh children |
| Default skin restores `OriginalMaterials` handles | Integration | Equip non-default → equip default → assert original handles |
| Unmatched slot is left unchanged | Integration | Assert non-targeted handle survives |
| Unknown `SkinId` fires warning, no-op | Integration | Assert `HeroInstance::active_skin` unchanged |
| `SelectedSkinId` resets to `None` on hero change | Unit | Simulate hero click, assert resource |
| Mesh swap re-links joints to original bones | Integration | Two `.glb` files; assert joint entities match original armature |
| Slot linting warns on unknown slot key | Unit | Mock registry with bad slot name; assert `warn!` fired |

## Alternatives Considered

### A — Compile-time Rust statics
Skin variants as additional `HeroDefinition` statics. Rejected: adding a skin requires a recompile. Does not scale.

### C — glTF-embedded metadata (`bevy_skein` style)
All skin data as Blender Custom Properties / `extras` JSON, injected as Bevy components at spawn via reflection. Rejected for now: `bevy_skein` targets Bevy 0.15, not 0.18. Worth revisiting once it catches up — the runtime swap logic in Approach B is compatible with extras-based metadata; the data layer could be swapped without touching swap systems.

### D — Hardcoded `AssetCollection` fields vs `collection(typed)`
Initial spec used a hardcoded `SkinAssets` struct with one `Handle<SkinRegistryAsset>` field per hero. Rejected: contradicts extensibility goal and requires recompile to add a hero. Replaced with `bevy_asset_loader`'s `#[asset(path = "skins", collection(typed))]` on a `Vec<Handle<SkinRegistryAsset>>` field — all `.skins.ron` files in the folder are loaded automatically and tracked by the loading gate. Trade-off: `collection(typed)` backed by `load_folder` is unsupported on Wasm; a manifest fallback is noted if that becomes relevant.

## Unresolved Questions

- **Multi-mesh modular assembly**: Bevy issue #17114 (one skeleton driving multiple simultaneous skinned meshes) is architecturally unsolved upstream. Workaround: merge all skin mesh parts in Blender before export. This is sufficient for full-outfit hero skins.
- **Skin unlocking / ownership**: Should skins be gated (unlock on progression, purchased)? Deferred — this RFC covers the rendering and data plumbing only. Ownership state can be layered on top of `SkinId` later.
- **Lobby skin preview**: Isolated render scene + camera for a rotating hero preview. Not in scope for this RFC; deferred to a UI polish RFC.
- **Skin persistence**: Deferred to the settings/save RFC. Hook point: write `SelectedSkinId` to the keybindings config file.

## Implementation Slices

1. Add `AppState::Loading`; wire `bevy_asset_loader` + `bevy_common_assets` in `main.rs`; add `slug: &'static str` to `HeroDefinition`, update definition test static and all three hero roster statics; verify `bevy_mod_skinned_aabb = "0.4"` and `bevy_common_assets = "0.11"` compile against Bevy 0.18.1
2. `SkinId` newtype + `SkinRegistryAsset` + `SkinDefinition` (with `tint` field) + `.ron` deserialization (unit tested)
3. Dynamic `load_folder("skins/")` loading + `SkinRegistry` resource + load-time material resolution (texture → `StandardMaterial` with tint)
4. `PendingHeroSkinInit` marker + `HeroSkinRoot` + `OriginalMaterials` + `HeroInstance::active_skin` + `ChangeSkin` event + `Added<HeroSkinRoot>` observer + `promote_pending_skin_init` PostUpdate system
5. `SkinPlugin` + material-swap path (Path 1, including Default restore via `OriginalMaterials`) + slot name linting
6. **Prototype first** (standalone example: base scene → mesh swap → verify AnimationPlayer continues), then mesh-swap path (Path 2) + joint re-linking + duplicate bone despawn
7. `SelectedSkinId` resource + two-step hero→skin→confirm flow + hero-change reset in hero select UI
8. Placeholder `.skins.ron` files for Soldier, Breacher, Phantom (default skin only)
