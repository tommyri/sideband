# Roles and voice volume

Open the [Sideband workspace](../Sideband%20workspace.figcraft) on **Server administration** for roles or **Chat and voice** for volume. Both approved plans are under **Interaction plan**. Select a frame under Layers, press Shift+2 to fit it and use Present. Desktop is 1440 × 900. Compact is 760 × 600.

## Roles and permissions (#208)

1. Start at **Access · Members**. Select the search field to simulate searching for Owen. Choose Owen, then Mod. Select **Check access**. Select **#staff** to compare the invite-only Briefing room, then **Briefing** to inspect Green Room. Return to Owen and save. Select Mod again to see removal.
2. To test leaving with edits, select Mod on Owen’s original screen and use Close or Escape. Try **Keep editing**. Open **Changed elsewhere** and **Save failed** directly to compare recovery.
3. In **Access · Roles**, select Mod and toggle Kick members. Select Admin for the protected state. For a server without Mod, start from **Access · Existing server** and select **Create Mod**.
4. In **Access · Channels**, select #staff. Under Send messages choose Allow, then **Check access → Owen**. Return to #staff and save. This example starts with Owen already assigned Mod. Select Inherit on the original screen to preview removing the exception.

## Live voice volume (#193)

1. Start at **Volume · People**. Select Mina’s tile, then **View profile**. Alternatively open Members, select Mina and choose **View profile**.
2. Select the slider to simulate dragging to 65%. Select it again to simulate release, or close and reopen from Mina’s tile. Try **Mute for me → Reset to 100% → Unmute for me**.
3. From 100%, press Right Arrow for the keyboard example. Open **Save failed** and **Disconnected** directly to check recovery.
4. **Volume · Mina at 100%** shows Server mute, Kick and Ban together at both sizes. Mina outranks the listener, so these controls are disabled. Move people by dragging them in Channels with the appropriate permissions. The dialog no longer includes a room selector or Move member button.

These examples simulate searches, choices, saves, slider movement and audio. Each route uses sample data. Unrelated controls are shown for context. The [replay script](roles-volume.py) builds and promotes the approved sections, updates starting points and archives previous role examples. Run `python3 -B docs/design/replay/roles-volume.py` at the repository root against the workspace from `a48afbf` before these flows were promoted. The script stops if the sections already exist.

## Frame index

### Server administration · Members · #208

| Desktop | Compact |
|---|---|
| Access · Members · desktop | Access · Members · compact |
| Access · Search members · desktop | Access · Search members · compact |
| Access · Owen · desktop | Access · Owen · compact |
| Access · Add Mod · desktop | Access · Add Mod · compact |
| Access · Check access · desktop | Access · Check access · compact |
| Access · Join Green Room · desktop | Access · Join Green Room · compact |
| Access · Current access · desktop | Access · Current access · compact |
| Access · Saved access · desktop | Access · Saved access · compact |
| Access · Invitation needed · desktop | Access · Invitation needed · compact |
| Access · Mod assigned · desktop | Access · Mod assigned · compact |
| Access · Remove Mod · desktop | Access · Remove Mod · compact |
| Access · Unsaved changes · desktop | Access · Unsaved changes · compact |
| Access · Protected member · desktop | Access · Protected member · compact |
| Access · Changed elsewhere · desktop | Access · Changed elsewhere · compact |
| Access · Save failed · desktop | Access · Save failed · compact |

### Server administration · Roles · #208

| Desktop | Compact |
|---|---|
| Access · Roles · desktop | Access · Roles · compact |
| Access · Search roles · desktop | Access · Search roles · compact |
| Access · Mod permissions · desktop | Access · Mod permissions · compact |
| Access · Review role change · desktop | Access · Review role change · compact |
| Access · Role saved · desktop | Access · Role saved · compact |
| Access · Existing server · desktop | Access · Existing server · compact |
| Access · Create Mod · desktop | Access · Create Mod · compact |
| Access · Mod created · desktop | Access · Mod created · compact |
| Access · Protected role · desktop | Access · Protected role · compact |

### Server administration · Channels · #208

| Desktop | Compact |
|---|---|
| Access · Channels · desktop | Access · Channels · compact |
| Access · Search channels · desktop | Access · Search channels · compact |
| Access · Staff chat · desktop | Access · Staff chat · compact |
| Access · Allow posting · desktop | Access · Allow posting · compact |
| Access · Inherit posting · desktop | Access · Inherit posting · compact |
| Access · Choose a member · desktop | Access · Choose a member · compact |
| Access · Check Owen · desktop | Access · Check Owen · compact |
| Access · Exception saved · desktop | Access · Exception saved · compact |
| Access · Exception changed · desktop | Access · Exception changed · compact |

### Chat and voice · Live voice volume · #193

| Desktop | Compact |
|---|---|
| Volume · People · desktop | Volume · People · compact |
| Volume · Tile actions · desktop | Volume · Tile actions · compact |
| Volume · Members · desktop | Volume · Members · compact |
| Volume · Member actions · desktop | Volume · Member actions · compact |
| Volume · Mina at 100% · desktop | Volume · Mina at 100% · compact |
| Volume · Adjust to 65% · desktop | Volume · Adjust to 65% · compact |
| Volume · Saved at 65% · desktop | Volume · Saved at 65% · compact |
| Volume · Back in voice · desktop | Volume · Back in voice · compact |
| Volume · Muted for me · desktop | Volume · Muted for me · compact |
| Volume · Reset while muted · desktop | Volume · Reset while muted · compact |
| Volume · Mute at 100% · desktop | Volume · Mute at 100% · compact |
| Volume · Adjust while muted · desktop | Volume · Adjust while muted · compact |
| Volume · Keyboard at 105% · desktop | Volume · Keyboard at 105% · compact |
| Volume · Save failed · desktop | Volume · Save failed · compact |
| Volume · Disconnected · desktop | Volume · Disconnected · compact |
| Volume · Reset to 100% · desktop | Volume · Reset to 100% · compact |

### Interaction plan · Roles and permissions · #208

- Give someone a role
- Understand channel access

### Interaction plan · Voice volume · #193

- Adjust one voice
- Recover a volume change
