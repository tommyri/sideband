# Third-party material

Sideband's source license does not replace the licenses of its dependencies
or separately attributed assets.

## Checked-in speech fixture

`crates/ss-audio/tests/fixtures/vad/speech-keyboard.wav` contains a modified excerpt
from VOiCES (SRI International and Lab41 / In-Q-Tel), licensed under **CC BY 4.0**.
The [fixture README](crates/ss-audio/tests/fixtures/vad/README.md) records the source,
license link, modifications, checksums and reproduction procedure. Keep that
attribution when redistributing the fixture. Other test recordings are not bundled.

## Bundled interface font

The desktop app ships Inter 4.1 (`InterVariable.woff2` and `InterVariable-Italic.woff2`
from the [rsms/inter v4.1 release](https://github.com/rsms/inter/releases/tag/v4.1)),
copyright The Inter Project Authors and licensed under the **SIL Open Font License 1.1**.
The files are unmodified copies of `docs/font-files/` at tag `v4.1`
(commit `e3a3d4c57d5ecc01453a575621882a384c1995a3`). The release publishes no checksums or
signatures, so their git blob hashes were matched against that tag's tree. SHA-256:

- `InterVariable.woff2`: `693b77d4f32ee9b8bfc995589b5fad5e99adf2832738661f5402f9978429a8e3`
- `InterVariable-Italic.woff2`: `e564f652916db6c139570fefb9524a77c4d48f30c92928de9db19b6b5c7a262a`

The license text (`LICENSE.txt` at the same tag) sits beside them in
`apps/desktop/src/assets/fonts/OFL.txt`. Keep it with the fonts when redistributing them.

## Dependencies and native libraries

Rust and frontend versions are pinned in `Cargo.lock`, `fuzz/Cargo.lock` and
`apps/desktop/pnpm-lock.yaml`. They include third-party audio/codecs, cryptography,
GUI and operating-system integrations. Their original license texts and notices
remain applicable. `deny.toml` records Rust dependency policy and scoped exceptions;
its allow-list is not a complete binary-distribution notice bundle.

Before publishing binary releases, collect the license texts/notices for the exact
resolved Rust, npm and bundled native dependencies and enabled features. Include
applicable source-offer/source-availability obligations and assess codec/model
redistribution terms. The production distribution and licensing acceptance tasks
(T-057/T-067) remain open; publishing this source does not mark them complete.
