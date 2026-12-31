# Website

The site for [sideband.social](https://sideband.social): the front page and the
guides for people who run a server. Built with [Astro](https://astro.build) and
[Starlight](https://starlight.astro.build).

```sh
pnpm install
pnpm dev      # preview while you write
pnpm check    # build, then check every internal link
```

- `src/content/docs/docs/index.mdx` is the page that lists every kind of docs.
- The server guides are in `src/content/docs/docs/server/`. A new page also needs
  a line in `sidebar` in `astro.config.mjs`.
- In a code block, `@VERSION@` becomes the version in `crates/ss-server/Cargo.toml`,
  and `@FILE deploy/docker-compose.yml@` becomes that file. Don't copy either by hand.
- Run every command you add on a real server first.
