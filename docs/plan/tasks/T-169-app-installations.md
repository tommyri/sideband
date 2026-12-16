# T-169 — App definitions, ownership and credential lifecycle

Status: todo
Phase: 6
Priority: P0
Size: M
Depends on: T-080, T-090
Paths: `crates/ss-proto/`, `crates/ss-core/`, `crates/ss-server/`, `docs/security.md`

## Goal

Separate an app's declared needs, approved installation, optional posting
identity and replaceable worker credential. Extend T-080 and keep T-031 for
one-way posts. Covers the data and CLI parts of #86 and #87.

## Implementation

1. Define a bounded data-only manifest with author, operator, actions
   requested, read categories, destinations and limits. Reject executable content,
   duplicate IDs, unknown rights and invalid references. Import alone grants
   nothing.
2. Add an append-only migration and operator commands for create, inspect,
   transfer, rotate, pause, expire and revoke. Preserve bot user IDs, messages and
   token hashes. Carry forward existing effective powers only. Flag ambiguous
   ownership for review. Never infer the owner from the last token issuer.
3. Protect saves with a revision. Separate owner departure from rotation,
   require review for increased rights and invalidate stale credentials. Keep new
   worker access disabled until T-170 enforces its grants. Webhook-only and
   built-in uses create no synthetic member.

## Acceptance criteria

- [ ] Upgrade a populated server, reopen it twice and verify retained authors,
      revocations and unchanged effective access. No older installation gains
      history, media or a new destination.
- [ ] Two managers race a reduction and an expansion. The stale save fails. An
      issuer cannot grant beyond their authority. Owner removal suspends their
      credential until authorized reassignment and rotation.
- [ ] Only issuance returns plaintext. Audit ownership, grants, token changes
      and disablement without secrets. A manifest cannot launch a process or contact
      a host.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
