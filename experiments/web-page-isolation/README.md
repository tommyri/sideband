# Can Sideband show a web page that anyone wrote?

Tested 23 December 2026 on one Mac (macOS 27), with Tauri 2.12.7. Throwaway code. **Windows and Linux are not tested.**

**Answer: yes on this Mac, but only in a view of its own, with the network cut and Sideband ready to kill it.** Inside Sideband's own page it isn't safe, because one stuck page freezes all of Sideband.

A small stand-in for Sideband shows a hostile page in different ways:

| Name | What it is |
| --- | --- |
| open | No protection. Shows that the test notices when something gets out |
| direct | A view of its own, with the page straight in it |
| inside | A sandboxed frame in Sideband's own page |
| apart | A view of its own, holding a sandboxed frame |

## Getting out

The page tried about 50 ways to reach the network, Sideband's commands, Sideband's page, other apps and stored data.

| | open | direct | inside | apart |
| --- | --- | --- | --- | --- |
| Requests that arrived | 27 kinds | none | none | none |
| WebRTC, before it was switched off | got out | not listened for alone | got out | got out |
| WebRTC, switched off | – | none | none | none |
| Name lookups, WebRTC and early connections off | – | got out | got out | **none** (no network) |
| Ran one of Sideband's commands | yes | **yes** | no | no |

- The usual page rules (CSP) don't stop WebRTC, early connections or name lookups. A name lookup alone can carry a secret out.
- Only a view of its own can have its network cut: "apart" gets a proxy that doesn't exist. Its own files still load, because they don't use the network.
- "direct" could run the stand-in's commands. The frame in "apart" is what prevents that.
- WebRTC and early connections were switched off with private macOS settings. Whether the dead proxy alone would stop WebRTC wasn't tested.

## Freezing

| | inside | apart |
| --- | --- | --- |
| The page never stops working | **Sideband stands still**, also after the page is removed. Only killing and reloading Sideband's page helped | Sideband doesn't notice |
| The page takes 1 GB of memory | Taken from Sideband's own process, given back 0.7 s after removal | Its own process, gone 20 ms after closing |

- There is no built-in memory limit. Sideband has to measure and close.
- **Closing a stuck view doesn't stop it.** Its process was still there 12 seconds later. Killing the process took 25 ms.

## Is it good enough to be worth it?

- 20,000 spinning 3D cubes: 55–60 pictures a second. 5,000 circles: 60.
- Before the first click in the page, the system holds it to 30. A click lifts that.
- A message to Sideband and back takes about 0.1 ms.
- WebAssembly works.

## Before Sideband could offer this

1. Run the same test on Windows and Linux, where the network, WebRTC and killing are done with other settings.
2. Tauri still calls several views in one window unfinished (`unstable`). Check resizing, keyboard focus, screen readers and Sideband's own menus on top of the view. None of that was tested.
3. Build the watchdog: a sign of life, a memory limit, and a real kill.

## Run it

```bash
cargo build --release --features custom-protocol --manifest-path experiments/web-page-isolation/Cargo.toml
```

```bash
python3 experiments/web-page-isolation/drive.py experiments/web-page-isolation/target/release/web-page-isolation probe,leave,names,leave-names 50 open:on inside:off apart:off
```

Other phases: `stuck`, `hog`, `draw` (run `draw` alone). `KILL=yes` kills a stuck view, and `CLICK=yes` clicks in the page. `off` closes WebRTC, early connections and the microphone, and cuts the network for views of their own.
