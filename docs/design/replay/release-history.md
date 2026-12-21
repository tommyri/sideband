# Release history

In the [Sideband workspace](../Sideband%20workspace.figcraft), open **Settings → Release history · #169**. This extends the [Updates and build route](voice-updates.md).

## Interaction plan → Release history · #169

Present **Browse past releases**. Choose Desktop or Compact for any of the following states.

## Settings → Release history · #169

| Desktop (1440 × 900) | Compact (760 × 600) |
|---|---|
| History · Updates · desktop | History · Updates · compact |
| History · All releases · desktop | History · All releases · compact |
| History · Installed · desktop | History · Installed · compact |
| History · Earlier release · desktop | History · Earlier release · compact |
| History · Update available · desktop | History · Update available · compact |
| History · History during update · desktop | History · History during update · compact |

1. In **Updates**, select **Release history**. The example shows the five newest entries. Older previews continue below the fold.
2. Select **0.1.4-alpha.5** to read the installed version’s notes. Collapse it and choose **0.1.4-alpha.2** to see an earlier release. The prototype links these two rows as examples.
3. Start at **Update available** and expand **Release history**. Alpha.4 is installed. The pending alpha.5 announcement remains with the download action. Close history to return to the same offer.
4. Choose **Close** or press Escape to return to the room.

Run `python3 -B docs/design/replay/release-history.py` to [replay the approved flow](release-history.py) on the base workspace. It also accepts the reviewed draft and preserves its layers. The script reads the historical notes from [docs/releases](../../releases).
