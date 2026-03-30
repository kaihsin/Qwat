# assets/proto/

Placeholder directory for mesh-swap prototype assets.

Required files (not committed — create with Blender or any 3D tool):
- `base.glb`   — Capsule mesh with a single-bone armature and an AnimationClip
- `skin_a.glb` — Second capsule mesh with the SAME bone names as base.glb

Both files must share identical armature bone names for joint re-linking to work.
Even a single bone is sufficient to validate the swap path.

Used by: `cargo run --example mesh_swap_prototype`
