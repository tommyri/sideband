# T-164 — Custom emoji while writing and editing

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-045B, T-124, T-125, T-128
Paths: `apps/desktop/src/features/chat/`, `apps/desktop/src/features/emoji/`, `apps/desktop/e2e/`, `docs/design/`, `docs/user-guide.md`

## Goal

Resolve [#157](https://github.com/tommyri/sideband/issues/157). A member sees
the current server's custom emoji while composing, replying and editing.
Drafts, clipboard text and messages keep the exact spelling of each shortcode.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Review | T-124, T-125 | Inspect existing emoji, picker and draft flows. Draft both sizes, selection, caret, code, edit and removal in FigCraft. Obtain approval before UI work. |
| 2. Text and selection | T-045B, T-128 | Reuse the server catalog and existing selection tracking. Map text offsets to visible emoji boundaries. Test deletion, replacement, removed names, line breaks and code. |
| 3. Editor | Approved frames, 2 | Check native selection, undo and composition before settling on the editor. Integrate typing, paste, picker, suggestions, formatting, attachments and per-conversation draft restoration. |
| 4. Verify | 3 | Exercise keyboard, screen reader, reduced motion and input methods. Compare both sizes with FigCraft. Run desktop and browser tests and update the guide and design references. |

## Acceptance criteria

- Picker, completion, typing and paste produce the same inline image at the caret. Only the current server's catalog supplies images. Pasting HTML cannot load remote content. Unavailable or removed emoji revert to their original text.
- Arrow keys cross a custom emoji in one step. Backspace and Delete next to it remove the whole token. Selection across emoji, cut, copy, paste, undo and redo preserve text and line breaks.
- Standard shortcodes, mentions and Markdown keep today's behavior. Inline and fenced code stay literal. Without custom emoji, the composer retains the current plain-text behavior.
- Verify byte-for-byte send and edit payloads, length calculation, server isolation and restored drafts. Preserve mentions, formatting, suggestions, Enter, Shift+Enter, file paste, spell check and input composition.
- Each emoji has an accessible name and respects the device's animation preference. Check a reply with an emoji through a [T-165](T-165-text-moderation.md) countdown. Sending becomes available without losing the draft or caret.

## Progress

- 16 December 2026. Started alongside T-165. The maintainer chose custom emoji only, with plain-text copy and send. The original composer used a textarea for both new messages and edits. The picker and formatting tools rely on text offsets.
- Drafted the walkthrough and two interaction boards in the [shared workspace](../../design/Sideband%20workspace.figcraft). [Replay](../../design/replay/composer-moderation.py) produced identical bytes twice. The shared draft checks reachability of all 41 screens. Reviewed rendered frames, kept the sent row visible during edits and verified the flow at both widths.
- The maintainer approved both sections and the interaction plan. Moved them to **Chat and voice** and **Interaction plan**. The editor renders local images, keeps plain-text offsets for commands and restores the draft on return.
- Browser checks cover picker and typed emoji, paste, selection, removal, undo and redo, sending and editing. The combined check with T-165 exercises an unsent emoji reply through a timeout and slow mode.

## Verification

- Replaying the approved designs from `c9d2d9c` in memory produced exactly the saved workspace. All 41 screens were reachable, with 98 links and 16 starting points across both issues. See [shared checks](T-165-text-moderation.md#verification).
- Compared the running editor with the approved frames at 760 × 600 and 1440 × 900. Browser tests use an isolated clipboard and local emoji art. The accessibility tree includes the original shortcode. Returning to the conversation restores the image. A live removal turns it back into text without changing the draft.
- The macOS WKWebView smoke used a production web build with a simulated bridge. In 28 single-character insertions per near-limit draft the 95th percentile input processing time was 1 ms for plain text, 2 ms for ten emoji and 3 ms for 359 emoji. These figures exclude painting.
- [Installed checks](ACCEPTANCE.md) remain open. Use a native input method to compose text alongside an emoji and accept a spelling correction. Check the selection and exact text across cut, undo, channel changes and edits. Confirm a screen reader speaks the emoji once and reduced motion selects a still frame.

## FigCraft review

Frame names in the two chat sections begin with **Inline emoji ·**.

| Section | Frames |
|---|---|
| Chat and voice · Inline emoji · #157 | Suggestions, Caret, Selection, Edit, Sent and New message, each ending in **· desktop**. Select the tape suggestion, send and choose the new row to edit it. |
| Chat and voice · Writing on compact screens · #157 | Picker, Caret, Pasted, Removed, Code, Reply, Selection, New message, Edit and Sent, each ending in **· compact**. Choose the moon in Picker. Click the draft in Pasted to simulate removal. |
| Interaction plan · Inline emoji · #157 | Write with server emoji and Keep the draft intact. |
