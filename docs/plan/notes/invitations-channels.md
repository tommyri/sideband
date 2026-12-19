# Invitations and Channels

The [approved walkthroughs](../../design/replay/invitations-channels.md) cover desktop and compact layouts. The two tracks can ship independently. Keep the Windows handoff bug open until an installed build passes the reported Brave scenario.

| Ticket | Work and dependencies | Verification | Status |
| --- | --- | --- | --- |
| [#186 · Open Sideband](https://github.com/tommyri/sideband/issues/186) | Normalize a launcher-added root slash at native entry only. | Compare a browser launch and paste on Windows with Brave, both closed and running. Keep malformed invitations blocked. | Local fix tested, installed verification pending |
| [#187 · Invitation wording](https://github.com/tommyri/sideband/issues/187) | Use Join server for an invitation and Find server for an address. Share the same review step with #186. | Confirm both ports and no membership before Join with profile. | Implemented and compared on desktop and compact |
| [#168 · Room settings](https://github.com/tommyri/sideband/issues/168) | Use the workspace header and a channel context menu. | Check mouse, Shift+F10, permissions, focus return and an unchanged call and draft. | Header and menu tested at both sizes |
| [#170 · Create channel](https://github.com/tommyri/sideband/issues/170) | Use the server menu for top-level creation and keep the category plus. | Create a first channel with create-only access and verify the category target. | Top-level and category creation tested |
| [#176 · Participant cards](https://github.com/tommyri/sideband/issues/176) | Float the card beside the participant and keep the room and member rows still. | Compare hover and keyboard focus, edge placement, enlarged UI and Watch. | Checked dark and light, including long names at 125% logical size |
| [#180 · Categories and ordering](https://github.com/tommyri/sideband/issues/180) | Render the server order. Reuse the server move command and #170 category shortcuts. Drag handles belong in Manage channels only. | Move channels across several rows, into and out of a category, and move a whole category. Check cancellation, keyboard Move, hidden channels and persistence on a second client. | Drag and keyboard tests passed, verified with two live clients |

## Verification

- Desktop type checking, lint and formatting passed. All 815 unit and component tests and all 133 browser scenarios passed.
- Replayed the approved designs from the previous workspace. The output matched byte for byte. The [frame index](../../design/replay/invitations-channels.md) covers 113 screens and five interaction plans.
- Compared the running interface at 760 × 600 and 1440 × 900. The browser suite caught a compact server bar covering the chat header and a room chat returning one message too early. Restoring the saved scroll offset now waits for the message list to finish measuring.
- Ran the local server with two clients. The guest saw the new order after channel and category moves and after signing back in.

## Installed alpha checks

Start with **INV1a** in the [alpha checklist](../../alpha-test-checklist.md). The extra slash is a tested failure mode. The original Windows and Brave handoff still needs confirmation with Sideband closed and already running. Use a disposable invite and record versions and the outcome only. Then run **C1–C8** with a second person to check creation, dragging, keyboard access and participant cards in the installed apps.
