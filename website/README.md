# Website

The site for [sideband.social](https://sideband.social): the front page, the
user guide and the guides for people who run a server. Built with [Astro](https://astro.build) and
[Starlight](https://starlight.astro.build).

```sh
pnpm install
pnpm dev      # preview while you write
pnpm check    # build, then check every internal link
```

- `src/components/SiteFooter.astro` is the footer on every page, cabin light switch included.
- `src/content/docs/docs/index.mdx` is the page that lists every kind of docs.
- The user guide pages are made from `docs/user-guide.md` on every build. Edit that file.
  Every `## ` heading is a page, and `user-guide.mjs` has its address and description.
  Restart `pnpm dev` to see a change.
- The server guides are in `src/content/docs/docs/server/`. A new page also needs
  a line in `sidebar` in `astro.config.mjs`.
- In a code block, `@VERSION@` becomes the version in `crates/ss-server/Cargo.toml`,
  and `@FILE deploy/docker-compose.yml@` becomes that file. Don't copy either by hand.
- Run every command you add on a real server first.

## Hosting

The site is static files on Cloudflare Workers, set up in `wrangler.jsonc`. Merging
doesn't put it online. To do that, run `pnpm check`, then `npx wrangler deploy` with
access to the account that has the domain.

- `Banner.astro` says that the guides are for alpha.11. It goes away by itself when the
  version in `crates/ss-server/Cargo.toml` changes. Deploy again after every release,
  because commands and the download page have the version in them.
- `public/voice.webp` and `public/preview.jpg` (shown when someone shares a link) are
  pictures. Retake them when the app or the front page changes.
- `src/release.json` has the version, checksums and signatures on the download page.
  When a release is out, run `node release.mjs VERSION` before you deploy. It downloads
  the installers and checks them against `public/sideband.pub`, the public half of the
  key that signs the app's updates.
