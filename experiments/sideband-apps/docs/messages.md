# Messages from outside

A webhook is an address that writes in one channel. Anything that can send a web
request can use it. It only writes. It can't read or answer.

[Let your oven speak](guides/oven-speaks/README.md) shows it step by step.

## Make one

**Server administration → Webhooks**. You need **Manage server**. The address is
shown once:

```text
https://chat.example.org/api/v1/webhooks/{id}/{token}
```

Anyone who has it can write in the channel. **Revoke** stops it at once.

## Send

`POST` JSON to the address, with the header `Content-Type: application/json`:

```json
{ "username": "Oven", "content": "Pizza is ready." }
```

| | |
|---|---|
| `content` | The words. Up to 2,000 characters. They look the way they would if someone had typed them |
| `username` | Who it's from. Up to 80 characters. The webhook's own name if you leave it out |

The answer is `{ "id": "…" }`, the message's id.

## Things that already send webhooks

Many services can send to an address by themselves. Three shapes are understood:

| From | Becomes |
|---|---|
| Discord-style messages with `embeds` | The title and description of up to three |
| GitHub, when someone pushes | Who, where, and the first commit |
| Grafana alerts | The state, title and message |

Everything becomes plain text. Pictures and colours are left out.

## Limits

30 messages at once, then one every two seconds, for each webhook. At most 64 KB
each.

| Answer | Why |
|---|---|
| `400` | Not JSON, no words, or too many of them |
| `404` | The address is wrong, or it was revoked |
| `415` | The `Content-Type` is missing |
| `429` | Too many. Wait as many seconds as `Retry-After` says |

If your server made its own certificate, give your program that certificate. Don't
turn the check off, because the address is a password and would be sent to anyone
who answers.
