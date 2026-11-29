# Profile sign-in

A profile lets a person join several Sideband servers from one installation.
Each community owns its membership records, usernames, roles, bans and
message history. A profile name is a local label. The person chooses their
username when they first join a server.

## Keys and trust

The desktop creates two independent 32-byte random secrets and stores them
in macOS Keychain or Windows Credential Manager. The app's local profile
file contains the profile name, an optional locally resized photo, a random credential-store lookup ID, confirmed
memberships, their trust settings and any pending public recovery grants.
The roots stay native. The backup screen displays the recovery words so the
person can save them separately.

For each server, the native client derives two Ed25519 signing seeds using
HMAC-SHA-256. For the membership seed, the HMAC key is the membership root
and the input is `Sideband/v1/membership\0` followed by the canonical server
address (host and QUIC port). The device seed uses the device root,
`Sideband/v1/device\0` and the same address. The
two resulting public keys are specific to that server. Using another hostname
or QUIC port selects a different membership. The server sees those public
keys and the username the user chose. It receives neither root.

## Enrollment and sign-in

1. Read the server's advertised capabilities and complete certificate
   verification. A client may offer the profile flow for `profileSignIn`.
2. On the verified QUIC connection, export 32 bytes of TLS keying material
   with label `EXPORTER-Sideband-profile-v1` and an empty context. The device
   signs the domain-separated login transcript containing the exporter and
   both public keys. The membership key signs the enrollment transcript
   authorizing that device key. The [transcript definitions](../../crates/ss-proto/src/profile.rs)
   give the exact byte order and prefixes.
3. Send `Hello.profile` with the device proof. For first enrollment include
   `register` with the chosen username, invite code where required, and
   membership signature. The server applies its ordinary registration and
   invite rules. It commits the user, membership, first device and session
   together. A rejected attempt leaves the invitation available.
4. On return, the server looks up the same membership and active device.
   It uses the existing user and issues a session without spending another
   invite. A captured device proof cannot be reused on another TLS connection.
   The usual saved-session and ban checks apply.

## Device removal

An operator can list the account's enrolled devices with
`ss-server user devices --username NAME list` and revoke one with
`ss-server user devices --username NAME revoke --id ID`. Supply
`--data-dir PATH` before `list` or `revoke` when using a custom data
directory. Revocation invalidates that device’s sessions and retains a record
of its revoked credential. The membership and its moderation history survive.

## Link an existing server account

After signing in, open **Link existing accounts** in profile settings. The
desktop checks the signed-in server's `profileAccountLinking` feature and
shows the username, hostname and highest role before asking for confirmation.
A server without this feature keeps its usual per-device login.

The authenticated `GET /api/v1/me/profile-link` returns only the caller's
member ID, username, role, session ID and current profile binding. The native
client sends its server-specific device public key in the
`X-Sideband-Profile-Device` header (unpadded base64url) so the server can
report whether this device is enrolled. The session ID is a non-secret
identifier distinct from the bearer credential.

On confirmation the native client rechecks the reviewed member and role. It
signs the [link transcript](../../crates/ss-core/src/profile_link.rs) with
both the server-specific membership key and the device key. The server
validates its current human session, member and signatures, then atomically
binds the keys and the current session to the existing user. Linking preserves
the account's password login, messages, roles and bans. Each selected account
commits independently. A retry after a lost reply or failed catalog write can
complete the same binding. Existing bearer tokens and passwords remain local
to the installation.

## Membership sync

A member can choose one or two sync servers. Each stores its own encrypted
copy of their profile. The membership root derives a separate ChaCha20-Poly1305
key for each server. Each copy is
a format byte, a random 96-bit nonce, and the ciphertext with its tag. The
server checks the bearer session, the `X-Sideband-Membership` key and that
the session's device is still enrolled and not revoked. It does this inside the
transaction that reads or writes the copy. A write must name the current
revision in `If-Match`, or use `If-None-Match: *` for the first copy. A
removed device can no longer read or replace the copy. The
[client code](../../crates/ss-client-core/src/profile_sync.rs) and
[server routes](../../crates/ss-server/src/http/profile_sync.rs) define the
format and checks.

The copy is the portable profile JSON. In addition to `memberships`, it
contains a `roster` that maps each canonical server address to a causal entry.
Each profile installation writes as its own actor, a SHA-256 hex digest of its
local credential-store ID. An entry holds:

- `clock`: the latest counter seen from each actor.
- `live`: the values no later write has superseded, keyed by actor. Each value
  is either a membership with the writer's recovery grant or `null` for a
  removal.

Writing an entry increments the writer's counter and replaces `live` with
that one value. Merging takes the higher counter per actor and drops any
value its writer has superseded. A server stays joined only while every live
value is a membership. If a removal is concurrent with a join, the removal
wins. A later join replaces the removal once the writer has seen it. Merging
is commutative and idempotent. A repeated, reordered or stale copy cannot
restore a membership after a newer write removes it. `memberships` lists the
current result for older readers. Readers ignore any membership without a
roster entry. Messages, roles, bans and sessions remain server-authoritative.
Audio, notification and other device preferences are never copied.

The desktop treats its local membership list as the source of its own edits.
Any difference from the roster is pending. Before each sync it writes
those edits to its roster in the local profile file. It then reads the copy,
merges both rosters and preferences, and writes the result conditionally. It
retries twice after a lost race and otherwise waits for the next poll. Then it
merges the acknowledged roster into the profile file. A membership edited
locally during the exchange keeps the local value and is pending again.
The file records a digest of the last acknowledged roster. Changes survive
an unreachable server, a refused session and a restart. They remain pending
until the server accepts a copy that includes them. A join or removal starts
a sync immediately. Otherwise the app checks every 15 seconds. If the
credential store refuses to sign a grant, joins stay pending and the app does
not ask again until the next local change.

