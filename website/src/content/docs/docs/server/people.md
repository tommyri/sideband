---
title: People and access
description: Lost devices, bans, sessions, roles and how to get administrator access back.
---

Most of this is in the app, under **Server administration**. The terminal is for what the app can't do, and for when nobody can sign in.

## How accounts work

There are no passwords and no email addresses. A person's profile is a key that stays on their computers. The server only knows the public part. So you can never reset someone's sign-in, and a leaked database holds no passwords to crack.

```sh
sudo sideband-admin user list
```

## Someone lost their computer

**They have another computer or a backup file of their profile:** they sign in with that, and remove the lost device in their own settings. An administrator can also do it in the app: open **Server administration → Members**, choose **⋯** beside the person and then **Devices…**. The app never removes someone's only computer, because no backup would work after that. In the terminal:

```sh
sudo sideband-admin user devices --username mika list
sudo sideband-admin user devices --username mika revoke --id DEVICE
```

**They have nothing left:** nobody can restore the account. Delete it and send them a new invitation. They can take the same name again. In the app, choose **⋯ → Delete account…** in **Members**. In the terminal:

```sh
sudo sideband-admin user delete --username mika
```

Deleting an account:

- signs it out everywhere, at once from the app and within 30 seconds from the terminal, and removes its roles and room invitations,
- revokes the invitations it made,
- **keeps its messages and files**, shown as "Deleted member",
- deletes group conversations where nobody else is left,
- ends its ban, so ban someone you want to keep out, and keep the account.

The app doesn't delete an administrator's account until the role is taken away. The terminal does.

The new account is a new member. It doesn't get the old one's roles or direct messages. If their app still has the server saved, they choose **Remove server** and join again.

## Someone may have stolen access

Remove the stolen device in **Members → ⋯ → Devices…**. That also ends its sessions. To end every session of the account as well, use the terminal:

```sh
sudo sideband-admin user sessions list --username mika
sudo sideband-admin user sessions revoke --username mika --all
sudo sideband-admin user devices --username mika list
sudo sideband-admin user devices --username mika revoke --id DEVICE
```

**Always remove the device.** Ending the sessions alone doesn't stop a device that still has the key: it signs in again. Connections close within 30 seconds.

## Kick, time out and ban

| | What happens | Where |
|---|---|---|
| **Time out** | They can read and talk but not write, for up to a day | App |
| **Kick** | They're disconnected, and can come back at once | App |
| **Ban** | They can't connect, for a time or permanently | App or terminal |

```sh
sudo sideband-admin user ban --username mika --reason "Spam"
sudo sideband-admin user unban --username mika
```

Use the app if you can. A ban from the terminal doesn't disconnect someone who is connected until the server restarts. A ban is for an account. On an open server the same person can come back with a new profile, so also set **Registration** to **Invite only**.

## Roles

- Everyone has the automatic role, **User** on new servers.
- The first account has **Admin**, which can do everything.
- **Mod** exists from the start, but nobody has it until you give it to someone.
- People can only change roles and members below their own highest role. All administrators are equal, and there's no owner above them.

The [user guide](/docs/app/administration/) covers roles, private rooms, slow mode and the rest of the administration window.

## Nobody can administer the server

**Someone still has an account.** Make that person an administrator, then restart the server:

```sh
sudo sideband-admin role grant-admin --username mika
```

**Nobody has an account anymore.** Make a new owner invite. The person who uses it gets the Admin role:

```sh
sudo sideband-admin invite create --owner
```

This only works while no member exists. If the only administrator lost their profile and other members remain, delete that account, invite the person again and grant them Admin.

Anyone with root access to the machine can do all this. That's how it's meant to be: the machine decides who runs the server.
