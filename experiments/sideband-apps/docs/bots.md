# Bots

A bot is a program that signs in with an account of its own. You write it in any
language and keep it running. Sideband never starts it for you.

[Build a bot that listens](guides/coin-bot/README.md) shows it step by step.

| Choose a bot when | Choose an [app](how-it-works.md) when |
|---|---|
| It has to reach something outside Sideband | Everything happens in Sideband |
| It has to read what people write | People press, draw or fill in something |
| You already have a program | You don't want to run one |

This page is the short version. The whole reference, with every event and custom
emoji, is [Writing a bot](../../../docs/bots.md).

## Account and rights

```bash
ss-server bot create --username coin --scopes VIEW_CHANNEL,SEND_MESSAGES
```

The **token** is shown once and doesn't run out. **Scopes** are the most the bot can
ever do. It can do something only when its roles allow it *and* its scopes include
it.

| | |
|---|---|
| `VIEW_CHANNEL` | See channels and what's written there |
| `SEND_MESSAGES` | Write |
| `ADD_REACTIONS` | React |

| To | Run |
|---|---|
| See every bot | `ss-server bot list` |
| Get a new token, and stop the old one | `ss-server bot reset --username coin --scopes …` |
| Stop it | `ss-server bot revoke --username coin` |

## Talking to the server

Every request has the header `Authorization: Bot <token>`.

| To | Send |
|---|---|
| Listen | `GET /api/v1/events` |
| Write | `POST /api/v1/channels/{id}/messages` with `{ "content": "Hi" }` |
| Change its own message | `PATCH /api/v1/messages/{id}` |
| Remove its own message | `DELETE /api/v1/messages/{id}` |
| React | `PUT /api/v1/messages/{id}/reactions/{emoji}` |
| See the channels it can see | `GET /api/v1/channels` |
| See the members | `GET /api/v1/members` |

Ids come in base64. In an address, use `-` for `+` and `_` for `/`.

## Events

`/api/v1/events` stays open and sends one line of JSON for each thing that happens,
after the word `data:`.

| | |
|---|---|
| `welcome` | First of all. Who the bot is, and what it can see |
| `messageCreated` | Someone wrote something |
| `reactionAdded`, `reactionRemoved` | Someone reacted, or took it back |
| `sessionRevoked` | The token was stopped. Give up |

Add `?prefix=!` to get only the messages that start with `!`. Do that if you can.
What you don't get, you can't leak.

The stream ends after nine minutes. Connect again, and start from the new `welcome`.
What happened in between isn't repeated.

## Limits

50 requests at once, then five each second. Two open streams. When you get `429`,
wait as many seconds as `Retry-After` says.

Bots can't talk in voice rooms or send files yet.
