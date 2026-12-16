# T-188 — Stream audio from another language

Status: todo
Phase: 6
Priority: P3
Size: S
Depends on: T-187, T-177
Paths: `crates/ss-cli/`, `examples/`, `docs/bots.md`

## Goal

Let a non-Rust author use #91 through a small command that shares the send-only
implementation.

## Implementation

1. Take format and destination as options, audio on standard input and the
   token through the environment. Validate the declared format and bound
   buffering. Pace frames with T-187, handle pause and EOF, and exit cleanly.
2. Provide a short example worker with play, skip and stop actions for local
   test material. Keep remote source selection and service-specific playback out
   of this example. Document the pipe from a generated tone through to a listener.

## Acceptance criteria

- [ ] Check duration, pitch and drift over ten minutes of generated input.
      Verify silence and recovery on underrun and seat release on exit.
- [ ] Unauthorized tokens fail with a useful message. No credential appears on
      the command line, in diagnostics or in example logs. Skip and stop still work
      after a reconnect.
- [ ] Run the non-Rust example on a disposable server. Refuse malformed
      input, handle a producer that exits mid-frame and leave no orphan
      process or speaking indicator behind.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
