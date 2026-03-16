---
name: new-rfc
description: Draft, revise, and review RFC documents for Qwat. Use when proposing or changing any game system, architecture, or technical direction.
---

# Qwat RFC Writer

## Overview

Create RFC design documents that match Qwat project conventions, point to concrete source file locations, and follow the repository RFC workflow.

## Workflow

1. Collect scope and constraints.
   - Confirm change goals, motivation, and non-goals.
   - Identify all affected modules under `src/` before drafting.
   - Read relevant source files first — they are the authoritative terminology source.
2. Create the RFC file first.
   - Run `agx rfc new` with the slug and required metadata flags.
   - This creates `rfcs/<NNN>-<slug>.md` with the next available number.
   - If updating an existing RFC, run `agx rfc revise` in revision mode and pass `--agent <agent-name>`.
   - Always pass `--agent <agent-name>` so the acting agent identity is recorded in RFC metadata.
   - Revision entries must include a purpose summary in `[[revision]].change` that is no more than one sentence and very brief.
   - Never leave a generic revision message such as `Revised`; replace it with the brief purpose summary.
   - Keep metadata updates driven by commands, not manual frontmatter edits.
3. Fill template placeholders.
   - Replace every bracketed placeholder with concrete content.
   - Remove template-only helper text from the final RFC.
   - Tie every behavior change to specific files, types, and modules (e.g. `src/weapons/damage.rs`, `DamageEvent`).
4. Handle illustrative sections intentionally.
   - Rename or restructure illustrative headings as needed.
   - Keep only sections relevant to this RFC.
5. Evaluate alternatives and risks.
   - Describe at least two alternatives with clear tradeoffs.
   - Cover failure modes relevant to the changed system.
   - Define validation work — name exact `cargo test` targets.
6. Close with actionable outcomes.
   - End with open questions and explicit decision points.
   - List implementation slices in dependency order.

## Qwat-specific requirements

- **Terminology**: Use types and module names exactly as they appear in `src/`. Do not invent synonyms.
- **Key terms**: `InputState`, `HeroDefinition`, `HeroInstance`, `AbilitySet`, `CooldownTimer`, `UltimateCharge`, `DamageEvent`, `DeathEvent`, `CharacterController`, `WorldSnapshot`.
- **Affected modules**: Always list all affected modules from `src/player/`, `src/weapons/`, `src/heroes/`, `src/map/`, `src/ai/`, `src/game/`, `src/ui/` — even if the change is small.
- **Multiplayer constraint**: Note any impact on the client/server boundary, `InputState` abstraction, or fixed 64Hz timestep.
- **Style**: Technical and concise. Prefer bullet points over prose. Every claim about behavior must cite a concrete file or type.
- **Status values**: `Draft`, `Review`, `Accepted`, `Implemented` — no other values allowed.

## Required RFC sections

Every RFC must contain all of the following sections:

1. **Motivation** — why this change is needed; what problem it solves.
2. **Design** — what changes, which files/types are affected, how it works.
3. **Alternatives** — at least two alternatives with tradeoffs.
4. **Unresolved Questions** — open decisions that must be made before `Accepted`.
5. **Implementation Slices** — ordered list of concrete implementation steps.

## Quality gate

Before moving status from `Draft` to `Review`:

- [ ] All five required sections are present and non-empty.
- [ ] No unresolved `<placeholder>` tokens remain.
- [ ] Every affected module under `src/` is listed in the Design section.
- [ ] At least two alternatives are described.
- [ ] Implementation slices are in dependency order.
- [ ] `cargo test` passes (or failing tests are explicitly called out as part of the RFC scope).

If any checklist item is not satisfied, call it out explicitly in the RFC before changing status.
