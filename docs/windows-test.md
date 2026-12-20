# Sideband for Windows x64 · test build

This unsigned build is for a short test with a host you trust. It runs from
an extracted folder on Windows with WebView2 installed. It leaves the
installed Sideband executable in place and does not install updates.

## Before you start

- Confirm the commit in `build-info.json` and the executable's SHA-256 with
  the person who supplied the build. In PowerShell in the extracted folder,
  run `Get-FileHash .\socialspeak-desktop.exe -Algorithm SHA256`. Stop if
  anything differs or Windows policy blocks the app. Keep security protections on.
- **The test shares your Sideband profile and settings with the installed
  app under the same Windows account.** Back up your profile and keep the
  recovery words private. To isolate the test, use a separate Windows
  account and a test profile. Check with the host that the server revision
  matches the test. A build with data format changes needs a separate account.
- Quit the installed app from the system tray. Closing its window can leave
  it running. Run only one copy at a time.

## Run the test

1. Extract the whole ZIP. Double-click `socialspeak-desktop.exe`.
2. Open **About this test build** in the tray menu. Check the commit and
   test channel. Open Diagnostics with **Ctrl+Shift+D** before reproducing
   the issue. Follow your host's test instructions.
3. For a screen-share check, watch moving content with sound for a minute.
   Deafen and undeafen, then mute just the share and close its volume panel.
   Confirm motion continues after restoring sound. If it stalls, save a ZIP
   from **Report a problem** within the first minute. Share it privately.

## Return to the installed alpha

Quit the test from the tray, then open Sideband from Start. Confirm the
alpha version in About. Delete only the extracted test folder and ZIP.
No uninstall is needed. Changes to your profile or settings remain.
