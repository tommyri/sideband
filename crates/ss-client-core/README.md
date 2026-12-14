# ss-client-core

Headless, UI-independent connections and live server state. Hosts supply a
Tokio runtime, certificate `PinStore`, and optionally a session `Storage`.
`Client::connect` authenticates and applies Welcome before returning;
`connect_with_storage` also saves the session token (never a
`Credentials::Bot` token) and last server. Unknown or changed certificates
return an actionable error; only the host can approve.

For profile sign-in, supply local slots in primary-first order and device
choices to [`SelectionIndex`](src/profile/selection.rs). Resolve the choice
before connecting. If it yields a pending change, call `record_success`
with a fresh index after authentication and persist the returned choices.
Discard the pending change on cancellation or refusal. [`ProfileState`](src/profile/policy.rs)
tracks confirmed accounts and recovery grants. [`roster`](src/profile/roster.rs)
stages and merges membership edits. The host manages files, credential
access and running sessions.

Subscribe to `ClientEvent`, then read `client.state()`: events describe
applied changes, so on broadcast lag read the state again, and never hold a
read guard across await. `channel_tree()` gives stable order;
`permissions(channel)` returns server-resolved bits or None for older peers.

Typed commands return resources or errors; a timeout may mean the server
already acted. While reconnecting, only `SendMessage` waits (queue of 100) and
is replayed with its nonce; other commands fail. Resume follows
`02-protocol.md` §1.2 (backoff 2 to 24 s plus jitter, final errors stop it),
replaces the snapshot, rejoins voice and re-reads cached history. Drop closes
the connection; `close().await` also waits for the worker. `ClientSet` holds
one client per server.

`media::RenditionWriter` writes each rendition's GOPs; the viewer demux keeps a
pending group per track and rendition, and `Switcher` changes rendition with
no gap. With `screen-share`, `ScreenShareSession` drives `ss-video` capture,
both renditions and rate control, answers server reports and removes its
track when capture ends. Rendering stays outside this crate.

`load_older` fetches HTTPS history with the QUIC session's trust policy and
bearer, without redirects or proxies; a concurrent change returns
`StateChanged`. Caches keep 200 live messages per channel plus loaded pages;
lost visibility clears a channel's cache.

`VoiceSession` owns capture, processing, Opus, jitter buffers, mixing, and the
media bridge. Hosts pick PTT, VAD or open mic and get 500 ms stats and device
events; test sources need no hardware. `leave().await` releases everything.

May depend on `ss-core`, `ss-proto`, `ss-net`, `ss-audio`, `ss-input`, optional
`ss-video`, and Quinn stream handles. Must not depend on `ss-server`, `ss-cli`,
SQL, or windowing toolkits.
