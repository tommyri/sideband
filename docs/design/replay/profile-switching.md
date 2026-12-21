# Profile switching

In [Sideband workspace](../Sideband%20workspace.figcraft), open **Drafts · Profile switching (#60, #206)**. Choose **Present → From invitation to switching**. The draft uses the 760 × 600 desktop window. Select each empty field to simulate typing. Only the profile journey is interactive. The examples use a server that accepts a fresh invitation for a second account.

## Walkthrough

1. Choose **Join server**. Select **Profile name** to enter Tommy and **Username on Friday Games** to enter riska. Choose **Join with profile**. In Welcome, open **@riska → Disconnect**. **Connect as @riska** takes you straight back.
2. Open **Settings → Profile and devices → Create profile**. Select the name field, then **Create profile**. Studio has no memberships. Close Settings. Tommy is still connected.
3. Open **@riska**. **Disconnect** still offers **Connect as @riska**. After reconnecting, open **@riska → Join…** beside Studio. Enter the example username and new invitation code. **Cancel** keeps Tommy connected. **Join and switch** opens Welcome as @studio.
4. Open **@studio → Switch…** beside Tommy. Try **Cancel**, then confirm **Switch to @riska**. The switch applies to Friday Games. Other servers stay connected.
5. Open **@riska → Disconnect → Connect**. Select a row for one visit or turn on **Remember for this server** before choosing. Disconnect again to see the difference. Switch once while a default is set, then open **Settings** to compare the connected account and next connection. **Ask each time** clears the preference.

The other starting flows are **Create Studio**, **Join with Studio**, **Switch back to Tommy** and **Remember a profile**. This is a proposal. The existing themed pages and their flows stay in place. To replay before review, run `python3 docs/design/replay/profile-switching.py` from the repository root.

## Frame index

All sections below are on **Drafts · Profile switching (#60, #206)**. Select a frame in Layers and press **Shift+2** to inspect it.

### → Join a server · First visit · #60

- Invitation
- First profile
- Tommy
- First username
- Welcome as Tommy
- Tommy only
- One membership
- Paste invitation

### → Settings · Another profile · #206

- Profiles
- Create profile
- Name Studio
- Studio created
- Tommy still connected
- Studio has no account
- One account after setup

### → Join a server · Second membership · #60

- Join as Studio
- Studio username
- Second invitation
- Welcome as Studio
- Studio connected

### → Chat and voice · Switch accounts · #60

- Switch to Tommy
- Back as Tommy
- Tommy connected
- Switch to Studio
- Reconnect as Tommy
- Reconnect as Studio

### → Join a server · Reconnect · #60

- Two accounts
- Choose once
- Remember choice
- Tommy remembered
- Tommy default
- Studio remembered
- Studio default

### → Chat and voice · One visit · #60

- Visit as Studio
- Studio for this visit
- Studio menu
- Return to Tommy
- Visit as Tommy
- Tommy for this visit
- Tommy menu
- Return to Studio

### → Settings · Next connection · #60

- Profiles · Back as Tommy
- Profiles · Tommy remembered
- Profiles · Studio for this visit
- Profiles · Welcome as Studio
- Profiles · Studio remembered
- Profiles · Tommy for this visit

### → Join a server · Sign-in options · #60

- Choose once · Tommy
- Remember choice · Tommy
- Choose once · Studio
- Remember choice · Studio

### → Interaction plan · Profiles · #60, #206

- Create a separate profile
- Switch on this server
