# T-145 — Preserve voice state during moderator moves

Status: done
Phase: 3
Size: M
Depends on: T-085, T-103, T-141
Paths: `crates/ss-client-core/src/voice/`, `crates/ss-server/src/voice/`, `crates/ss-server/tests/client_core.rs`, `docs/plan/02-protocol.md`

## Goal
Keep the microphone closed and respect the user's current deafen choice
when a moderator moves an active voice session.

## Scope
- Resolve the two [T-103 follow-ups](T-103-client-core-voice-following.md#notes-from-implementation)
  in the shared client. Preserve device choices, cue switches and the
  destination's voice profile and bitrate.
- Follow the authoritative seat even when more moves arrive while the
  client is restarting audio. Never reclaim a removed or transferred seat.

## Out of scope
Changing join preferences, adding controls or replacing the installed
listening checks in T-087 and T-136.

## Acceptance criteria
- Exercise a live deafen choice that differs from startup settings. After
  a move, the client and server agree on deafen and forced mute, no speech
  is transmitted and a held push-to-talk input cannot reopen the gate.
- Delay following the first of two moves. The last room wins, its profile
  is active and there is only one seat. Losing the seat before following
  cannot cause a rejoin.
- Run client voice tests and server integration tests for moves, seat loss
  and recovery. Keep ordinary joins and reconnect behavior covered.

## Notes from implementation

On 15 December 2026 three loopback tests reproduced problems with the
original follow path. It started a new join with the saved settings
and the destination from an earlier observation. The session
lost live deafen, returned to the first of two destinations and took
the seat back from a second device. The server also copied the original
mute flag into the new room until the client acted.

The three regressions now pass. The server mutes the member when it
changes rooms, under the same lock used to read their seat and deafen flag.
Moving someone to their current room leaves their mute choice alone.
The client releases push-to-talk and applies `SetVoiceState` to its
existing seat. The explicit mute request remains for older servers that
rely on the client to send it. The client reads the room again after loading
audio settings and uses that room's profile. A follow sends no `JoinVoice`.

## Verification

- `cargo test -p ss-client-core --lib voice::` passed all 31 tests.
- `cargo test -p ss-server --test client_core --test revocation --test voice_session --test moderation`
  passed 70 tests. The move cases check both deafen choices, a held
  push-to-talk key, a fresh press, a single seat in the final music room
  at 128 kb/s and a transfer to another device during a delayed follow.
- The separately run `two_minute_random_outages_leave_no_stuck_client_or_voice_tracks`
  passed in 125 seconds. These checks use synthetic audio. T-087 and
  T-136 still require installed applications and a listening peer.
