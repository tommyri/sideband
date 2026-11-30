# Bot and plugin platforms: research

Research date: 2026-11-29. Input to [the bot platform proposal](bot-platform-proposal.md);
recommendation only, no task or status change.

Sideband baseline: `356aefe`. Three passes read official developer docs, specs
and first-party repositories on the research date. Each claim links the page
it came from. "(unverified)" marks what could not be confirmed from a primary
source, and "Analysis" marks inference. The crate counts in the last part are
our own `cargo tree` measurement, not published figures. Nothing was built or
benchmarked.

Contents: [hosted platforms](#how-hosted-chat-platforms-expose-bots-and-apps)
(Discord, Slack, Telegram),
[self-hosted platforms](#extension-models-in-self-hosted-chat-platforms)
(Matrix, Mattermost, Zulip, Rocket.Chat, Stoat),
[voice peers and sandboxes](#voice-first-peers-and-sandboxed-extension-models)
(TeamSpeak, Mumble, Discord voice, WASM, scripting, client plugins).

## How hosted chat platforms expose bots and apps

Sources read 2026-11-29: official Discord, Slack and Telegram developer docs only. Items I could not confirm there are marked "(unverified)".

### Discord

- **Transport.** Two channels. The Gateway is a WebSocket the bot opens outbound; the URL comes from `GET /gateway/bot` ([Gateway](https://docs.discord.com/developers/events/gateway)). Interactions arrive either as a Gateway event or as an HTTP POST to a public Interactions Endpoint URL; the two are mutually exclusive, and the Gateway is the default ([Interactions overview](https://docs.discord.com/developers/interactions/overview)). Even Gateway-delivered interactions are answered over HTTP ([Receiving and responding](https://docs.discord.com/developers/interactions/receiving-and-responding)). The HTTP endpoint must verify Ed25519 signatures; Discord probes it and removes endpoints that fail ([Interactions overview](https://docs.discord.com/developers/interactions/overview)).
- **Auth and permissions.** One bot token. The install URL carries `client_id`, `scope` and a `permissions` bitfield; the plain bot flow needs no redirect or code exchange ([OAuth2](https://docs.discord.com/developers/topics/oauth2)). Installing to a server requires `MANAGE_GUILD`; apps can also be installed to a user, where they are limited to that user's permissions ([Application resource](https://docs.discord.com/developers/resources/application)). Event access is selected with an intents bitfield at Identify; three intents (members, presences, message content) are privileged ([Gateway](https://docs.discord.com/developers/events/gateway)).
- **Commands.** Registered by HTTP only, global or per guild; guild commands update instantly. Types: slash, user and message context menu, Activity entry point. Limits: 100 slash commands, 25 typed options each, 200 creates per day per guild. Autocomplete arrives as its own interaction. Visibility is set with `default_member_permissions`, `contexts` and `integration_types`; `dm_permission` is deprecated ([Application commands](https://docs.discord.com/developers/interactions/application-commands)). The autocomplete result cap is (unverified).
- **UI primitives.** Buttons, five select types, modals (text input, radio, checkbox, file upload) and layout components. Up to 40 components per message; `custom_id` up to 100 characters. Setting `IS_COMPONENTS_V2` disables `content` and `embeds` on that message, so embeds are now the legacy path; Text Input inside an Action Row in modals is deprecated ([Component reference](https://docs.discord.com/developers/components/reference)). Embeds: 25 fields, 6000 characters total, 10 per message ([Message resource](https://docs.discord.com/developers/resources/message)).
- **Delivery.** Each dispatch has a sequence number. After a drop the bot sends Resume with `session_id` and last `seq` to `resume_gateway_url` and gets missed events in order; sessions survive only a few minutes, after which it must re-Identify and loses the gap ([Gateway](https://docs.discord.com/developers/events/gateway)). Interactions need a first response within 3 seconds; a deferred response shows a loading state, and the interaction token then works for edits and follow-ups for 15 minutes ([Receiving and responding](https://docs.discord.com/developers/interactions/receiving-and-responding)).
- **Rate limits.** Per-route buckets reported in `X-RateLimit-*` headers with a bucket id, 50 requests per second global, `retry_after` on 429, IP restriction after 10,000 invalid requests in 10 minutes; limits must not be hard-coded ([Rate limits](https://docs.discord.com/developers/topics/rate-limits)). Gateway: 120 sends per 60 seconds, 1000 Identifies per day ([Gateway](https://docs.discord.com/developers/events/gateway)).
- **Voice.** Gateway voice state update, then a second WebSocket plus UDP with RTP/Opus. Old encryption modes ended 2024-11-18; since 2026-03-01 only DAVE end-to-end encrypted calls (MLS) are supported ([Voice connections](https://docs.discord.com/developers/topics/voice-connections)).
- **Embedded apps.** Activities are iframe web apps using `postMessage` through the Embedded App SDK: `authorize` returns a code, the developer's server exchanges it, then `authenticate` ([How Activities work](https://docs.discord.com/developers/activities/how-activities-work)). Traffic goes through a Discord proxy; unmapped hosts are blocked by CSP ([Networking](https://docs.discord.com/developers/activities/development-guides/networking)).
- **Acknowledged pain points.** Without the message content intent, `content`, `embeds`, `attachments` and `components` arrive empty ([Message resource](https://docs.discord.com/developers/resources/message)), except in DMs, mentions and the bot's own messages ([Gateway](https://docs.discord.com/developers/events/gateway)). Verification is required at 100+ guilds, and privileged intents need review above 10,000 users ([Gateway](https://docs.discord.com/developers/events/gateway)). Per-command permission overrides cannot be set with a bot token, only a user Bearer token ([Application commands](https://docs.discord.com/developers/interactions/application-commands)).
- **Hello world.** Eleven steps in the official guide, including portal setup, command registration and an ngrok tunnel ([Getting started](https://docs.discord.com/developers/quick-start/getting-started)). The tunnel is needed only because the sample uses HTTP interactions.

### Slack

- **Transport.** Events API over HTTP POST to a public Request URL, or Socket Mode: the app calls `apps.connections.open` and gets a short-lived WebSocket URL, so no public URL is needed. Socket Mode carries events, interactive payloads and slash commands; up to 10 connections, and a payload may go to any one of them. Socket Mode apps cannot be listed in the Marketplace ([Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode)).
- **Auth and permissions.** Granular OAuth scopes, requested separately for bot (`scope`) and user (`user_scope`); scopes are additive and cannot be downgraded without revoking ([OAuth](https://docs.slack.dev/authentication/installing-with-oauth)). Token kinds: bot `xoxb-` (tied to the app, survives the installer's deactivation), user `xoxp-`, app-level `xapp-` ([Tokens](https://docs.slack.dev/authentication/tokens)); Socket Mode needs an app-level token with `connections:write` ([scope](https://docs.slack.dev/reference/scopes/connections.write)). Delivered events follow granted scopes ([Events API](https://docs.slack.dev/apis/events-api/)). HTTP requests are HMAC-SHA256 signed with a five-minute replay window; verification tokens are deprecated ([Verifying requests](https://docs.slack.dev/authentication/verifying-requests-from-slack)). A single-workspace app can skip OAuth with "Install to Workspace" ([changelog](https://docs.slack.dev/changelog/2024-09-legacy-custom-bots-classic-apps-deprecation)).
- **App manifest.** One YAML or JSON document holds bot user, slash commands, shortcuts, scopes, event subscriptions, interactivity, `socket_mode_enabled` and functions ([manifest reference](https://docs.slack.dev/reference/app-manifest)). It can be pasted at creation or driven through `apps.manifest.*` with 12-hour configuration tokens and schema validation ([Configuring apps](https://docs.slack.dev/app-manifests/configuring-apps-with-app-manifests)).
- **Commands.** Declared in app config with name, description and usage hint, shown in autocomplete. The argument is one free-text string. Commands are not namespaced (the latest install wins) and cannot be invoked in threads ([Slash commands](https://docs.slack.dev/interactivity/implementing-slash-commands)).
- **UI primitives.** Block Kit: JSON blocks for messages, modals and the Home tab; 50 blocks per message, 100 per modal ([Block Kit](https://docs.slack.dev/block-kit/)). Interactions (`block_actions`, `view_submission`, shortcuts) need an ack within 3 seconds; `response_url` allows 5 replies in 30 minutes; `trigger_id` opens a modal, single use, expires in 3 seconds ([Handling interaction](https://docs.slack.dev/interactivity/handling-user-interaction)).
- **Delivery.** HTTP: 2xx within 3 seconds, three retries (immediate, 1 minute, 5 minutes), best effort, with subscriptions disabled above a 95% failure rate. No ordering guarantee is documented ([Events API](https://docs.slack.dev/apis/events-api/)). Socket Mode: every envelope must be acked by `envelope_id` ([Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode)). With Delayed Events enabled, hourly retries continue for 24 hours ([Events API](https://docs.slack.dev/apis/events-api/)). No cursor-based replay is documented on the pages read (unverified).
- **Rate limits.** Per-method, per-workspace tiers (1 to 100+ per minute), 429 with `Retry-After`, one message per second per channel ([Rate limits](https://docs.slack.dev/apis/web-api/rate-limits)). Since 2025-05-29 new non-Marketplace distributed apps get 1 history read per minute, 15 messages each; internal apps are exempt ([changelog](https://docs.slack.dev/changelog/2025/05/29/rate-limit-changes-for-non-marketplace-apps)).
- **Workflow steps.** Functions with typed inputs and outputs; the app receives `function_executed` and calls `functions.completeSuccess` or `completeError` ([Workflow steps](https://docs.slack.dev/workflows/workflow-steps)).
- **Deprecated.** RTM is legacy and unavailable to granular-permission apps ([RTM](https://docs.slack.dev/legacy/legacy-rtm-api)). Outgoing webhooks are legacy; use `message.channels` events ([Outgoing webhooks](https://docs.slack.dev/legacy/legacy-custom-integrations/legacy-custom-integrations-outgoing-webhooks)). Legacy custom bots ended 2025-03-31. Classic apps have a listed end date of 2026-11-16, but the same page says classic-app changes are paused ([changelog](https://docs.slack.dev/changelog/2024-09-legacy-custom-bots-classic-apps-deprecation)). Steps from Apps retired 2024-09-26 with no direct migration ([changelog](https://docs.slack.dev/changelog/2023-08-workflow-steps-from-apps-step-back)).
- **Hello world.** Install the CLI, `slack login`, `slack create`, `slack run`; the app is created from the project's `manifest.json` ([Quickstart](https://docs.slack.dev/quickstart)). Bolt templates are offered for JavaScript and Python; whether the starter uses Socket Mode is (unverified).

### Telegram

- **Transport.** `getUpdates` long polling (outbound HTTPS, `timeout` parameter) or a webhook; mutually exclusive. Webhooks need HTTPS on port 443, 80, 88 or 8443 and can carry a `secret_token` header ([Bot API](https://core.telegram.org/bots/api)).
- **Auth and permissions.** One token from BotFather's `/newbot`, placed in the URL path; no token scopes are documented; in groups a bot's powers come from administrator rights granted in that chat ([Bot features](https://core.telegram.org/bots/features), [Bot API](https://core.telegram.org/bots/api)). Privacy mode is on by default: in groups a bot sees only commands addressed to it, replies to its messages and service messages, unless it is an admin. Turning it off requires re-adding the bot to the group; Bot API 10.5 (2026-11-22) added `setMySettings`, so it can now be set by API as well as through BotFather ([Bot API](https://core.telegram.org/bots/api), [Bot features](https://core.telegram.org/bots/features)). Install is a user starting a chat or adding the bot to a group, optionally through a deep link with a 64-character parameter ([Bot features](https://core.telegram.org/bots/features)).
- **Commands.** `setMyCommands` takes up to 100 commands with a scope (default, all private chats, all groups, all admins, one chat, one chat's admins, one member) and a language code; clients resolve the most specific list and show it on `/` and in the menu button ([Bot API](https://core.telegram.org/bots/api)). The list is only a hint: updates carry no scope, so the bot must validate ([Bot features](https://core.telegram.org/bots/features)). Commands arrive as message text with a `bot_command` entity; the API defines no typed arguments ([Bot API](https://core.telegram.org/bots/api)).
- **UI primitives.** Inline keyboards under a message; a callback button sends 1 to 64 bytes of `callback_data`, the client shows progress until `answerCallbackQuery`, and the bot normally edits the message in place. Inline mode (`@bot query` in any chat) returns up to 50 results ([Bot API](https://core.telegram.org/bots/api), [Bot features](https://core.telegram.org/bots/features)).
- **Delivery.** Updates have increasing `update_id`s and are kept until fetched, at most 24 hours. Calling `getUpdates` with an offset above an id confirms it, so ack and replay are one parameter. Webhooks are retried on non-2xx for an unspecified number of attempts ([Bot API](https://core.telegram.org/bots/api)).
- **Rate limits.** Published as guidance: about 1 message per second per chat, 20 per minute per group, 30 per second overall, then 429 ([Bots FAQ](https://core.telegram.org/bots/faq)); the error body can carry `retry_after` seconds ([Bot API](https://core.telegram.org/bots/api)). Rate-limit response headers are not documented (unverified).
- **Mini Apps.** A web page loading `telegram-web-app.js`, launched from buttons, links or menus. The server validates `initData` by computing HMAC-SHA256 over the sorted fields with a key derived from the bot token and the constant `WebAppData`, and checking `auth_date`; third parties can verify an Ed25519 signature instead ([Mini Apps](https://core.telegram.org/bots/webapps)).
- **Local Bot API server.** Open source; `--local` allows HTTP webhooks to local addresses and 2000 MB uploads. It still needs a Telegram `api_id` ([tdlib/telegram-bot-api](https://github.com/tdlib/telegram-bot-api)).
- **Hello world.** `/newbot` in BotFather, then loop on `getUpdates` and call `sendMessage` with the token; no portal or public URL ([Bot features](https://core.telegram.org/bots/features), [Bot API](https://core.telegram.org/bots/api)).

### Comparison

| | Discord | Slack | Telegram |
|---|---|---|---|
| Outbound-only transport | Gateway WebSocket | Socket Mode WebSocket | Long polling |
| Public-URL transport | Interactions endpoint (Ed25519) | Events API, interactivity (HMAC) | Webhook (secret header) |
| Permission model | Permission bitfield + intents | Granular OAuth scopes | Single token; chat admin rights; privacy mode default |
| Command declaration | HTTP registration, typed options | Manifest, free text | `setMyCommands`, scoped, free text |
| Interactive UI | Components, modals | Block Kit, modals, Home tab | Inline keyboards, inline mode |
| Ack deadline | 3 s, defer, 15 min token | 3 s, `response_url` 5 uses in 30 min | `answerCallbackQuery`, no hard deadline documented |
| Replay | Resume by session + seq, minutes | Retries only, no cursor | Offset cursor, 24 h |
| Rate-limit signalling | Bucket headers | Tiers + `Retry-After` | 429 + `retry_after` in body |
| Embedded apps | Iframe + SDK + proxy | None found (unverified); Home tab, modals | Mini Apps, `initData` HMAC |
| Steps to hello world | 11, tunnel in official guide | 4 CLI commands | 2 |

### Design lessons for Sideband

1. **Deliver interactions over the existing outbound stream.** All three platforms offer an outbound transport that carries everything. Discord's official tutorial needs a tunnel only because it uses the HTTP endpoint.
2. **Copy Telegram's cursor for replay.** A monotonic event id per bot, bounded retention, and "asking from id N confirms everything below N" maps directly onto SSE `Last-Event-ID` and one SQLite table. Discord's session resume lasts minutes and Slack has no cursor.
3. **Keep restricted message visibility as the default.** Telegram shipped privacy mode on by default; Discord retrofitted the message content intent and now sends empty fields. Sideband's `prefix=` filter plus mentions and replies is the right default, with full read as an explicit scope.
4. **Use one ack-then-defer pattern.** A short deadline, a "working" state, and an interaction token valid for a bounded time for edits and follow-ups (Discord 15 minutes, Slack 5 uses in 30 minutes).
5. **Declare commands with typed options and scopes.** Discord's typed options and autocomplete plus Telegram's per-chat and per-role lists, enforced server-side.
6. **Namespace commands per bot.** Slack's un-namespaced commands collide silently.
7. **Offer a manifest.** One validated file with scopes, commands and event subscriptions doubles as the admin consent screen and the model behind a bot-management UI.
8. **Send rate-limit headers from day one**, including a bucket id and `Retry-After`, so clients never hard-code limits.
9. **Start with a small UI set.** Buttons, a select and a modal with small opaque callback data cover most bots; Discord itself is moving from embeds to layout components.
10. **Authenticate embedded apps with a signed launch payload.** Telegram's `initData` HMAC avoids Discord's OAuth round trip and proxy.
11. **Let the bot token do everything the bot is allowed to do.** Discord's command-permission endpoint requiring a user Bearer token is a recurring trap.
12. **Avoid generations of bot types.** Slack carries RTM, legacy bots, classic apps, outgoing webhooks and two workflow-step models; version the one API instead. Bot voice is costly: Discord bots now must implement DAVE/MLS, so defer it or expose it only through the native QUIC client.

## Extension models in self-hosted chat platforms

State checked on 2026-11-29 against official docs, specs and first-party repositories. Statements are paraphrased from the linked page. "(unverified)" marks anything not confirmed from a primary source.

### Matrix

**Client-server bots.** A bot is an ordinary account that calls `/sync`. The response carries a `next_batch` token that the client passes back as `since`, and `timeout` turns the call into a long poll ([sync.yaml](https://raw.githubusercontent.com/matrix-org/matrix-spec/main/data/api/client-server/sync.yaml)). The cursor is opaque and held by the client, so a bot that was offline resumes where it stopped. No inbound reachability is needed.

**Application Services.** An appservice is declared in a registration file (`id`, `url`, `as_token`, `hs_token`, `sender_localpart`, `namespaces` of user, alias and room regexes with an `exclusive` flag, `rate_limited`). It cannot register over HTTP: the homeserver admin links the file into server config ([AS API v1.19](https://spec.matrix.org/latest/application-service-api/)). The homeserver pushes events with `PUT /_matrix/app/v1/transactions/{txnId}`. It must queue transactions, should back off exponentially on failure, and must not change the contents of a transaction on retry, so the txnId gives idempotent at-least-once delivery ([same](https://spec.matrix.org/latest/application-service-api/)). The appservice must be reachable from the homeserver.

**Widgets.** Widgets are still not in the spec. The Widget API v2 proposal was opened in 2018, is still open, and carries the `needs-implementation` label; in February 2026 it was moved back from "accepted" to "in review" ([MSC issue 3803](https://github.com/matrix-org/matrix-spec-proposals/issues/3803)). The reference SDK says the same in its README and implements the transport over `postMessage` between client and embedded page ([matrix-widget-api](https://github.com/matrix-org/matrix-widget-api), [transport source](https://github.com/matrix-org/matrix-widget-api/tree/HEAD/src/transport)). A widget requests capabilities before doing anything; sending or receiving room events is requested per event type and approved by the client, in a proposal open since 2020 ([MSC2762](https://github.com/matrix-org/matrix-spec-proposals/pull/2762)).

**Bot commands and buttons.** Neither is specified. MSC4332 (in-room bot commands, bots advertise a command list with typed arguments in room state, invocation is still sent as prefixed text) is open and needs an implementation; a maintainer points to MSC4391 as its simplified replacement, also open ([MSC4332](https://github.com/matrix-org/matrix-spec-proposals/pull/4332), [MSC4391](https://github.com/matrix-org/matrix-spec-proposals/pull/4391)). Bot buttons are an open 2024 proposal ([MSC4139](https://github.com/matrix-org/matrix-spec-proposals/pull/4139)). Reactions are in the spec as `m.annotation` ([client-server API](https://spec.matrix.org/latest/client-server-api/)).

**maubot.** A Python bot host. Plugins are `.mbp` archives uploaded in a web UI; a "client" is a bot account and an "instance" binds one plugin to one client, with a per-instance config editor ([maubot basic usage](https://docs.mau.fi/maubot/usage/basic.html)). The plugin manifest lists id, version, modules and main class; `dependencies` is documented as unused, and the docs describe no permission or sandbox concept ([plugin metadata](https://docs.mau.fi/maubot/dev/reference/plugin-metadata.html)). Maintained: v0.6.1 was released 2026-11-20 ([releases](https://github.com/maubot/maubot/releases)).

**Integration managers.** Element treats the integration manager as separate software not shipped with a homeserver, configured by three URLs (`integrations_ui_url`, `integrations_rest_url`, `integrations_widgets_urls`) and disabled by setting them to `null`; the documented example points at Element's hosted Scalar ([Element config](https://github.com/element-hq/element-web/blob/develop/docs/config.md)). Whether Scalar is still operated as a service is (unverified).

### Mattermost

**HTTP callbacks.** Custom slash commands are created under Integrations with a trigger word, request URL and method; the server calls the URL with a bearer token, replies are ephemeral by default or `in_channel`, and a `response_url` allows five more messages within 30 minutes. Autocomplete is a checkbox plus a static hint and description ([custom slash commands](https://docs.mattermost.com/developers/integrate/slash-commands/custom)). Outgoing webhooks POST on trigger words and are documented for public channels ([outgoing webhooks](https://docs.mattermost.com/developers/integrate/webhooks/outgoing)). Both need the integration to be reachable from the server. Incoming webhooks are a secret URL per channel accepting Slack-style JSON; username and icon overrides only apply if the admin enables them ([incoming webhooks](https://docs.mattermost.com/developers/integrate/webhooks/incoming)).

**Bot accounts.** Created by system admins or plugins only, authenticated with non-expiring tokens shown once, disabled by default when their owner is deactivated ([bot accounts](https://docs.mattermost.com/developers/integrate/reference/bot-accounts)). In v12, personal access tokens can no longer forge post identity; scripts doing that must move to a webhook or bot ([deprecated features](https://docs.mattermost.com/product-overview/deprecated-features.html)).

**Interactive messages and dialogs.** Buttons and menus POST JSON to an integration URL with a server-held `context` that users cannot see; the response may update the post or send ephemeral text. "Mattermost Blocks" is now the recommended format and the older attachment actions are translated at render time. Integration hosts on internal addresses must be allow-listed in `AllowedUntrustedInternalConnections` ([interactive messages](https://docs.mattermost.com/developers/integrate/plugins/interactive-messages)). Dialogs open by POSTing a `trigger_id` obtained from a command or button ([interactive dialogs](https://docs.mattermost.com/developers/integrate/plugins/interactive-dialogs)).

**Plugins.** A server plugin is a subprocess started from the bundle's executable and driven over RPC, with lifecycle hooks, event hooks and optional HTTP endpoints ([server plugins](https://docs.mattermost.com/developers/integrate/plugins/components/server)). The supervisor uses `hashicorp/go-plugin`, checksums the executable and pings it for health ([supervisor.go](https://github.com/mattermost/mattermost/blob/master/server/public/plugin/supervisor.go)). A webapp plugin is a JS bundle every client downloads and executes; it registers components through a registry and receives the client's full Redux store. The docs describe no sandbox ([webapp plugins](https://docs.mattermost.com/developers/integrate/plugins/components/webapp)). Plugins have no mobile component ([overview](https://docs.mattermost.com/developers/integrate/plugins/overview)).

**Admin controls.** Marketplace is on by default and points at a Mattermost-hosted URL; file upload is off by default; signature enforcement is off by default and disables uploads when on ([plugin settings](https://docs.mattermost.com/administration-guide/configure/plugins-configuration-settings.html)).

**Churn.** The Apps Framework was deprecated in v10 ([deprecated features](https://docs.mattermost.com/product-overview/deprecated-features.html)); the announcement said Apps would stop working in v11 ([forum announcement](https://forum.mattermost.com/t/transition-from-apps-framework-to-plugin-framework-in-mattermost-v10/19330)) and its repository is marked unmaintained ([mattermost-plugin-apps](https://github.com/mattermost/mattermost-plugin-apps)). That v11 shipped the removal is (unverified). Webapp plugins broke on a removed registry hook and a dropped shared dependency in v11 and on React 19 in v12; manual plugin deployment ended in v10.5 ([deprecated features](https://docs.mattermost.com/product-overview/deprecated-features.html)).

### Zulip

**Bot types.** Generic (full API user), incoming webhook (send only), outgoing webhook (generic plus HTTP POST on mention or DM). The docs tell admins to pick the most limited type ([bots overview](https://zulip.com/help/bots-overview)).

**Event queue.** `POST /register` returns `queue_id` and an initial `last_event_id`, filtered by `event_types` and `narrow`. The queue lives server-side for an idle timeout of 10 minutes by default, 7 days at most; after that it is garbage-collected and the client gets `BAD_EVENT_QUEUE_ID` and must re-register and reload state ([register-queue](https://zulip.com/api/register-queue)). `GET /events` long-polls; `last_event_id` acknowledges what was received, and ids increase but are not consecutive ([get-events](https://zulip.com/api/get-events)).

**Outgoing webhooks.** The server waits 10 seconds by default; the reply body is the bot's answer, or `response_not_required` ([outgoing webhooks](https://zulip.com/api/outgoing-webhooks)). Retry behaviour is (unverified).

**Bundled integrations.** Each incoming integration is Python inside the server repo (`zerver/webhooks/<name>/view.py`, fixtures, tests, `doc.md`), so the third party needs no Zulip-specific code ([incoming webhooks overview](https://zulip.readthedocs.io/en/latest/webhooks/incoming-webhooks-overview.html)). The site lists over 130 ([integrations](https://zulip.com/integrations/)).

**Bot framework.** `zulip_bots` handlers implement `handle_message` and `usage`; `zulip-run-bot` runs them as an API client, and the Flask Botserver runs the same code behind outgoing webhooks, which must be reachable from Zulip ([writing bots](https://zulip.com/api/writing-bots), [deploying bots](https://zulip.com/api/deploying-bots)). Bots get per-bot key-value storage in the server database, and cannot edit or intercept other users' messages ([interactive bots API](https://zulip.com/api/interactive-bots-api)).

**Embedded bots and UI.** In-server bots exist in code (`EmbeddedBotHandler`) but ship disabled (`EMBEDDED_BOTS_ENABLED = False`) and are absent from the docs read here ([bot_lib.py](https://github.com/zulip/zulip/blob/main/zerver/lib/bot_lib.py), [default_settings.py](https://github.com/zulip/zulip/blob/main/zproject/default_settings.py)). Slash commands are five built-ins with no documented registration for bots ([slash commands](https://zulip.readthedocs.io/en/latest/subsystems/slash-commands.html)). Polls and todo lists are built-in widgets; `zform` lets a bot send buttons whose click posts a reply message; the docs say there is no plugin model for widgets ([widgets](https://zulip.readthedocs.io/en/latest/subsystems/widgets.html)).

### Rocket.Chat

**Apps-Engine.** TypeScript apps register slash commands, HTTP endpoints, settings, scheduled jobs, event listeners and UIKit surfaces ([apps-engine README](https://github.com/RocketChat/Rocket.Chat/blob/develop/packages/apps-engine/README.md)). Slash commands are classes with `command`, i18n description and example, and `providesPreview`, registered in `extendConfiguration` ([slash commands](https://developer.rocket.chat/docs/slash-commands)). UIKit offers message, modal and contextual-bar surfaces built from blocks (section, actions, input, buttons, selects) ([UIKit overview](https://developer.rocket.chat/docs/apps-engine-user-interface.md)). Handler and trigger-id details are (unverified).

**Permissions.** `app.json` lists permissions; the admin sees them at install and accepts or cancels; undeclared calls fail. An app that declares none receives a broad default set (users, rooms, messages, networking, persistence) for backward compatibility ([permission system](https://developer.rocket.chat/docs/app-permission-system)).

**Runtime churn.** The app runtime has been replaced twice. A runtime that isolates each app in a Deno subprocess was written because vm2 had been discontinued over vulnerabilities ([Apps-engine PR 665](https://github.com/RocketChat/Rocket.Chat.Apps-engine/pull/665)) and shipped in 6.10 (July 2024) ([6.10.0](https://github.com/RocketChat/Rocket.Chat/releases/tag/6.10.0)). The default then flipped to a Node backend ([apps CHANGELOG, PR 41474](https://github.com/RocketChat/Rocket.Chat/blob/develop/packages/apps/CHANGELOG.md)), and 8.9.0 (October 2026) states the Deno runtime is removed and apps run on Node.js ([8.9.0](https://github.com/RocketChat/Rocket.Chat/releases/tag/8.9.0)). The current tree has a subprocess controller and liveness manager ([packages/apps](https://github.com/RocketChat/Rocket.Chat/tree/develop/packages/apps)); what isolates the Node subprocess is (unverified). The standalone Apps-Engine repo was archived in November 2025 and folded into the monorepo ([Rocket.Chat.Apps-engine](https://github.com/RocketChat/Rocket.Chat.Apps-engine)). Private app upload is restricted to paid plans and install-from-URL was removed in 7.0 ([deprecated features](https://docs.rocket.chat/docs/deprecated-and-phasing-out-features)).

**Webhook integrations with scripts.** Incoming and outgoing integrations accept an admin-written `Script` class (`process_incoming_request`, `prepare_outgoing_request`, `process_outgoing_response`) run in an isolated V8 VM; outgoing ones fire on events such as message sent or user joined and have configurable retry count and delay ([integrations](https://docs.rocket.chat/docs/integrations)). Scripts had their own churn: vm2 was dropped in 7.0, and 9.0 runs them in `isolated-vm` without Babel, so strict-mode rules apply on next save ([deprecated features](https://docs.rocket.chat/docs/deprecated-and-phasing-out-features)).

### Stoat (formerly Revolt)

Bots are created from user settings in the client and authenticate with `X-Bot-Token` ([authentication](https://developers.stoat.chat/developers/api/authentication)). A bot has an owner, a `public` flag (anyone may invite it) and `default_permissions` it asks for; it is added with `POST /bots/{id}/invite` to a server or group ([OpenAPI 0.16.5](https://stoat.chat/api/openapi.json)). Events arrive over an outbound WebSocket (`/events?version=1&format=json|msgpack`) with a ping every 10 to 30 seconds ([establishing a connection](https://developers.stoat.chat/developers/events/establishing)). The protocol page lists no resume or replay message and no command or interaction event ([events protocol](https://developers.stoat.chat/developers/events/protocol)). Interactivity is limited to embeds, masquerade (per-message name and avatar) and an `interactions` object that presets reactions and can restrict users to them; the bot's `interactions_url` field is described as reserved ([OpenAPI](https://stoat.chat/api/openapi.json)). Incoming webhooks exist, including a GitHub-specific endpoint ([OpenAPI](https://stoat.chat/api/openapi.json)). The only client plugin API belongs to the legacy Revite client, is called a proof of concept, and states that no sandbox or guarantees are provided ([legacy plugin API](https://developers.stoat.chat/developers/legacy-plugin-api)).

### Comparison

| | Matrix | Mattermost | Zulip | Rocket.Chat | Stoat |
|---|---|---|---|---|---|
| Out-of-process bot | Yes (`/sync`) | Yes (REST with bot token; event transport unverified) | Yes (event queue) | (unverified, bot API docs not read) | Yes (WebSocket) |
| HTTP callback (bot must be reachable) | Appservice transactions | Slash commands, outgoing webhooks, button actions, dialogs | Outgoing webhook bots | Outgoing integrations | None (field reserved) |
| In-server code | None in spec (maubot is a separate host) | Go subprocess over RPC | Embedded bots, off by default | Apps in a subprocess; webhook scripts in a V8 isolate | None |
| Client-side code | Widgets (embedded page over postMessage) | Webapp JS bundle, no documented sandbox | None | None (UIKit is declarative) | Legacy only, no sandbox |
| Consent model | Admin installs AS file; per-widget capability prompt | Admin-only install; no per-plugin permissions documented | Bot type chosen at creation | Manifest shown to admin at install | Requested permissions on invite |
| Commands | Unspecified (two open MSCs) | Admin form or plugin; static autocomplete hint | Built-ins only | Declared in app code | None |
| UI primitives | Reactions; buttons unspecified | Buttons, menus, dialogs, Blocks | Polls, todo, `zform` buttons | UIKit blocks, modals, side panel | Embeds, restricted reactions |
| Replay cursor | Client-held `since`; AS txn retry | (unverified, event API not read) | Server queue, 10 min to 7 days, then full reload | (unverified, event API not read) | None documented |
| Admin install | Edit server config | Marketplace or upload (off by default); optional signatures | Add bot in settings | Marketplace or zip, with permission prompt | Owner creates, invite link |
| Churn | Widgets unspecified since 2018 | Apps Framework deprecated in v10; webapp plugin breaks in v8, v11, v12 | Embedded bots off by default | App runtime vm2 to Deno (2024) to Node (2026) | Client plugin API legacy |

### Design lessons for Sideband

1. **Add a replay cursor to SSE first.** Copy Matrix: an opaque client-held token (`Last-Event-ID` fits SSE natively) rather than Zulip's server-held queue, which needs per-client state and garbage collection ([sync.yaml](https://raw.githubusercontent.com/matrix-org/matrix-spec/main/data/api/client-server/sync.yaml), [register-queue](https://zulip.com/api/register-queue)). Copy Zulip's explicit "cursor too old, resync" error so the retention window can stay small.
2. **Deliver commands and button clicks over the stream the bot already holds.** Mattermost's callback model forces every interactive bot to be reachable and needs an SSRF allow-list for internal hosts ([interactive messages](https://docs.mattermost.com/developers/integrate/plugins/interactive-messages)). A friend-group bot behind NAT should never need an inbound port.
3. **Make commands declared data, invoked as structured events.** Rocket.Chat and Mattermost declare name, description and argument hint; that is enough for autocomplete ([Rocket.Chat](https://developer.rocket.chat/docs/slash-commands), [Mattermost](https://docs.mattermost.com/developers/integrate/slash-commands/custom)). Matrix shows the cost of leaving it to convention: a proposal, then a replacement proposal, both open, and prefixed text in the meantime ([MSC4332](https://github.com/matrix-org/matrix-spec-proposals/pull/4332)).
4. **Keep interactive UI declarative and server-rendered.** UIKit blocks and Mattermost buttons give bots UI without shipping code to clients. Start with buttons, a select and one modal form; keep an opaque server-held `context` per action so the bot can verify clicks ([interactive messages](https://docs.mattermost.com/developers/integrate/plugins/interactive-messages)).
5. **Do not ship client-side plugins.** Mattermost bundles get the whole client store and break on each major's UI stack; Stoat's own docs disclaim any sandbox ([webapp plugins](https://docs.mattermost.com/developers/integrate/plugins/components/webapp), [deprecated features](https://docs.mattermost.com/product-overview/deprecated-features.html), [Stoat](https://developers.stoat.chat/developers/legacy-plugin-api)). If embedding is ever wanted, the Matrix shape (separate embedded page, postMessage, per-capability prompt) is the only capability-gated model here, and it is still unspecified after eight years ([issue 3803](https://github.com/matrix-org/matrix-spec-proposals/issues/3803)).
6. **Do not build an in-server sandbox.** Rocket.Chat replaced its app runtime twice in about two years and the first swap was forced by an abandoned dependency ([PR 665](https://github.com/RocketChat/Rocket.Chat.Apps-engine/pull/665), [8.9.0](https://github.com/RocketChat/Rocket.Chat/releases/tag/8.9.0)). If "in-server" is needed, copy Mattermost's shape minus the framework: a supervised child process speaking the existing bot API with a scoped token ([server plugins](https://docs.mattermost.com/developers/integrate/plugins/components/server)).
7. **No permissive default manifest.** Rocket.Chat's fallback grants broad access to apps that declare nothing ([permission system](https://developer.rocket.chat/docs/app-permission-system)). Sideband's scopes ∩ role permissions should default to empty, and the bot UI should show requested scopes at creation as Rocket.Chat and Stoat do ([OpenAPI](https://stoat.chat/api/openapi.json)).
8. **Tie bots to an owner and show tokens once.** Mattermost disables bots when the owner is deactivated and never re-displays a token ([bot accounts](https://docs.mattermost.com/developers/integrate/reference/bot-accounts)). Both are cheap and fit an audit-log model.
9. **Outgoing webhooks: bounded and idempotent.** Use a per-delivery id that never changes on retry, back off, and cap the wait as Zulip does at 10 seconds ([AS API](https://spec.matrix.org/latest/application-service-api/), [Zulip](https://zulip.com/api/outgoing-webhooks)). They are optional once item 2 exists.
10. **Offer a narrow bot tier.** Zulip's send-only incoming-webhook bot and "use the most limited type" guidance map directly onto scoped tokens; surface it as presets in the bot UI ([bots overview](https://zulip.com/help/bots-overview)).
11. **Do not bundle integrations into the binary.** Zulip's 130 in-repo integrations are a team-sized maintenance load ([overview](https://zulip.readthedocs.io/en/latest/webhooks/incoming-webhooks-overview.html)). Discord-compatible incoming webhooks already cover most senders; Stoat's single GitHub endpoint is the largest step worth considering ([OpenAPI](https://stoat.chat/api/openapi.json)).
12. **Avoid a second framework.** Mattermost built the Apps Framework beside plugins and deprecated it in v10 (2024) ([announcement](https://forum.mattermost.com/t/transition-from-apps-framework-to-plugin-framework-in-mattermost-v10/19330)). One bot API with commands, components and replay is a surface one maintainer can keep stable.

## Voice-first peers and sandboxed extension models

Researched 2026-11-29. Linked sources were read, GitHub files through their raw form. Claims not confirmed from a first-party source are marked "(unverified)". Paragraphs labelled "Analysis" are inference, not citation.

### Part A: voice-first peers

#### TeamSpeak 3 and TeamSpeak 6

**ServerQuery.** TeamSpeak 3 exposes a line-based admin protocol on TCP 10011. Its manual says a query client behaves like a real client but cannot send or receive voice ([ServerQuery manual shipped with the TS3 server, read from an unofficial mirror of the package](https://github.com/xiaofeiTM233/teamspeak3-server/blob/main/doc/serverquery/serverquery.html)).

- **Permissions.** Each command names the permission it needs: `servernotifyregister` needs `b_virtualserver_notify_register`, and `queryloginadd` needs `b_serverquery_login_create` and returns a generated password ([shipped command docs, same mirror](https://github.com/xiaofeiTM233/teamspeak3-server/tree/main/serverquerydocs)).
- **Events.** `servernotifyregister event={server|channel|textserver|textchannel|textprivate}` pushes events over the persistent connection ([same mirror](https://github.com/xiaofeiTM233/teamspeak3-server/blob/main/serverquerydocs/servernotifyregister.txt)).
- **Rate limit.** The default is 10 commands per 3 seconds per source, with an IP whitelist file for trusted hosts ([manual, same mirror](https://github.com/xiaofeiTM233/teamspeak3-server/blob/main/doc/serverquery/serverquery.html)).
- **WebQuery.** Server 3.12.0 added HTTP+JSON on port 10080 with API keys (`apikeyadd`) and a per-command scope table. That table marks `servernotifyregister`, `login`, `use` and the `ft*` commands `not_supported` ([3.12.0 announcement by TS.ChrisR](https://community.teamspeak.com/t/server-3-12-0-beta/2839)).

**TeamSpeak 6 server.** It is a beta ([teamspeak6-server README](https://github.com/teamspeak/teamspeak6-server/blob/main/README.md)). Its configuration reference lists only SSH (10022), HTTP (10080) and HTTPS (10443) query options, all off by default, with guest access governed by the Guest Server Query group ([CONFIG.md](https://github.com/teamspeak/teamspeak6-server/blob/main/CONFIG.md)). No raw/telnet option is listed. A forum reply says telnet is gone ([thread, poster's staff status not shown](https://community.teamspeak.com/t/trying-to-use-serverquery-for-a-bot-for-ts6/63889)) (unverified).

**Client plugins.** The TS3 Plugin SDK is native C at `PLUGIN_API_VERSION 26`. Plugins get PCM callbacks at four points (captured, per-client playback, post-process, mixed playback), custom 3D rolloff, hotkeys (`ts3plugin_initHotkeys`) and menus (`ts3plugin_initMenus`) ([plugin.c in the official SDK repo](https://github.com/teamspeak/ts3client-pluginsdk/blob/master/src/plugin.c)). They run unsandboxed in the client process.

- The TS3 Lua plugin and the myTeamSpeak add-on review flow could not be confirmed from a first-party page (unverified).
- TeamSpeak 6 client: no plugin SDK was found. The official support article on scripts, bots and addons returned HTTP 403 (unverified). A forum post says plugin support may come later ([thread, staff status not shown](https://community.teamspeak.com/t/plugin-support/55200)) (unverified).

**Music bots.** SinusBot's install guide has you install the real TeamSpeak 3 client, Xvfb, and copy its plugin into the client's `plugins/` folder ([SinusBot docs](https://sinusbot.github.io/docs/installation/linux/)). TS3AudioBot instead ships its own headless client implementation and needs ffmpeg and libopus ([TS3AudioBot README](https://github.com/Splamy/TS3AudioBot/blob/master/README.md)).

#### Mumble

**Plugins.** Since 1.4.0 a plugin is a shared library implementing a fixed set of C functions, so the compiler no longer has to match Mumble's ([plugin docs](https://github.com/mumble-voip/mumble/blob/master/docs/dev/plugins/README.md)). Two feature flags exist, positional data and audio. Audio plugins get `mumble_onAudioInput`, `mumble_onAudioSourceFetched` (per speaker) and `mumble_onAudioOutputAboutToPlay` (final mix) ([MumblePlugin.h](https://github.com/mumble-voip/mumble/blob/master/plugins/MumblePlugin.h)). Distribution is a `.mumble_plugin` zip with a `manifest.xml` listing one library per OS and architecture. The bundling doc says nothing about signing or trust ([Bundling.md](https://github.com/mumble-voip/mumble/blob/master/docs/dev/plugins/Bundling.md)).

**Server control.** Ice is the stable RPC. The scripting page still lists gRPC as unreleased but buildable ([scripting docs](https://www.mumble.info/documentation/mumble-server/scripting/)), but that page is stale: the gRPC code was removed in a PR merged 2022-03-16 because it never left experimental status and was unmaintained ([PR #5552](https://github.com/mumble-voip/mumble/pull/5552)).

**Bots.** Bots are ordinary protocol clients. The repo carries protocol documentation, written for 1.2.x and self-described as possibly outdated, which points to `Mumble.proto` as the source of truth ([protocol docs](https://github.com/mumble-voip/mumble/blob/master/docs/dev/network-protocol/README.md)). The `Authenticate` message has `client_type` with `0 = REGULAR, 1 = BOT` ([Mumble.proto](https://github.com/mumble-voip/mumble/blob/master/src/Mumble.proto)). Bots get no separate permission system: ACLs are per-channel rules over groups, inherited by default, with `@#token` access tokens ([ACL docs](https://www.mumble.info/documentation/administration/acl/)).

#### Discord voice for bots

A bot requests a voice session over the gateway, opens a voice WebSocket, then sends Opus in RTP over UDP. It must support `aead_xchacha20_poly1305_rtpsize`; the older xsalsa20 modes were cut off on 2024-11-18 ([voice connections docs](https://docs.discord.com/developers/topics/voice-connections)).

- **Receive.** The page now says the voice server sends every channel member's audio by default, and documents opcode 15 Media Sink Wants to turn off streams per SSRC. It gives no receive or decrypt walkthrough ([same page](https://docs.discord.com/developers/topics/voice-connections)).
- **DAVE.** Discord says it "will only support E2EE calls starting on March 1st, 2026" for DMs, group DMs, voice channels and Go Live. The page still phrases this past date as future. Clients advertise `max_dave_protocol_version` ([same page](https://docs.discord.com/developers/topics/voice-connections)). Keys come from an MLS group, and Opus frames are encrypted per sender. The SFU is outside the group and can only relay, drop, or inject silence ([DAVE whitepaper](https://daveprotocol.com/)). The whitepaper does not mention bots, so a bot is one more MLS member running the full protocol.
- **Recording consent.** Discord's developer policy returned HTTP 403, so its consent rules are (unverified).

#### What this means (Analysis)

- **Uses.** The sources show music playback (TS3AudioBot, SinusBot) and recording (Mumble's flags). Soundboards, TTS, transcription and bridging were not confirmed from a primary source (unverified).
- **Load on a forwarding server.** A send-only bot costs one inbound stream fanned out to N listeners, the same as a talking human. A receive-all bot adds one outbound copy of every active speaker. Discord's Media Sink Wants and Mumble's listener limits both bound that fan-out. At friend-group scale this is negligible; a listener in many channels at once is the case to cap.

| | TeamSpeak 3 / 6 | Mumble | Discord |
|---|---|---|---|
| Admin/text bot API | ServerQuery raw/SSH, WebQuery HTTP; TS6 lists SSH/HTTP/HTTPS only | Ice (stable); gRPC removed 2022 | Gateway + REST |
| Push events | `servernotifyregister`, not over HTTP | Ice callbacks (unverified) | Gateway |
| Voice for bots | None via query; needs a real or reimplemented client | Ordinary client, `client_type = BOT` | Supported; send documented, receive thinly |
| Bot permissions | Same permission system; query logins, scoped API keys | Same ACLs as users | Separate app permissions (unverified) |
| Recording signal | Not verified | `UserState.recording`, server `recording_allowed`, listener limits ([Mumble.proto](https://github.com/mumble-voip/mumble/blob/master/src/Mumble.proto)) | Policy not verified |
| E2EE impact | n/a | n/a | E2EE-only from 2026-03-01 per docs; bot must join MLS group |
| Client plugins | Native C, PCM hooks, unsandboxed; none found for TS6 | Native C, PCM hooks, unsandboxed, unsigned bundles | None official; mods breach ToS |

### Part B: sandboxed in-process extension models

#### Zed

Extensions are Git repos with an `extension.toml`. Procedural parts are Rust compiled to `wasm32-wasip2` against `zed_extension_api` ([developing extensions](https://zed.dev/docs/extensions/developing-extensions)). The host runs them in Wasmtime using the Component Model. WIT files generate guest and host bindings, and the host keeps one binding variant per extension API version ([Zed blog](https://zed.dev/blog/zed-decoded-extensions)).

- **Capabilities.** Three exist: `process:exec`, `download_file` (scoped by host and path) and `npm:install`. Users narrow them with `granted_extension_capabilities` ([capabilities docs](https://zed.dev/docs/extensions/capabilities)). The default grants are not stated there (unverified).
- **Distribution.** One PR per extension to `zed-industries/extensions`, adding a submodule and an `extensions.toml` entry. A maintainer reviews, and Zed's CI packages and publishes ([publishing guide](https://zed.dev/docs/extensions/publishing/publishing-guide)). Zed's own engineer concedes the registry repo does not scale ([Zed blog](https://zed.dev/blog/zed-decoded-extensions)).
- **Scope creep.** MCP-server, agent-server and slash-command extension types are already closed to new submissions ([prerequisites](https://zed.dev/docs/extensions/publishing/prerequisites)).

#### Extism and embedding a WASM runtime

Extism adds host functions, host-controlled HTTP, persistent variables, limiters and timers, and many host SDKs and PDKs ([Extism README](https://github.com/extism/extism/blob/main/README.md)). Its manifest caps `memory.max_pages`, and gates `allowed_hosts` (empty list blocks all, null allows all) and `allowed_paths` ([manifest docs](https://extism.org/docs/concepts/manifest/)). `timeout_ms` was not on the pages read (unverified).

**Wasmtime limits.**
- Fuel is deterministic but slower. Epoch interruption is wall-clock driven with about 10% overhead ([interrupting wasm](https://docs.wasmtime.dev/examples-interrupting-wasm.html)).
- `ResourceLimiter` caps memory and table growth and instance counts. It does not cover all host-side allocation and does not limit CPU ([ResourceLimiter](https://docs.rs/wasmtime/latest/wasmtime/trait.ResourceLimiter.html)).

**Size.** Wasmtime's docs measure the C API library at 19 MB in a default release build and 2.1 MB with no default features, which removes the compiler so only precompiled `.cwasm` loads ([minimal builds, measured 2024-12](https://docs.wasmtime.dev/examples-minimal.html)). The added size inside a Rust binary was not measured (unverified).

**Dependency count.** Own measurement on 2026-11-29, not a published figure: `cargo tree -e normal,build`, unique crates, target aarch64-apple-darwin, cargo 1.99.1, versions as cargo resolved them. The direct wasmtime rows resolved to 45.0.3, older than the 49.0.7 that Extism pulled in.

| Crate and features | Unique transitive crates |
|---|---|
| extism 1.41.0, default (pulls wasmtime 49.0.7 and wasmtime-wasi) | 251 |
| wasmtime 45.0.3, default | 144 |
| wasmtime 45.0.3, `runtime,component-model,cranelift` | 96 |
| wasmtime 45.0.3, `runtime,pulley`, no compiler: cannot load a third-party `.wasm` | 52 |
| rhai 1.27.0 | 25 |
| mlua 0.12.3, `lua54,vendored` (C build) | 23 |
| wasmi 2.0.4 | 15 |

**Alternatives.**
- Wasmi is a pure-Rust interpreter with fuel metering, a Wasmtime-like API and two external audits. Its README lists no component-model support, so the host hand-writes the ABI ([wasmi README](https://github.com/wasmi-labs/wasmi/blob/main/README.md)).
- wasm3 is a C interpreter of about 64 KB code with gas metering, in a declared minimal-maintenance phase ([wasm3 README](https://github.com/wasm3/wasm3/blob/main/README.md)).

#### Embedded scripting

- **mlua.** `Lua::new` loads only the safe standard-library subset. `set_memory_limit` caps bytes. `set_hook` and `set_interrupt` allow coarse execution limits. Read-only sandbox mode is Luau-only ([mlua docs](https://docs.rs/mlua/latest/mlua/struct.Lua.html)).
- **Rhai.** Scripts cannot read outside their own environment ([sandbox](https://rhai.rs/book/safety/sandbox.html)). CPU limits are opt-in through `set_max_operations`; the default is unlimited ([max operations](https://rhai.rs/book/safety/max-operations.html)). A total memory cap was not found (unverified).
- **Deno/V8.** Rocket.Chat is no longer an example. Its Deno app runtime was removed in a PR merged 2026-09-18 for 8.9.0, leaving a Node subprocess as the only runtime; the PR gives no rationale ([PR #41201](https://github.com/RocketChat/Rocket.Chat/pull/41201)). That Deno also ran as a subprocess, not embedded, is (unverified). Size and limits of embedding V8 in Rust were not researched (unverified).

#### Client-side plugin models

- **Obsidian.** Restricted Mode is on by default. Once off, plugins get Obsidian's own access, and Obsidian says it cannot reliably restrict them; it relies on automated scanning and review ([plugin security](https://obsidian.md/help/plugin-security)).
- **VS Code.** The extension host has the same permissions as VS Code. Protection is at the marketplace (malware scan, signing, block list) plus Workspace Trust ([extension runtime security](https://code.visualstudio.com/docs/configure/extensions/extension-runtime-security), [workspace trust](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust)).
- **Chrome MV3.** Extensions may run only code in their package ([MV3 overview](https://developer.chrome.com/docs/extensions/develop/migrate/what-is-mv3)). An update adding a warning-level permission disables the extension until the user accepts ([permission warnings](https://developer.chrome.com/docs/extensions/develop/concepts/permission-warnings)).
- **Figma.** Logic runs in a minimal JS sandbox without browser APIs, UI in an iframe that cannot reach the document, joined by message passing, with a manifest `networkAccess` list ([how plugins run](https://developers.figma.com/docs/plugins/how-plugins-run/)). In 2019 the first sandbox (Realms shim) had escape bugs, and Figma replaced it with QuickJS compiled to WebAssembly within 11 days ([Figma blog](https://www.figma.com/blog/an-update-on-plugin-security/)).
- **Discord client mods.** The ToS bars unauthorized software that modifies the service ([Discord terms](https://discord.com/terms)), and BetterDiscord's FAQ concedes it breaks the ToS ([BetterDiscord FAQ](https://docs.betterdiscord.app/users/getting-started/faq)). Vencord was not checked (unverified).

**Tauri v2.**
- Capabilities attach permissions to windows or webviews by label, and merge when several apply to one window. A `remote.urls` list can extend IPC to remote origins. On Linux and Android Tauri cannot tell an iframe from its parent window ([capabilities](https://v2.tauri.app/security/capabilities/)).
- The isolation pattern routes every IPC message through a sandboxed iframe that can validate it, then encrypts it with a per-launch key. It targets untrusted frontend dependencies ([isolation pattern](https://v2.tauri.app/concept/inter-process-communication/isolation/)).
- Analysis: neither is a plugin sandbox. A plugin would need its own webview label with a near-empty capability, and that isolation is weaker on Linux.

| | Isolation | Capability declaration | CPU / memory limits | Distribution and trust | Cost to a solo Rust project |
|---|---|---|---|---|---|
| Zed (Wasmtime components) | WASM sandbox | 3 host-enforced kinds, user-narrowable | Not documented | PR + maintainer review, CI builds | Very high: WIT versioning, registry, review |
| Extism | WASM (Wasmtime) | Manifest hosts, paths, memory | Memory pages; timers | None built in | 251 crates |
| Wasmtime direct | WASM | Host functions you write | Fuel, epochs, ResourceLimiter | None | 96-144 crates with a compiler |
| Wasmi | WASM interpreter | Host functions you write | Fuel | None | 15 crates, no components |
| mlua / Rhai | Language-level | Whatever you register | Memory limit + hook / op count | None | 23-25 crates, own API design |
| Obsidian, VS Code | None | None at runtime | None | Scan, signing, block list | Needs a registry team |
| Chrome MV3 | Browser process model | Manifest permissions, prompts | Service-worker lifecycle | Store review, no remote code | n/a |
| Figma | JS-in-WASM VM + iframe | `networkAccess` | Not documented | Review, org allowlists | High; one sandbox replaced already |
| Tauri v2 | Per-webview capabilities | Capability files | None | n/a | Low to adopt, weak as plugin boundary |

### Design lessons for Sideband

1. **Voice bots should be ordinary clients with a flag.** Copy Mumble's `client_type = BOT`. TeamSpeak's voice-less query API produced headless-client hacks. `ss-client-core` is already the right vehicle.
2. **Reuse the human permission model.** Mumble and TeamSpeak both put bots in the same ACL system. Add voice scopes to bot tokens (join, speak, listen) and no parallel system.
3. **Make "listen" a separate, visible grant.** Split speak from listen, show a server-driven indicator when a listening bot is present, and add a server switch like Mumble's `recording_allowed`.
4. **Bound receive fan-out.** Give bots an explicit subscription like Media Sink Wants, defaulting to nothing, and cap listeners per channel and per bot as Mumble does.
5. **Keep events on the transport you already have.** TeamSpeak's HTTP query cannot push events. Sideband's SSE and QUIC already can. Do not add a third surface: Mumble's gRPC rotted and was deleted.
6. **Plan E2EE with bots in mind.** DAVE turned every bot into a full MLS member. If Sideband ever adds E2EE voice, a bot is a key-holding participant and should be listed as one.
7. **Ship flood limits with an allowlist.** TeamSpeak's 10 commands per 3 seconds plus IP whitelist is a simple default for bot tokens.
8. **Honest read, server side: skip the in-server WASM runtime.** The cheapest credible option is Wasmi at 15 crates with a hand-written ABI. Wasmtime with a compiler costs 96-144 crates and Extism 251, against a project that refused tungstenite. The runtime is the small part: Zed also needed a versioned API, a registry and human review.
9. **If server-side logic is ever needed, keep it out of process.** A bot process gets OS-level isolation, crashes alone, and can be written in any language. Over the existing API plus voice-capable bot tokens, that covers music, recording and bridging at near-zero added dependency cost.
10. **Honest read, client side: do not ship plugins.** Obsidian and VS Code admit they cannot restrict plugins and rely on scanning and block lists a solo maintainer cannot run. Figma's first sandbox broke. Native audio hooks (TS3, Mumble) are unsandboxed code in the voice path.
11. **Keep the webview locked.** Tauri's capabilities and isolation pattern protect against a compromised frontend, not hosted third-party code. Offer themes or declarative settings instead of code.
