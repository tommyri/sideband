# An app's file

What is in the one file that an app comes as, for [#87](https://github.com/tommyri/sideband/issues/87).

## Making one

`node scripts/app-file.mjs examples/apps/krillion` makes `krillion-1.1.sideband`. The folder has:

- `app.js`, the code. The rules are read from what it gives to `app()`, so making the file runs the code.
- `app.json` with `id`, `version`, `author` and `places`.
- A picture called `icon`, and one called `picture`. Both can be left out.

The first time, it makes your key in `~/.sideband/app-author.pem`. **Keep that file, and don't share it.** Use
`--key` for another place. Give each update a new version.

[Krillion's own file](../../../examples/apps/krillion/README.md) is in the repository for others to download. After a
change to it, give `app.json` a new version. Whoever has its key then makes the file:

```sh
node scripts/app-file.mjs examples/apps/krillion --key <its key> --out examples/apps/krillion/krillion.sideband
```

`scripts/app-file.test.mjs` checks the signature, the author's key, and that a file with the same version has the
same content as the folder. The key itself never goes in the repository.

**Built on 29 December 2026.** The server checks and keeps it, and people install it on the
[Apps page](../07-sideband-apps.md#managing-apps).

## The outer part

The file ends in `.sideband` and is JSON:

| Name        | What it is                                                                   |
| ----------- | ---------------------------------------------------------------------------- |
| `sideband`  | `1`, the kind of file. A higher number needs a newer Sideband                |
| `app`       | The app, as one text with JSON in it                                         |
| `key`       | The author's public Ed25519 key, 32 bytes in base64                          |
| `signature` | Over `sideband-app-1`, a line break and exactly the text in `app`, in base64 |

The app is a text and not an object, so that everyone checks the same bytes. A file with anything else in it
is refused.

## The app

| Name      | What it is                                                                                         |
| --------- | -------------------------------------------------------------------------------------------------- |
| `id`      | What the author calls it in their own list: 1 to 64 small letters, digits and hyphens              |
| `version` | One to three numbers with dots, such as `1.0`                                                      |
| `author`  | What the author calls themselves, up to 50 characters. Nobody checks it                            |
| `rules`   | `format`, `name`, `round` and `data`, as in [What an app remembers](app-data.md)                   |
| `places`  | Some of `line`, `card`, `beside` and `room`: [where it shows](app-views.md#one-app-several-places) |
| `icon`    | PNG, JPEG or WebP in base64, up to 256 KB and 512 pixels on a side. Can be left out                |
| `picture` | The same, up to 1 MB and 2,048 pixels. It shows before installing. Can be left out                 |
| `code`    | The JavaScript that runs on each member's device, up to 2 MB                                       |
| `source`  | The code as the author wrote it: up to 200 files, by path. Can be left out                         |

The whole file is at most 4 MB.

**The key and the `id` say which app it is.** An update has the same of both. Someone else can use the same
`id`, and then it is another app. An author who loses the key can't update what they have shared.

The rules stand in the file as plain data, because the server never runs the code. What someone reads before
they install an app is written from the rules, and so is what the server enforces. The code can't change them.

## When a file can't be used

The server answers with a code, and the desktop has words for each:

| Code           | Why                                                                        |
| -------------- | -------------------------------------------------------------------------- |
| `not_an_app`   | It isn't JSON with these four parts                                        |
| `changed`      | The signature doesn't fit                                                  |
| `newer`        | It has a part this version doesn't know                                    |
| `mistake`      | Something in it is wrong. The text is for the author                       |
| `too_large`    | It is larger than 4 MB                                                     |
| `installed`    | This server has the app. Update it instead                                 |
| `removed`      | The app was removed less than 7 days ago. Bring it back or delete it first |
| `full`         | The server has 50 apps, with the removed ones                              |
| `other_app`    | An update for another app                                                  |
| `other_author` | An update that someone else signed                                         |
| `cant_update`  | The new rules don't fit [what is there](app-data.md#when-the-rules-change) |

Nothing changes then. The commands and routes are in the [protocol](../02-protocol.md#installing-apps).
