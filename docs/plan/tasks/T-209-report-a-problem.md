# T-209 — Report a problem from Sideband

Status: awaiting-acceptance
Phase: 3
Priority: P1
Size: M
Depends on: T-076, T-160
Paths: `apps/desktop/src/features/help/`, `apps/desktop/src/features/diagnostics/`, `apps/desktop/src/features/testing/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`, `docs/design/`, `docs/testing-app.md`, `docs/alpha-test-checklist.md`

## Goal

When a friend hears choppy audio or sees a frozen share, let them describe
it, review a snapshot from that moment and decide what to share. Keep the
report local. A guest who cannot join can still use the shorter
[connection troubleshooting](T-208-connection-troubleshooting.md) route
without collecting a full report.

## Progress

**18 December · Awaiting installed checks.** Compared the running views
with the approved 960 × 704 and 760 × 600 layouts. The [browser checks](../../../apps/desktop/e2e/diagnostics.mjs)
exercise a changing session, a second Help request, the private and included
note paths, selection after clipboard denial, cancellation, failed save,
retry and an offline report. [Native checks](../../../apps/desktop/src-tauri/src/testing.rs)
cover the actual ZIP writer. Browser checks simulate the bridge. The native
chooser, extracted files and a real gaming session are part of the
[installed trial](../../alpha-test-checklist.md#connection-help-and-problem-reports).

**18 December · Local reports implemented.** Help opens or focuses
Diagnostics. A pending request survives window startup. The current
draft retains its snapshot while live measurements continue or the
connection changes. With no history, the report shows the available
reading or explains the gap. A note starts private. Editing clears the
choice to include it.

The review shows the copyable text and each of the four files. The ZIP
writer uses the native file chooser, returns on cancellation and refuses
to replace an existing file. The original Diagnostics export and guided
voice tests keep their own paths. The native ZIP test verifies each entry,
a conflicting filename and the recording exclusion. Chromium verified
the preview against the bytes handed to the native command at both sizes.

**18 December · Reporting choices confirmed for drafting.** Provide
**Report a problem** in Help and Diagnostics, including offline. Freeze the
available readings once. Keep the optional note separate, with inclusion
off by default. Show the result before an explicit copy or local save.

**18 December · Export consistency implemented.** A regression test
injected a synthetic invitation into a diagnostic event. The JSON preview
removed the URL but the ZIP’s separate log still contained it. Production
events use fixed text. The [export path](../../../apps/desktop/src/features/diagnostics/DiagnosticsPanel.tsx)
now takes the log from the redacted snapshot shown in the preview, so a
future event cannot bypass that step. The original diagnostics export keeps its existing format.

**18 December · Audit and baseline complete.** On `3ecee3b`, running
`pnpm exec vitest run src/features/diagnostics src/features/testing src/features/help`
in `apps/desktop` passed all 27 tests across five files. These establish
the existing behavior before adding the new flow.

| Existing feature | Reuse and constraints |
|---|---|
| [Help in Settings](../../../apps/desktop/src/features/help/HelpSettings.tsx) | Help already opens guided voice tests. A quick report should leave any test and any call running. |
| [Live diagnostics](T-160-live-diagnostics.md) | The [Diagnostics window](../../../apps/desktop/src/features/diagnostics/DiagnosticsPanel.tsx) already freezes a report for review. Its live workspace resets when the connection changes. Keep a pending report independent of that reset. |
| [Snapshot](../../../apps/desktop/src/features/diagnostics/model.ts) | Up to a minute of samples is available while Diagnostics is open. A newly opened window may only have a single sample. Show gaps and unavailable values honestly. |
| [Guided reports](T-076-guided-voice-testing.md) | [Report preparation](../../../apps/desktop/src/features/testing/report.ts) supports a separate diagnostics run, versioned JSON and redaction. The [native ZIP writer](../../../apps/desktop/src-tauri/src/testing.rs) already accepts four standard files. Diagnostics currently leaves `notes.txt` empty. |

## FigCraft review

**18 December · Approved and promoted.** The maintainer approved both
designs and their interaction plans. Open the [Sideband workspace](../../design/Sideband%20workspace.figcraft).
The [replay script](../../design/replay/troubleshooting-reports.py) applies
the approved flows to revision `3ecee3b`. The temporary page is gone.

- In **Settings → Report a problem · #209**, start at
  **Report · Diagnostics · desktop**. Choose **Report a problem**, select
  the note box to enter an example and choose **Review report**. The note
  is absent from the text and **ZIP contents → notes.txt** is empty.
- Choose **Edit**, check **Include my note when copying or saving** and
  review again. Compare **Text to copy** and **ZIP contents**. Use
  **View** beside any filename. Only the separate note file contains
  the reviewed words. The note never goes into the measurements or logs.
- In **Settings → Report offline · #209**, start at
  **Offline · Help · compact**. Choose **Report a problem** with no
  connection or history. The report explains why readings are missing.
- Select the copy preview to simulate clipboard denial or the file chooser
  hint to simulate a failed save. Try again with the same snapshot or
  discard it. FigCraft simulates typing, copying and saving. Long JSON
  previews show excerpts. The implementation must show the full files.

| Section | Frame naming |
|---|---|
| Settings → Report a problem · #209 | **Report · Diagnostics** and every shared state prefixed with **Report ·** |
| Settings → Report offline · #209 | **Offline · Help** and every shared state prefixed with **Offline ·** |
| Interaction plan → Report a problem · #209 | Capture the moment, Review before sharing |

All screens end with **· desktop** or **· compact**. The Diagnostics window
is 960 × 704 or 760 × 600. Help opens from the 1440 × 900 or 760 × 600 app.
The two interaction boards use their exact titles.

| Shared states | Names between the prefix and size |
|---|---|
| Draft | Start, Private note, Include note |
| Review | Review, Note excluded, Note included |
| Files and feedback | ZIP contents, Copied, Saved, Clipboard blocked, Save failed |
| Individual files | report.json, diagnostics.log, schema.json, notes.txt |

For files and feedback, the absence of a modifier means no note was
typed. **· Private** means a note was typed and left out. **· With note**
means the author opted in. Each file preview follows the same rule.
Compare **Report · notes.txt · Private · desktop** with
**Report · notes.txt · With note · desktop**.

## Implementation scope

1. Review the Help and Diagnostics entries, optional note, offline
   behavior and local exports. Get approval before promoting the draft
   or changing the app UI.
2. Reuse the Diagnostics window. Freeze one report when requested, using
   only the available samples for that session. On first open, use the
   first available reading. Preserve the capture time, build, report ID
   and data through edits, retries and connection changes. Keep live
   collection independent. No new background recorder or server request
   for problem submission. [#288](https://github.com/tommyri/sideband/issues/288)
   later added a local recorder and a time range, still without server requests.
3. Keep the draft in memory. Start with inclusion off and reset it
   whenever the note changes. Limit the text to 4,000 characters per the
   [schema](../../../apps/desktop/src/features/testing/report.schema.json),
   redact recognized secrets before review and explain that names and
   private details may remain. Let people edit or remove their words.
   Keep free text out of event logs. Close or discard without writing
   an unfinished report.
4. Prepare one reviewed result for explicit copy and local ZIP export.
   Copy only the displayed text. Show the full contents of each ZIP entry
   on request. The note appears only in a separate section of copied text
   and in `notes.txt` after opt-in. Keep `report.json`’s notes field empty
   and never put the note in events. Preserve the existing filenames, schema
   and recording exclusions. No automatic upload, chat post or clipboard write.

## Acceptance criteria

- [x] Verify that the log in the existing Diagnostics ZIP matches the
      reviewed events, including a seeded URL, and that the notes file
      stays empty when the person has provided no note.
- [x] Draft both entry points, both sizes and two interaction boards.
      Check the prototype paths for no note, an excluded note and an
      included note, including each file preview and failed export.
- [x] Approve the designs and interaction plan before UI implementation.
- [x] Exercise both entry points during a simulated call, offline and
      with no prior samples. Reopening a pending report cannot replace the draft, mix
      two sessions or interrupt a guided test. Later measurements cannot
      change a frozen report.
- [x] Verify preview, clipboard and all ZIP entries against seeded private
      data. Automated fields exclude names, addresses, local paths, device
      identities, chat text, credentials, invitations and raw errors. A
      user's reviewed words are the only permitted free text. No recording,
      screenshot or raw log is attached.
- [x] Exercise edit, discard, keyboard navigation, clipboard denial, failed
      save and retry. A failed export preserves the reviewed contents.
      Closing without exporting leaves no local file or persisted draft.
- [x] Compare the running flow with approved desktop and compact FigCraft
      frames. Repeat Help, Diagnostics, report, browser and native ZIP
      checks. Update [testing instructions](../../testing-app.md#live-diagnostics)
      and the [alpha checklist](../../alpha-test-checklist.md).
- [ ] On installed Windows x64 first, have a friend produce a report during
      game sharing. Check the actual clipboard and extracted archive locally.
      Verify the friend can find the file and decide whether to share it.
      Repeat on Apple silicon. Record only sanitized outcomes.
