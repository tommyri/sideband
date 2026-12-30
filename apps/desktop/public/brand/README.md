# Sideband identity

Selected on 2026-11-03: **Sideband**, with the **offset-bands** logo (concept 01).
Domain selection is deferred. The [exploration notes](../../design/sideband-exploration/README.md)
preserve the naming research, logo decision and links to the historical boards.

`sideband-mark.svg` is the editable vector master, redrawn from the selected
concept. Its two offset bands form an S. Teal is `#00b79c`; the app icon uses
warm white `#faf7f0` on charcoal `#24282b`. The SVGs have transparent outer areas.

`sideband-app.svg` and the native PNG/ICO/ICNS icons are generated. Regenerate
from the repository root after installing desktop dependencies:

```sh
node scripts/generate-brand-icons.mjs
```

The browser favicon and server rail use the vector mark. Packaged apps and the
existing tray use the native app icon. The monochrome `tray-icon.png` is also
provided for future template-icon integration.

The application ID `com.socialspeak.desktop`, `ss-*` commands, protocol IDs,
environment variables and existing storage keys remain stable for
compatibility, and historical migrations are immutable. A server name an
operator chose is user data. Use Sideband for everything else.
