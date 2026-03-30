# Bevy ECS Primer

A reference for the core concepts behind Bevy's Entity-Component-System architecture.

---

## Mental Model

```
World      = the database (holds all entities and their components)
Entity     = a unique ID (just a number)
Component  = a piece of data attached to an entity
System     = a function that queries the World and applies logic
Commands   = a deferred change queue (applied at sync points)
App        = the scheduler that runs systems every frame
```

---

## Components

Any struct or enum that derives `Component` can be attached to an entity.

```rust
#[derive(Component)]
struct Health(f32);

#[derive(Component)]
struct Speed {
    current: f32,
    max: f32,
}

#[derive(Component)]
struct IsAlive;  // marker — zero-size, signals presence only
```

Components hold data. They have no logic and no knowledge of each other.

### Required components

A component can declare that it always needs other components alongside it:

```rust
#[derive(Component)]
#[require(Transform, Visibility)]
struct MyMesh;
```

When `MyMesh` is inserted, Bevy auto-inserts `Transform` and `Visibility` if absent.
This is how `Camera3d` automatically gets a `Camera`.

---

## Entities

An entity is just an ID. The World maps IDs to sets of components.

```
Entity 1:  Health(80.0),  IsAlive
Entity 2:  Health(30.0),  IsAlive
Entity 3:  Health(0.0)            ← no IsAlive
```

---

## Systems

Systems are plain Rust functions. Bevy calls them every frame (or on schedule).

```rust
fn check_death(
    mut commands: Commands,
    query: Query<(Entity, &Health), Without<Dead>>,
) {
    for (entity, health) in &query {
        if health.0 <= 0.0 {
            commands.entity(entity).insert(Dead);
        }
    }
}
```

### Query syntax

```rust
Query<(Entity, &Health, &mut Transform), With<IsAlive>>
//     ^^^ fetch              ^^^               ^^^ filter
```

| Position | Purpose |
|---|---|
| Fetch `&T` | Read component T |
| Fetch `&mut T` | Write component T |
| Fetch `Entity` | Get the entity ID |
| Filter `With<T>` | Must have T (not fetched) |
| Filter `Without<T>` | Must not have T |
| Filter `Changed<T>` | T was mutated this frame |
| Filter `Added<T>` | T was just inserted |

---

## Commands

`Commands` is a deferred mutation queue. Operations are buffered and applied to the
World at the next **apply_deferred** sync point — not immediately.

```rust
fn my_system(mut commands: Commands) {
    // Spawn a new entity
    let e = commands.spawn((Health(100.0), IsAlive)).id();

    // Modify an existing entity
    commands.entity(e).insert(Stunned);
    commands.entity(e).remove::<IsAlive>();

    // Destroy an entity
    commands.entity(e).despawn();
    commands.entity(e).despawn_recursive(); // also despawns children

    // Insert a resource
    commands.insert_resource(MyResource::default());
}
```

### Why deferred?

Systems run in parallel. Immediate World mutation would require locks.
Commands let systems write to a queue safely, then the World is mutated once,
between systems, at a safe sync point.

### When commands flush

In Bevy 0.15+, if system B is `.after(system A)` and A uses `Commands`,
Bevy automatically inserts an `apply_deferred` between them. Commands from A
are visible to B's queries.

**Important:** this means if two systems both run `OnEnter(SomeState)` and
both use `Commands`, the one that runs second will see the other's spawned
entities — a common source of idempotency bugs.

---

## SystemParam

The contract for system parameters. A function is a valid Bevy system if
**every parameter implements `SystemParam`**.

| Type | Accesses |
|---|---|
| `Commands` | deferred World mutations |
| `Res<T>` | read a resource |
| `ResMut<T>` | mutate a resource |
| `Query<Q, F>` | query entities |
| `EventReader<E>` | read events |
| `EventWriter<E>` | send events |
| `Local<T>` | system-local state, persists between frames |

### Custom SystemParam

Bundle repeated params into a named struct:

```rust
#[derive(SystemParam)]
struct DamageContext<'w, 's> {
    health: Query<'w, 's, &'static mut Health>,
    events: EventReader<'w, 's, DamageEvent>,
}

fn apply_damage(mut ctx: DamageContext) {
    for event in ctx.events.read() { /* ... */ }
}
```

---

## How IntoSystem Works

Bevy converts your function into a `System` trait object automatically.

### The traits

```rust
// What the scheduler stores and calls
trait System {
    fn run(&mut self, world: &mut World);
}

// Conversion — implemented for functions automatically
trait IntoSystem<In, Out, Marker> {
    type System: System;
    fn into_system(self) -> Self::System;
}
```

### The blanket impl (conceptually)

```rust
impl<F, P0, P1> IntoSystem<(), (), (P0, P1)> for F
where
    P0: SystemParam,
    P1: SystemParam,
    F: FnMut(P0, P1),
{
    type System = FunctionSystem<F, (P0, P1)>;
    fn into_system(self) -> Self::System {
        FunctionSystem { func: self, param_state: None }
    }
}
```

### Scaling to all arities — `all_tuples!`

Bevy uses a macro to generate this impl for 0 to 16 parameters:

```rust
macro_rules! impl_system_function {
    ($($param:ident),*) => {
        impl<F, $($param: SystemParam),*> IntoSystem<...> for F
        where F: FnMut($($param),*) { ... }
    }
}

all_tuples!(impl_system_function, 0, 16, P);
// generates: impl for F()
//            impl for F(P0)
//            impl for F(P0, P1)
//            ...
//            impl for F(P0, ..., P15)
```

All resolved at **compile time** — zero runtime cost.

### The Marker type

`IntoSystem<In, Out, Marker>` carries a `Marker` type (usually the param tuple)
so Rust can disambiguate between the 17 generated impls. You never set it manually.

### At registration

```rust
app.add_systems(Update, my_system);
```

Rust infers the param types from `my_system`'s signature, matches the correct
generated impl, and calls `into_system()`. If any param isn't a `SystemParam`,
you get a compile error here — not at the function definition.

---

## Putting It Together — Full Example

```rust
// 1. Data
#[derive(Component)] struct Health(f32);
#[derive(Component)] struct Dead;

// 2. Logic
fn check_death(
    mut commands: Commands,
    query: Query<(Entity, &Health), Without<Dead>>,
) {
    for (entity, health) in &query {
        if health.0 <= 0.0 {
            commands.entity(entity).insert(Dead);
        }
    }
}

fn despawn_dead(
    mut commands: Commands,
    query: Query<Entity, With<Dead>>,
) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

// 3. Registration
fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Update, (
            check_death,
            despawn_dead.after(check_death), // flush point inserted here
        ))
        .run();
}
```

### Frame walkthrough

```
check_death runs
  → Entity 3 (Health 0.0) found
  → commands.insert(Dead)        ← queued

[apply_deferred — commands flush]
  → Entity 3 now has Dead in the World

despawn_dead runs
  → Entity 3 found (has Dead)
  → commands.despawn()           ← queued

[apply_deferred]
  → Entity 3 removed
```
