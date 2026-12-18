# T-207 — Resume an invitation after installing Sideband

Status: todo
Phase: 3
Priority: P1
Size: M
Depends on: T-075, T-203
Paths: `apps/desktop/`, `docs/desktop-releases.md`, `docs/alpha-test-checklist.md`, separate `sideband-website` repository

## Goal

Someone without the app can get the right desktop build and return to the
same invitation. Keep the guest in control of downloading, launching and
joining. No registration or hosted invitation database is required.

## Work

1. Agree on the handoff with the website's guest downloads work (W-004),
   the deployment plan (W-007) and a reviewed desktop build matching the
   server revision. Keep release selection in the website repository.
2. Review the installed, download, return, phone, unsupported, cancelled
   and expired states in the relevant FigCraft workspaces. Provide a clear
   way back to the original invitation and a manual paste option.
3. Reuse [desktop link handling](T-203-invitation-links.md). Keep the
   invitation out of download URLs, analytics, referrers, persistent web
   storage, installer arguments and release metadata. Require explicit
   user action to reopen the link. Never infer install success from a timer.

## Acceptance criteria

- [ ] On clean Windows and macOS machines, install the matching build, return
      to the invitation and reach the same destination without retyping.
      Cancelling, closing the tab or denying the launch has a documented retry.
- [ ] A phone, missing or withdrawn build and unsupported processor cannot
      lead to a misleading download. An expired invite directs the guest to
      the host. The app still checks trust and confirms membership.
- [ ] Use disposable invitations to check network requests, server logs
      and browser storage for leaks. Link previews cannot consume a use.
      Record time to installation separately from time to first message.