A membership value includes the writer's recovery grant (see
[File-and-words recovery](#file-and-words-recovery)) when that device is
enrolled on the server. When another installation first receives a
membership, it saves a grant for that member and the membership's
certificate trust. On its first connection it sends `Hello.recover_profile`,
enrolls its own device as the same member and discards the grant. An
installation keeps only its own grants in its local history and never
uploads another device's grant. A removed computer can only hold grants it
has not used yet. The sync server's copy still holds the latest grant from
each enrolled writer, so revoke a lost computer on the sync server first.

A membership removed on another device also removes its saved server entry
and signs out its profile sessions. That cleanup is skipped while the community is connected, used by
another local profile or signed in with a password. Backups and pairing
transfers omit the roster. The receiving installation adds its memberships
as its own edits on the first sync. Concurrent removals then still win.

## Two sync servers and outages

The desktop exchanges its history with every chosen server on each poll. A
server counts as holding a change only after it returns a successful write, or
a read whose copy already contains everything this device holds. The desktop
then records a digest of its own roster for that server in
`profile-relay.json`. A server is current while that digest matches the local
roster and no local edit is waiting. The status shows "Saved on this device"
when no server is current, and "Synced to k of n servers" otherwise. Each
server's result is published as soon as that server finishes. A server that
was unreachable on the last poll is tried after the others, so its timeout
does not delay their acknowledgement. A server that
answers with a copy that cannot be opened loses its acknowledgement.

Every copy is opened with the key for the server it came from. A server cannot
forge an update, only withhold one or return an older copy. Because the roster
merge is idempotent and a removal wins, an older or replayed copy cannot remove
a newer join or bring back a removed membership or its grant. After pulling
from one server, the desktop makes one more pass over any server it reached
that no longer holds everything. A change that arrived through one server is
then delivered to the other in the same poll. A chosen server that has lost its
copy receives a fresh one.

The copy also carries `relays`, the shared list of sync servers:

- `revision`: a counter that each edit raises above every value it has seen.
- `writer`: the editing installation's actor.
- `servers`: one or two servers with their addresses and names.

The greatest `(revision, writer, servers)` wins on every device. An older
copy cannot bring back a replaced server, and two concurrent edits settle on
the same list everywhere. A device starts using a server from an adopted list
once it has signed in there with the profile. A choice saved before this
field existed has revision 0 and is not published until it is edited. Backups
and pairing transfers still carry only the first server. A paired device
learns the second one from its first sync. Older desktops reject a copy that
contains `relays` and keep their own, as they do for `roster`.

To replace a server, an authorized device must be signed in to the new server
with the profile. It does not contact the server being replaced. It reads any
copy the new server already holds, ranks its new list above that copy's list,
and writes a merged copy that names the new list. It then reads the copy back.
The switch completes only if the copy opens, names that list, contains the
new membership and holds every change this device holds. Until then the
choice file still names the old pair. A lost connection, a failed check or a
restart therefore leaves the old pair in use. Trying again merges whatever
the new server already holds. If another device changed the list
meanwhile, the switch is refused. The replaced server keeps its last copy
until its operator removes it. Other devices adopt the new list from any
current server.

## File-and-words recovery

A backup can be saved and opened offline. Version 1 contains the membership
root and a JSON body with the profile name, server addresses, local member IDs,
usernames, trust policies, and one recovery grant for each membership. The
enrolled device signs each grant over its server-specific membership key and
local member ID, using the recovery transcript defined in
[the protocol code](../../crates/ss-proto/src/profile.rs).

Version 2 also carries the profile’s chosen relay and its per-server preference
revisions, including releases. The desktop writes version 1 when both fields
are empty and accepts either version on restore. A version 1 backup opens
with its original memberships and no remembered choices. Pairing transfers
the same profile-scoped fields inside its encrypted delivery.

The desktop generates 128 random bits per file and displays them as 12 English
BIP39 words with a transcription checksum. This entropy is the AES-128-GCM
key. The file begins with the ASCII bytes `Sideband backup`, a zero byte and
a one-byte version (1 or 2), followed by a random 12-byte nonce and ciphertext with a
16-byte authentication tag. The header is AEAD associated data. A final
SHA-256 digest over the preceding bytes helps identify damaged downloads
before asking the person to reenter the words. AES-GCM authenticates the
contents even if someone replaces that digest. The decoder caps files at 8 MiB.
Every export creates fresh words. An earlier copy still needs its own words.

A successful restore installs the membership root together with a newly
generated device root in the destination OS credential store. It publishes
the profile descriptor, server list, and trust policies atomically on a fresh
installation. The source device secret, passwords and session tokens are
excluded. The relay plays no part in opening this file.

On the first trusted connection to each community, the new device sends
`Hello.recover_profile` (tag 12) with a connection-bound device proof, a
membership signature over its fresh device key, the saved member ID, and
the grant from the source device. The server checks the membership still
maps to that member, enforces current bans, and checks its source-device
enrollment and revocation records. A revoked target key is always refused.
A valid recovery adds a device to the existing local account in the same
transaction as issuing its session. A server reset or a missing membership
cannot register a new account through this operation.

After successful enrollment the new device signs in independently of the
source. Revoking the source before enrollment prevents the old grant from
adding a device. If a restored computer makes another backup while the
server is offline, it preserves the outstanding grant. After enrollment,
new backups carry a grant from the replacement device.
