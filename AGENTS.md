# Agent Policies

## Spec & Documentation

- **RFC = single source of truth.** Each RFC lives in `rfcs/NNN-feature-name.md`
  and contains both the design spec and the implementation plan. Do not create
  separate files in `docs/superpowers/specs/` or `docs/superpowers/plans/`.
- **Write the plan with the RFC.** When brainstorming produces a spec, immediately
  append an `## Implementation Plan` section (following the `superpowers:writing-plans`
  format) to the RFC file before moving to execution.

## Git Commits

- **No co-author attribution.** Do not add `Co-Authored-By: Claude` or any
  AI attribution lines to commit messages.

## Review Loops

- **Maximum 2 review rounds.** When running automated spec or plan review
  loops, dispatch the reviewer at most twice. Fix issues from both rounds, then
  proceed. Do not loop indefinitely chasing reviewer approval.
