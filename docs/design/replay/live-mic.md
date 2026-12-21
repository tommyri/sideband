# Live mic level on the sensitivity slider

Open the [Sideband workspace](../Sideband%20workspace.figcraft) on **Settings**. Choose a frame under Layers and press Shift+2. The prototype simulates microphone input and call status.

## Settings · Live mic level · #205

1. In **Mic level · Listening · compact**, press Enter to speak, pause, then return to quiet. The meter grows left as the sound gets louder. The white thumb marks the threshold. When speech ends, **Transmitting** stays on briefly while the meter falls.
2. Select the track in **Listening** to try −55 dBFS. **Pending** shows a mic level of −48 dBFS, enough for the new setting while the call still uses −40 dBFS. **Apply** activates the new setting. **Cancel** returns to the saved one.
3. Before a call, start at **Voice activation · #205 → Sensitivity · Default · compact**. Select **Test mic**, press Enter to cross the threshold and choose **Stop mic test** to return. The test compares the local input level with the selected threshold without sending audio.
4. Compare **Muted** with **Listening**. The muted example shows no live reading. Press Enter to simulate unmuting.

Desktop is 1440 × 900. Compact and 125% use a 760 × 600 window.

| Desktop | Compact | Enlarged |
|---|---|---|
| Mic level · Listening · desktop | Mic level · Listening · compact | Mic level · Listening · 125% |
| Mic level · Transmitting · desktop | Mic level · Transmitting · compact | Mic level · Transmitting · 125% |
| Mic level · After speech · desktop | Mic level · After speech · compact | Mic level · After speech · 125% |
| Mic level · Pending · desktop | Mic level · Pending · compact | Mic level · Pending · 125% |
| Mic level · Applied · desktop | Mic level · Applied · compact | Mic level · Applied · 125% |
| Mic level · Muted · desktop | Mic level · Muted · compact | Mic level · Muted · 125% |
| Mic level · Test below · desktop | Mic level · Test below · compact | Mic level · Test below · 125% |
| Mic level · Test above · desktop | Mic level · Test above · compact | Mic level · Test above · 125% |

## Interaction plan · Live mic level · #205

**See when voice activates** links to each example by size. Keep the [sensitivity controls](voice-sensitivity.md) and keyboard behavior.

To replay from the base workspace at `87f9266`, run `python3 -B docs/design/replay/voice-sensitivity.py` followed by `python3 -B docs/design/replay/live-mic.py` from the repository root. The [meter replay](live-mic.py) publishes both sections, adds **Test mic** to the existing **Default** entries and removes the temporary page.
