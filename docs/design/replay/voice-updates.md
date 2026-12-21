# Update during a voice call

Open the [Sideband workspace](../Sideband%20workspace.figcraft). This flow extends the [Updates and build route](https://github.com/tommyri/sideband/issues/169). The example versions illustrate the flow for builds that include the new updater.

## Settings → Updates during voice · #169

| Desktop (1440 × 900) | Compact (760 × 600) |
|---|---|
| Update · Update available · desktop | Update · Update available · compact |
| Update · Downloading · desktop | Update · Downloading · compact |
| Update · Ready in voice · desktop | Update · Ready in voice · compact |
| Update · Download failed · desktop | Update · Download failed · compact |
| Update · Restarting · desktop | Update · Restarting · compact |
| Update · Already left · desktop | Update · Already left · compact |
| Update · Installing · desktop | Update · Installing · compact |
| Update · Install failed · desktop | Update · Install failed · compact |

1. Start at **Update available** and select **Download update**. Close Settings or press Escape to stay in the room. Select the download status to simulate verification finishing.
2. In **Ready in voice**, choose **Later** to keep talking. Try **Leave voice and restart** to end the call and install in one action. Select the installation status to simulate an installer failure.
3. Start at **Download failed** to retry while still talking. Compare **Already left** to see what happens if you leave the room before installing.

## Chat and voice → Updates during voice · #169

| Desktop (1440 × 900) | Compact (760 × 600) |
|---|---|
| Update · Rejoin offer · desktop | Update · Rejoin offer · compact |
| Update · Joining muted · desktop | Update · Joining muted · compact |
| Update · Room unavailable · desktop | Update · Room unavailable · compact |

Press Enter on **Restarting** to simulate the new version opening. Try **Dismiss**, or select **Rejoin muted** and then the joining status to simulate success. Compare **Room unavailable** after a permission change.

## Interaction plan → Updates during voice · #169

Open **Update without leaving early**. The desktop and compact buttons link to each scenario. The prototype simulates transfers, errors and installation. Unrelated controls show context.

Run `python3 -B docs/design/replay/voice-updates.py` on the base workspace to [replay the approved changes](voice-updates.py). It also accepts the uncommented draft. It preserves unrelated pages, including other drafts.
