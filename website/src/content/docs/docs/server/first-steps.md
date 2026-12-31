---
title: First steps
description: Claim your new Sideband server, set who can join, and invite people.
---

The server is running and the log shows an owner invite. Now claim it.

## Claim the server

1. Install the [Sideband app](/download/), in the same version as the server.
2. Add a server and enter **the address that everyone will use**, such as `voice.example.com`. Your account belongs to [that exact address](/docs/server/#pick-an-address-you-can-keep), so don't use `localhost` or a local IP address. Add the port only if it isn't 443.
3. With a self-signed certificate the app asks if you trust the server. Open **Security details** and compare the fingerprint with the one in the server's log. If they match, choose **Trust and continue**.
4. Enter the owner invite and choose **Join with profile**.

You now have the **Admin** role, which can do everything in the app. The owner invite stops working.

If you lost the invite before anyone joined, make a new one:

```sh
sudo sideband-admin invite create --owner
```

## Set it up

Open the menu above **Channels** and choose **Server administration**.

- **Server settings** has the name, icon and who can join.
- **Manage channels** adds voice rooms, text channels and categories.
- **Roles and permissions** decides what people can do.
- **Storage** decides how long uploads are kept. **New servers delete uploads after 7 days**, so set this before someone shares something they want to keep. See [Storage](/docs/server/storage/).

## Invite people

1. Open **Invites** in **Server administration**.
2. Create an invitation for each friend. Choose how long it lasts and how many can use it.
3. Choose **Copy link** and send it privately.

A link holds the address, the invite code and the server's identity, so your friends don't compare fingerprints. Anyone who gets the link can use it. Revoke it in the same place if it ends up in the wrong hands.

With a public certificate, the link opens a page in the browser with a button that starts the app. With a self-signed certificate, the link opens the app directly. Both kinds can be pasted into the app.

## Who can join

**Server settings → Registration** has three choices:

| Choice | Who can become a member |
|---|---|
| **Invite only** (from the start) | People with a valid invitation |
| **Open** | Anyone who knows the address. You can also **require a server password**. |
| **Closed** | Nobody new. Members can still sign in. |

Everyone needs the server password to connect, administrators included, unless they let the app remember it. Keep a copy: you can replace the password, but not look it up.

## Have a second administrator

There are no passwords and no "forgot password". A person's profile is a key on their own computer. If you're the only administrator and lose it, you need the terminal to get back in.

- Give someone you trust the **Admin** role, or keep access to the machine.
- Make a backup file of your own profile in the app.

[Lost administrator access](/docs/server/people/#nobody-can-administer-the-server) explains the way back.

**Next: turn on [daily backups](/docs/server/backups/).**
