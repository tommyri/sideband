# Sideband desktop

The desktop client is a Tauri 2 shell around `ss-client-core`. React owns only
presentation and local UI state; connections, certificates, session storage,
HTTP, and protocol commands remain in Rust.

## Development

```sh
pnpm install
pnpm check
pnpm tauri dev
```

From the repository root, `just dev-desktop`, `just build-desktop`, and
`just check-desktop` provide the same workflows.

The checked-in bridge types live in `src/lib/bindings.ts`. A Rust test verifies
that they still match the exported Rust command and event types.

### Windows

The main window, the pop-out stream and Diagnostics each have a page
(`index.html`, `viewer.html`, `diagnostics.html`) and an entry in `src/`.
`pnpm build` builds them one at a time, so each loads one script and one
stylesheet with only its own code. A component used in a small window must
import its own styles: the main window's stylesheet is not there.

### Compact call browser test

From `apps/desktop`, install the headless browser once and run the test.

```sh
pnpm exec playwright install --only-shell chromium
pnpm run test:compact
```

The command builds the frontend and opens a fresh Chromium page at 760 × 600
for each scenario. A local bridge fixture supplies the chat, long room name
and active call. The tests exercise keyboard access to Audio, focus after
Escape, sending a two-line reply, and leaving voice with the reply intact. They also cover an interruption
during a reply, automatic voice return, manual rejoin and leaving while offline.
The host scenario copies a complete invitation from the compact server menu.
The frontend CI workflow runs the same checks, split over four runners. Set
`TEST_SHARD=2/4` to run the same part as the second one. Files with tests of their
own import `test` and `describe` from `e2e/shard.mjs`.
