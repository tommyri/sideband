# Krillion for Sideband

Share your daily dive in [Krillion](https://krillion.io) without spoiling it. Everyone adds their own score and
answers, and only then sees how deep the others went and what they said. It isn't made by or connected to Krillion.

**[Download krillion.sideband](https://github.com/tommyri/sideband/raw/main/examples/apps/krillion/krillion.sideband)**
(version 1.1)

## What you need

- A Sideband server and desktop app, both version 0.1.4-alpha.10 or later. Everyone who uses Krillion needs that
  version of the desktop app.
- **Manage apps** on the server, to install it.
- Windows x64, or macOS 15 or later with Apple Silicon. [Linux is experimental](../../../docs/testing-app.md#install-and-identify).
  The file is the same for all of them.

## Install

1. Open **Server administration → Apps** and choose **Install from a file**.
2. Choose the file. **Try it first** shows it with pretend friends.
3. Choose who can use it and where it posts, then **Install Krillion**.

It shows below the channels. You can add a dive by pasting the two screenshots from Krillion: the result and
The catch. They are read on your own computer and sent to nobody.

## Update

Download the file again. Open **Server administration → Apps**, choose **Manage** on Krillion and then
**Update from a file**. All dives stay. When you come from version 1.0, also choose a channel under
**Where it posts**.

An update only works when it's signed with the same key. If yours came from another author, Sideband says so.
That is then another app, and installing this one beside it starts without its dives.

## For developers

`app.js` is all of it. [An app's file](../../../docs/plan/notes/app-file.md) says how to make an app of your own,
and how this file is published.
