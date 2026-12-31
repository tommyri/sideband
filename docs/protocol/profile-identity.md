# Profile sign-in

A profile lets a person join several Sideband servers from one installation.
Each community owns its membership records, usernames, roles, bans and
message history. A profile name is a local label. The person chooses their
username when they first join a server.

## Keys and trust

The desktop creates two independent 32-byte random secrets and stores them
in macOS Keychain, Windows Credential Manager or the Linux desktop's
Secret Service keyring. The app's local profile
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
   `registrationMode` determines whether a new profile needs an invitation.
   Open accepts an address alone and ignores ordinary invitation codes.
   `serverPasswordRequired` is separately controlled by the administrator
   and defaults to false on Open servers.
2. On the verified QUIC connection, export 32 bytes of TLS keying material
   with label `EXPORTER-Sideband-profile-v1` and an empty context. The device
   signs the domain-separated login transcript containing the exporter and
   both public keys. The membership key signs the enrollment transcript
   authorizing that device key. The [transcript definitions](../../crates/ss-proto/src/profile.rs)
   give the exact byte order and prefixes.
3. Send `Hello.profile` with the device proof. For first enrollment include
   `register` with the chosen username, invite code where required, and
   membership signature. A protected server asks for the shared password
   in a [second exchange](../plan/02-protocol.md#11-session-tokens) on the
   same verified connection. This also applies to recovery, returning devices
   and session resume. An unprotected connection never needs a password
   lookup or submission. The server applies the current registration policy
   and commits the user, membership, first device and session together.
   A rejected attempt leaves the invitation available.
4. On return, the server looks up the same membership and active device.
   It uses the existing user and issues a session without spending another
   invite. A captured device proof cannot be reused on another TLS connection.
   The usual saved-session and ban checks apply.

A remembered password belongs to this profile and server on this device.
Profile transfers, backups and relay copies exclude it. On protected
servers a saved bearer alone cannot perform profile sync or device removal.
These requests use the grant from the active matching membership. While
disconnected, sync requires sign-in and pending removals stay queued.

## Device removal

A member removes a lost computer from a device that is still enrolled. Each
server applies the removal on its own, so the desktop sends it to every
server of the membership. Servers advertise the `profileDevices` feature in
`Welcome`.

- `GET /api/v1/me/profile-devices` lists the active devices on the profile
  session's own membership. Each entry has its server-specific public key, the
  recorded client name, the enrollment time and whether it is the requesting
  device.
- `POST /api/v1/me/profile-devices/remove` with `{"key": [...]}` removes one
  device by its public key and returns `grantGeneration`. The server ends the
  device's sessions and closes their live connections immediately. A key the
  membership never enrolled, including another member's, still cancels
  outstanding grants, because a lost computer may have read grants for a
  server it never reached. The server records nothing for such a key and
  answers the same way, so the request reveals nothing about other members.
  `{"key": null}` only cancels outstanding grants. The current device can't
  remove itself. Repeating the removal of a revoked key changes nothing, so a
  client can retry after a lost reply.

Only a profile session whose device is enrolled and not revoked may call
these routes. Bot tokens and disabled or banned accounts get `401`. Every enrolled device of a
membership is equally trusted, so any of them can remove any other.

An administrator can list another member's active devices and remove one with
[`RemoveMemberDevice`](../plan/02-protocol.md), except the only one: that would
cancel every recovery grant and lock the account for good. The list has the
times a device was added and last used. The server has no name for it.

An operator can list the account's enrolled devices with
`ss-server user devices --username NAME list` and revoke one with
`ss-server user devices --username NAME revoke --id ID`. Supply
`--data-dir PATH` before `list` or `revoke` when using a custom data
directory. Live connections close within the 30-second session sweep.

Every kind of revocation invalidates that device's sessions and keeps a
record of its revoked credential, so that key can never enroll again. The
removal also advances the membership's
[grant generation](#recovery-grant-generations). The membership and its
moderation history survive.

A removed computer keeps whatever it already downloaded: cached messages and
files, and its copy of the profile, including the membership root. With the
membership root it can sign for new device keys. It can't enroll any of them
on a server that has applied the removal, because every grant it holds is
cancelled there. Until a server applies the removal, the computer keeps
working on that server. The same membership root also derives the sync-copy
key, so removal from future encrypted updates relies on the sync server
refusing the removed device. Remove a lost computer on the sync server first.

## Accounts without a profile

Password login and registration were removed, together with the feature that
linked a password account to a profile. `Hello.login` (tag 7) and
`Hello.register` (tag 8) are reserved, `GET` and `PUT /api/v1/me/profile-link`
no longer exist, and servers no longer advertise `profileAccountLinking`.

An account that only ever had a password, or whose owner lost every device
and backup, cannot sign in. The operator removes it with
[`ss-server user delete`](../self-hosting.md#delete-an-account) and the
person joins again with a new profile. The removal ends the account's
sessions and frees its username and membership key. Its messages stay.

## Profile photo sharing

A photo without a revision is private. Revision zero records that the
one-time sharing question has been shown. Neither state authorizes publication.
Only an explicit save to share or remove a photo writes a positive revision,
the later of the device's current Unix time in milliseconds and the previous
local revision plus one. Recovery files, linking and encrypted sync copies
carry the image and decision together. A removal keeps the revision with no
image. A newer shared revision wins during sync. A private dismissal only
travels between copies of the same private image.

On save and when connecting, the desktop checks the authenticated membership,
profile slot and most recent server revision. A dedicated upload stages a
sanitized JPEG. Only the owning account can publish it with `UpdateProfile`.
A new version and the corresponding avatar reference commit together. A
server rejects older or equal versions, including a stale device trying to
undo a removal. Downloads require a member session and use the current
attachment ID. The UI discards responses for superseded images and sessions.

Servers see the published picture and its revision. Reusing the same photo
can let people recognize a profile across communities even when its usernames
and public keys differ. An offline server keeps its last published image until
the next successful update.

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

`names` holds the member’s own name for each server, keyed and merged like the
per-server preferences: each installation writes under its own actor with a
counter, and a clear is written as an empty value. When concurrent writes
remain, every reader shows the same result: a name wins over a clear, and
among names the highest actor wins. Names are private to the profile. Servers
never see them, and invitations use the server’s own name. A saved server that
belongs to no local profile keeps its name on that computer only. Older
readers reject a copy that contains `names` and keep their own copy.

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
uploads another device's grant.

The sync server's copy holds the latest grant from each enrolled writer, so
a computer that read the copy before its removal may have kept another
device's grant. A device removal cancels all of those grants on the server
that applies it (see [Recovery grant generations](#recovery-grant-generations)):

- An enrolled device learns the new generation from `Welcome` on its next
  sign-in. It then writes the membership again, carrying a grant at that
  generation.
- An installation that hasn't enrolled yet replaces its pending grant with
  the newer one from the copy, so a computer that was offline during the
  removal can still join.
- The desktop records the generation of the grant the copy offered in its
  last acknowledged history. That way it can tell a cancelled grant from a
  current one without keeping other devices' grants.

The new grant reaches anyone who can still read the copy. Remove the lost
computer on the sync server first. Until then it can read re-issued grants,
just as it can read the rest of the copy.

A membership removed on another device also removes its saved server entry
and signs out its profile sessions. That cleanup is skipped while the community is connected, used by
another local profile or still holding a saved session. Backups and pairing
transfers omit the roster. The receiving installation adds its memberships
as its own edits on the first sync. Concurrent removals then still win.

### Device list

The copy's `devices` object lists each installation under its actor.
Readers treat a missing `devices` as an empty list. Each entry has:

- `revision`: the writer's own counter.
- `name`: the computer's name (at most 64 characters).
- `platform`: `macOS`, `Windows` or `Linux`.
- `keys`: the writer's unpadded base64url Ed25519 device public key for
  each canonical server address.
- `removed`: Unix milliseconds, once another device removes it.

Only the installation itself writes its entry, raising `revision` each time.
Any device may set `removed`. Merging keeps the higher revision, breaking
ties by content, and keeps the earliest `removed` from either side. No later
write clears it, so a late or replayed copy and a restored backup can't list
a removed computer again. Backups and pairing transfers omit the list. Names
and platforms never reach the servers.

A device reads its root only to add a key for a server its entry lacks.
When removing a computer, the desktop copies that entry's keys into a local
queue for every server of the profile. It never sends a key that another
listed computer also claims. A server where the key is unknown only gets its
outstanding grants cancelled, and a key it still lists appears as an
Unrecognized device. The queue survives restarts and is retried before every
sync pass, reaching the chosen sync server first, with the live connection or
the saved profile session for each server. A server without either waits
until the member opens it. A removal reported by the server also
raises this device's known grant generation, so it re-signs its grant on the
next sync. While its own removal still waits for the sync server, the device
re-signs nothing, because the removed computer can still read the copy.

### Stats

Members can keep [stats about their own time](../plan/notes/usage-stats.md) on their
sync servers, encrypted. They are stored next to the profile copy and never
inside it.

A part is one computer's month of records and of
[text counts from servers](../plan/notes/usage-stats.md#from-each-server), and
only that computer adds to it. The latest answer from a server counts, whichever
computer asked.
The plaintext is the computer's actor, the month and the records, compressed.
A part is a format byte, a random 96-bit nonce, and ChaCha20-Poly1305
ciphertext with its tag. The ciphertext holds a 32-bit length, the compressed
part and zeros up to a step of 4 KiB. The membership root derives one key for
the contents and one for the names, for each server and for this purpose only.
The name is an HMAC of the actor and the month, and is also the associated
data, so a server cannot swap two parts. It sees how many parts there are,
their rough size and when they change.

`GET /api/v1/profile-sync/stats` lists the names and ETags. `GET`, `PUT` and
`DELETE` on `/api/v1/profile-sync/stats/{part}` have the same checks as the
copy and the same `If-Match` and `If-None-Match` rules. A part is 4 to 512 KiB
and each member has 8 MiB. A part can only be written while the member has a
copy there, and deleting the copy deletes the parts in the same transaction.

The desktop exchanges parts after the profile copy, at most every ten minutes
for each server. It downloads what is new and uploads what the server lacks,
also parts from the member's other computers. The higher revision of a part
wins. A computer that has lost records of its own takes them back from the
server.

**Delete my stats** sets `statsCleared` in the profile copy, in Unix
milliseconds. The latest mark wins, and one more than a day in the future is
dropped. Every computer deletes records that began before it, before it
exchanges parts, and removes or replaces old parts on each server. A computer
or server that was offline therefore can't bring them back. Text from before the
mark is not asked for again.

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
meanwhile, the switch is refused. The replaced server keeps its last copy.
Other devices adopt the new list from any current server.

### Removing a destination and deleting a copy

Removing one destination publishes a higher ranked one-server set through
the retained server. The client first stages pending edits and requires
a signed-in membership on that server. It merges and conditionally writes
the update, reads it back, checks coverage and rechecks the local profile and
selection before committing. A stale relay cannot win over the newer set.
A device using an older selection learns the removal through the retained
server. Until then it may still upload to the old one.

Stopping the final destination is a local choice. An explicit empty choice
overrides the paired server across restarts. The per-profile file atomically
stores both the active list and previously selected servers whose copies may
remain. An offline stop leaves local edits, memberships and grants in place.
It does not ask another device to stop or send an erasure request.

For explicit deletion the desktop checks the selected slot and active
membership, reads and authenticates the removed server’s encrypted copy,
then asks for confirmation. It checks the current revision again before
sending `DELETE /api/v1/profile-sync/copy` with the exact reviewed
`If-Match` ETag. The server derives the row from the authenticated session,
checks that the service is enabled and the profile device is still authorized
inside the transaction, and rejects an absent precondition (428) or changed
or absent copy (412). Only a committed deletion (204) or an authenticated
empty read confirms absence. The desktop never queues or retries deletion.
A lost response requires another review. This operation covers only the
live profile copy on that server and the [stats](#stats) kept next to it.
Backups and later uploads are unaffected.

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

Version 3 adds the member’s server names. The desktop writes it only when the
profile has named or cleared a server, so older builds report a different
backup format instead of a damaged file.

Version 4 adds the member’s stats, one compressed part for each computer and
month, and the time they were last deleted. The desktop writes it when there
is either. Months are added newest first up to 8 MiB, so very old ones can be
left out. A restored installation is a new computer and keeps them as another
computer's parts. Pairing transfers omit the parts, which arrive from the sync
server. Every current build accepts versions 1 to 4.

The desktop generates 128 random bits per file and displays them as 12 English
BIP39 words with a transcription checksum. This entropy is the AES-128-GCM
key. The file begins with the ASCII bytes `Sideband backup`, a zero byte and
a one-byte version (1 to 4), followed by a random 12-byte nonce and ciphertext with a
16-byte authentication tag. The header is AEAD associated data. A final
SHA-256 digest over the preceding bytes helps identify damaged downloads
before asking the person to reenter the words. AES-GCM authenticates the
contents even if someone replaces that digest. The decoder caps files at 16 MiB.
Every export creates fresh words. An earlier copy still needs its own words.

A successful restore installs the membership root together with a newly
generated device root in the destination OS credential store. It publishes
the profile descriptor, server list, and trust policies atomically on a fresh
installation. The source device secret and session tokens are excluded. The relay plays no part in opening this file.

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

### Recovery grant generations

Each server keeps a grant generation for every membership. It starts at 0,
and each newly revoked device advances it by one. `RecoveryGrant.generation`
names the generation the source signed at:

- At generation 0, the source signs the original transcript,
  `Sideband/v1/backup-recovery\0`, the membership key and the member ID.
  Grants made before generations existed are therefore unchanged.
- At any later generation, the source signs
  `Sideband/v1/recovery-grant\0`, the membership key, the member ID and the
  generation as 8 big-endian bytes.

The server accepts a grant only when its source device is active and the
grant's generation equals the membership's current one.

On every profile session, `Welcome.profile_grant_generation` reports the
current generation. The desktop signs grants for backups, pairing transfers
and the sync copy at the latest value it has seen for that server.

After a device removal, every earlier backup and transfer is cancelled on
that server. That includes backups made by computers that are still linked.
A computer that is already enrolled keeps signing in. Save a new backup from
a linked computer once the removal has reached every server.
