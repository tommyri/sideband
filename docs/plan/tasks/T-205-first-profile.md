# T-205 — Simplify first profile and username setup

Status: todo
Phase: 3
Priority: P1
Size: M
Depends on: T-192
Paths: `apps/desktop/src/features/onboarding/`, `apps/desktop/e2e/`, `docs/design/`, `docs/user-guide.md`

## Goal

A first-time guest can enter one name and understand what friends will see.
Keep a recoverable device profile and a distinct username on each server.

## Work

1. Compare the [existing first join](../notes/invitation-trial.md#implemented-path-on-16-december)
   with a single name entry and an editable username suggestion. Confirm
   name visibility, edit and error states in FigCraft before implementation.
2. Reuse username validation and the verified destination. Show how to fix
   unavailable or invalid names before retrying. Preserve the typed name,
   invitation and profile across edits, Back, cancellation and network errors.
3. Retain linking, restore, multiple profiles and explicit membership
   confirmation. Keep backup after the first acknowledged message.

## Acceptance criteria

- [ ] A valid suggestion needs one name entry with no retyping. Members can
      change a server username without renaming their device profile.
- [ ] Cover non-Latin names, punctuation, length limits, collisions, missing
      key access and a rejected invite. Retrying creates no duplicate keys or
      memberships. Restoring and returning members skip new-profile creation.
- [ ] Compare keyboard and pointer flows at both sizes and count actions to
      Welcome and the first delivered message against the same starting point.
      Ask an unaided guest which name friends see and how to recover access.
