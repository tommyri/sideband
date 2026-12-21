# Voice activation sensitivity

Open the [Sideband workspace](../Sideband%20workspace.figcraft) on **Settings**. This extends the [Audio setup flow](windows-sharing-voice.md). Select a frame in Layers and press Shift+2 to fit it.

## Settings · Voice activation · #205

1. Start at **Sensitivity · Default · compact**. Click the left half of the track for an example with less sensitivity or the right half for more. **Cancel** restores the original threshold. **Apply** saves the selected value.
2. From **Default**, press Right Arrow to change the threshold by 1 dB. Press Left Arrow to step back.
3. In **More sensitive**, select **Not applied** to simulate a failed save. Try **Retry** or **Cancel**.
4. In **One shortcut · #201 → Mouse 4 active**, choose **Voice activation**. Compare **Selected** with the active mode after **Apply**. **Cancel** returns to Push-to-talk.
5. In **Default**, choose **Test mic** to try the [live meter](live-mic.md). Its walkthrough also covers listening, transmitting, muting and editing during a call.

The prototype simulates input and saving. Controls outside these paths provide context. Desktop is 1440 × 900. Compact and 125% use a 760 × 600 window.

| Desktop | Compact | Enlarged |
|---|---|---|
| Sensitivity · Default · desktop | Sensitivity · Default · compact | Sensitivity · Default · 125% |
| Sensitivity · More sensitive · desktop | Sensitivity · More sensitive · compact | Sensitivity · More sensitive · 125% |
| Sensitivity · Less sensitive · desktop | Sensitivity · Less sensitive · compact | Sensitivity · Less sensitive · 125% |
| Sensitivity · Keyboard · desktop | Sensitivity · Keyboard · compact | Sensitivity · Keyboard · 125% |
| Sensitivity · Saved −55 · desktop | Sensitivity · Saved −55 · compact | Sensitivity · Saved −55 · 125% |
| Sensitivity · Saved −30 · desktop | Sensitivity · Saved −30 · compact | Sensitivity · Saved −30 · 125% |
| Sensitivity · Saved −41 · desktop | Sensitivity · Saved −41 · compact | Sensitivity · Saved −41 · 125% |
| Sensitivity · Apply failed · desktop | Sensitivity · Apply failed · compact | Sensitivity · Apply failed · 125% |
| Sensitivity · Selected · desktop | Sensitivity · Selected · compact | Sensitivity · Selected · 125% |

## Interaction plan · Voice activation · #205

Open **Adjust voice sensitivity** for the mapping between sensitivity and threshold, keyboard controls and the save behavior. Select a size to try each example.

Run `python3 -B docs/design/replay/voice-sensitivity.py` from the repository root on the base workspace or the uncommented draft. The [replay script](voice-sensitivity.py) publishes the approved sections and redirects the earlier entry points. The original frames remain in **Settings → Archive · Voice activation · #201**.
