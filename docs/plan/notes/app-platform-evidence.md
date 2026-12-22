# Apps anyone can build · Evidence

Research date: 22 December 2026. Input to
[the direction](app-platform-direction.md). Recommendation only, no task or
status change.

Four passes read official docs, first-party repositories, specs and
engineering blogs. Links sit next to each claim. "(unverified)" marks what
could not be confirmed, and "Analysis" marks inference. Many pages were read
through a summarizing tool, so check the wording before quoting one.

We rechecked these against the original page or source: Reddit's 0.11, 0.12
and 0.13 release notes, Figma's lost clicks, Stripe's input lag, Rune, Board
Game Arena, Obsidian's queue, Raycast's rebuild, Remote Compose's frame
limits, the WebKit bug, Discourse's poll rules, Tauri's CSP handling,
SharePlay seats, Live Activities on Mac, Stripe's clock, Rive's reduced motion,
Vercel's agent tests, Pixelary's font and Shopify's last React version.

Part 3's isolation questions were later tested in
[a packaged build](app-platform-direction.md#prove-these-first). Those results
replace the local harness figures.

The parts were written separately and overlap a little. The proposed names,
limits and models are options. The direction note takes precedence.

## Part 1 · Interfaces drawn by the host

Read 2026-12-22. Official docs, first-party repos, first-party blogs and first-party forums only. "(unverified)" = not confirmed at source. "Analysis:" = my reasoning. Snippets are my own sketches. Component counts are mine, from the linked lists. Many pages were read through a summarising fetch tool; Reddit, A2UI, MCP Apps and Adaptive Cards renderer text was read raw.

### 1. Reddit Devvit: the counter-example

**Reddit had our model, then removed it.** Blocks was a host-rendered set meant to let anyone build simple apps that follow Reddit's design system ([overview](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/blocks/overview.mdx)).

```tsx
render: () => <vstack gap="small"><text>Votes: {n}</text><button onPress={add}>Vote</button></vstack>
```

- **Set:** a root, three stacks, text, button, spacer, image, icon. No input, table, chart or drawing element (same page).
- **Execution:** the first render ran on the server. App code was then downloaded and re-rendered on the client, jumping back to the server for any API call ([rendering](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/rendering_apps.md)). Developers objected that this exposed their code ([0.11.3](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/changelog.md)).
- **Fallback:** authors supplied text for surfaces that could not render the post ([text fallback](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/text_fallback.md)).

| Date | Change |
| --- | --- |
| 2024-11-18 | Experimental web views added, for web APIs, animations and gestures Blocks lacked ([0.11.3](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/changelog.md)) |
| 2025-08-13 | Devvit Web becomes the preferred way to build interactive posts ([0.12.0](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.12/changelog.md)) |
| 2026-03-03 | Docs warn that `addCustomPostType` stops working after June 30 ([commit](https://github.com/reddit/devvit-docs/commit/2c4bb8cb)) |
| 2026-05-26 | 0.13.0 drops Blocks UI from the SDK and announces its removal from web, iOS and Android clients on 2026-06-30 ([0.13.0](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.13/changelog.md)) |
| 2026-10-19 | 0.15.0 calls the `blocks` config key and `@devvit/public-api` "supported but deprecated" ([changelog](https://github.com/reddit/devvit-docs/blob/main/docs/changelog.md)) |

The last row is easy to misread. What survives is the legacy handler entry point (menu actions, triggers, forms), not Blocks UI.

**Stated reasons:**
- Familiar frameworks (React, Three.js, Phaser), a clear client/server split, and better results from AI coding tools ([0.12.0](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.12/changelog.md)).
- A roadmap principle of leaning into open web technology ([roadmap](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/devvit_web/future_roadmap.mdx)).
- Reddit's own comparison gave Blocks the design system and feed performance, and web views the multimedia and gestures ([comparison](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/interactive_posts.md)).
- The dedicated announcement ("Devvit Web and the future of Devvit") is on reddit.com, which refuses this tool. Its reasoning is (unverified).

**Developers strained first.** One studio found custom fonts and animation hard, but liked not handling device quirks ([Riddonkulous](https://github.com/reddit/devvit-docs/blob/main/blog/2025-06-17-riddonkulous/index.md)). Pixelary's author built a text-to-pixel-font converter because no custom typeface was allowed ([Pixelary](https://github.com/reddit/devvit-docs/blob/main/blog/2025-07-15-pixelary/index.md)).

**What web views cost.** Reddit now rejects inline apps that trap feed scrolling ([scroll traps](https://github.com/reddit/devvit-docs/blob/main/docs/guides/best-practices/scroll-traps.mdx)). Inline web views were described as facing more guidelines and longer approval ([overview](https://github.com/reddit/devvit-docs/blob/main/docs/capabilities/interactive-posts/interactive_posts_overview.mdx)). Forms are still requested as data and shown by the host ([forms](https://github.com/reddit/devvit-docs/blob/main/docs/capabilities/client/forms.mdx)).

Analysis: Reddit's catalogue became games, and nine primitives with no drawing surface could not hold them. That is evidence against a *thin* element set, and a warning about any fixed one.

### 2. Raycast

```tsx
export default () => <List isLoading={!d}>{d?.map(x => <List.Item key={x.id} title={x.name}/>)}</List>
```

- **Mechanism (v1, 2023-05-31 post):** a custom React reconciler builds a JSON render tree, diffs it with JSON Patch, and sends it over JSON-RPC on stdio to Swift view models. Each extension is a Node worker with a heap limit. Raycast rejected sandboxing and relies on review and open source ([how it works](https://www.raycast.com/blog/how-raycast-api-extensions-work)).
- **Set:** List, Grid, Detail and Form, plus an ActionPanel ([UI](https://developers.raycast.com/api-reference/user-interface)). These are whole screens, not primitives.
- **Growth by template:** seven widget templates arrived on 2026-12-10 ([changelog](https://developers.raycast.com/misc/changelog)): charts, gauges, stats, timer and so on. Raycast owns the layout; authors mostly choose colours; extra items are dropped ([Widget](https://developers.raycast.com/api-reference/widget)).
- **Versioning:** app, API and CLI share one version; an extension installs only on a new enough app; deprecations ship codemods ([how it works](https://www.raycast.com/blog/how-raycast-api-extensions-work)).
- **Complaint:** richer layout was requested from 2021 ([#219](https://github.com/raycast/extensions/issues/219)).
- **Host rewrite:** Raycast 2.0 replaced its AppKit UI with React in the system WebView, because of compile times, hiring and Windows. It reports about 350-450 MB against 200-300 MB before. It says the portable extension API let much of the catalogue reach Windows ([deep dive, 2026-05-14](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)). How v2 draws extension trees is not described (unverified).

Analysis: a semantic tree outlived the renderer beneath it. HTML apps would not have given Raycast that freedom.

### 3. Shopify UI extensions

```jsx
render(<s-stack><s-text>{msg}</s-text><s-button onClick={save}>Save</s-button></s-stack>, document.body)
```

- **Split:** guest code runs in a Web Worker without the page DOM; the host draws the components ([checkout](https://shopify.dev/docs/api/checkout-ui-extensions/latest)).
- **Set and styling:** 57 checkout components in seven groups. CSS cannot be overridden and merchant branding wins ([components](https://shopify.dev/docs/api/checkout-ui-extensions/latest/web-components)). Components bring semantics, keyboard support and focus handling; authors supply labels ([Polaris](https://shopify.dev/docs/api/polaris/using-polaris-web-components)).
- **remote-ui to Remote DOM (2024-02-16):** the author said custom-renderer APIs were unstable and framework adapters, Vue above all, were poorly maintained. Targeting the DOM makes every framework work ([discussion](https://github.com/Shopify/remote-dom/discussions/267)).
- **React to Preact:** 2025-07 was the last API version with React components ([admin upgrade](https://shopify.dev/docs/apps/build/admin/upgrading-to-2025-10)). Bundles are capped at 64 KB ([checkout](https://shopify.dev/docs/api/checkout-ui-extensions/latest)). In Shopify's own app, dropping `react-reconciler` saved about 89 KB, load time fell about 8% at P50, and duplicate generated IDs forced one production rollback ([engineering, 2026-07-16](https://shopify.engineering/upgrading-checkout-blocks-app-to-polaris-web-components)).
- **Versioning:** dated versions, supported at least 12 months ([checkout](https://shopify.dev/docs/api/checkout-ui-extensions/latest)). Old extensions keep running but cannot be redeployed ([forum, 2026-09](https://community.shopify.dev/t/what-happens-to-existing-extensions-that-arent-migrated-to-preact-web-components-and-api-2025-10-and-beyond/37642)).
- **Complaints:** examples that failed under the new cap ([thread](https://community.shopify.dev/t/migrating-to-preact-web-components-is-confusing-and-sloppy/23366)); missing combobox, table selection and pagination, and doubt that Shopify uses the components itself ([thread](https://community.shopify.dev/t/is-anyone-else-disappointed-with-polaris-web-components-so-many-missing-features/23687)).
- **Not pure:** a full app page can still be the developer's own web app in an iframe ([App Home](https://shopify.dev/docs/api/app-home)).

### 4. Figma widgets: closest to our shared room

```tsx
const votes = useSyncedMap("votes")
return <AutoLayout onClick={() => votes.set(me, 1)}><Text>{votes.size}</Text><SVG src={art}/></AutoLayout>
```

- **Set:** 11 components, mostly drawing primitives, including `SVG` and `Input` ([reference](https://developers.figma.com/docs/widgets/api/api-reference/)). SVG is passed as a markup string and is clickable as a whole ([SVG](https://developers.figma.com/docs/widgets/api/component-SVG/)).
- **State:** rendering is synchronous and depends only on widget state. Only the client where the interaction began runs the code; everyone else receives the result as a file update ([how widgets run](https://developers.figma.com/docs/widgets/how-widgets-run/)).
- **Conflicts:** `useSyncedState` is last-write-wins, so two simultaneous votes can lose one. `useSyncedMap` merges per key ([multiplayer](https://developers.figma.com/docs/widgets/widget-state-and-multiplayer/)).
- **Gaps:** per-viewer local state is still only planned; hover styles exist ([supported](https://developers.figma.com/docs/widgets/whats-supported/)). Richer input opens an iframe. Newest update entry: 2025-06-13 ([updates](https://developers.figma.com/docs/widgets/updates/)).

### 5. Stripe Apps

```tsx
<ContextView title="Trip"><Box css={{stack:'x', gap:'medium'}}><TextField label="Name" defaultValue={n}/></Box></ContextView>
```

- **Split:** React runs in an invisible sandboxed iframe; the tree is serialised and the Dashboard draws it with its own React, 17.0.2 ([how it works](https://docs.stripe.com/stripe-apps/how-ui-extensions-work)).
- **Latency, documented plainly:** controlled inputs lag, can overwrite typed characters and move the cursor, so Stripe says to use uncontrolled inputs. No refs, no render functions, no `stopPropagation`, serialisable props only (same page).
- **Set:** 46 components, including four charts and a data table ([components](https://docs.stripe.com/stripe-apps/components)).
- **Styling:** only `Box` and `Inline` take custom styles, limited to typed tokens for spacing, colour and type ([style](https://docs.stripe.com/stripe-apps/style)).

### 6. Atlassian Forge

```jsx
ForgeReconciler.render(<Stack><Text>{s}</Text><Button onClick={go}>Go</Button></Stack>)
```

- **UI Kit 1 to 2:** version 2 moved rendering to the browser so each interaction no longer invokes a Lambda ([blog, 2024-04-29](https://www.atlassian.com/blog/developers/three-new-forge-features-that-will-help-you-build-better-apps)). UI Kit 1 was deprecated 2024-08-28; on 2025-02-28 its output became an error message ([reminder](https://community.developer.atlassian.com/t/reminder-upcoming-sandbox-runtime-and-ui-kit-1-deprecations/89214)). Developers said customers rarely approve updates and asked for 12 months ([thread](https://community.developer.atlassian.com/t/deprecation-reminder-ui-kit-1/82956)).
- **Set:** 67 components, including seven charts and a `User` element; 15 listings are Preview; styling goes through token-bound XCSS ([components](https://developer.atlassian.com/platform/forge/ui-kit/components/)).
- **Unknown elements:** `Box` was pulled from the package and apps showed "unknown component", with reports into 2024 ([thread](https://community.developer.atlassian.com/t/client-side-uikit-encountered-unknown-component-box/69804)).
- **Complaint:** no SVG, little text control, no animation ([2024-07-17](https://community.developer.atlassian.com/t/blockers-in-custom-ui-to-ui-kit-2-transition/81892)).
- **Escape hatches:** Custom UI allows any framework ([comparison](https://developer.atlassian.com/platform/forge/user-interface/)). `Frame` embeds HTML inside UI Kit, one per module ([Frame](https://developer.atlassian.com/platform/forge/ui-kit/components/frame/)).

### 7. JSON-only UI

- **Adaptive Cards** has the clearest fallback contract. Renderers must drop unknown types, should warn the host, and must show `fallbackText` when a card's version is too new ([renderer rules](https://github.com/MicrosoftDocs/AdaptiveCards/blob/main/AdaptiveCards/rendering-cards/implement-a-renderer.md)). Elements can also declare `requires` and `fallback` ([schema](https://learn.microsoft.com/en-us/adaptive-cards/schema-explorer/input-text), read via search result only).
- **Discord Components V2** is a per-message flag that cannot be removed and disables `content` and `embeds`. 40 components per message; container styling is an accent colour ([reference](https://docs.discord.com/developers/components/reference)). Analysis: the flag avoided breaking old messages at the price of two systems.
- **Slack** lists 24 blocks, now including data table, data visualization, card and carousel ([blocks](https://docs.slack.dev/reference/block-kit/blocks/)). Analysis: without composition, each new need becomes a new block.

### 8. Agent UI protocols

- **A2UI (Google, 2025-12-15): host-rendered.** Google calls sandboxed HTML heavy and visually disjointed ([launch](https://developers.googleblog.com/introducing-a2ui-an-open-project-for-agent-driven-interfaces/)). Guests send a flat list of components by ID plus a separate data model:

```json
{"id":"name","component":"TextField","label":"Name","value":{"@path":"/form/name"}}
```

  - Inputs write to a **local** model at once; the network is touched only on an action. v1.0 removed theme colours in favour of the host's theme, and gives every component accessibility attributes ([v1.0](https://github.com/a2ui-project/a2ui/blob/main/specification/v1_0/docs/a2ui_protocol.md)). The basic catalog has 18 components ([catalog](https://github.com/a2ui-project/a2ui/blob/main/catalogs/basic/v1/catalog.json)).
  - Unknown types are weak in practice: the React renderer showed users raw debug text ([#2013](https://github.com/a2ui-project/a2ui/issues/2013)), and one code path stored unknown types unvalidated ([#2297](https://github.com/a2ui-project/a2ui/issues/2297)).
- **MCP Apps: iframe.** Only HTML is allowed. Reasons: universal support, the simplest security model, previews, and enough for most observed uses. A shared component library was ruled out because none works across all hosts; hosts pass CSS variables ([spec 2026-01-26](https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx)). The launch post deferred remote DOM and native widgets ([2025-11-21](https://blog.modelcontextprotocol.io/posts/2025-11-21-mcp-apps/)); the spec's current deferred list names only external URLs.
- **OpenAI Apps SDK: iframe**, on the MCP Apps bridge, with an optional matching UI kit ([docs](https://developers.openai.com/apps-sdk/build/chatgpt-ui)).

Analysis: MCP needs one format for many unrelated hosts. A platform with a single host does not have that constraint.

### Lessons

1. **Ship a drawing element on day one.** Its absence hurt Blocks and Forge; Figma has `SVG`. Analysis: a depth chart needs sanitised vector shapes with token colours, positioned host children (avatars) and per-shape events, which goes beyond Figma's whole-image click.
2. **Keep typing in the host.** Stripe documents the lag; A2UI's local model avoids it. Send values on submit or debounced change.
3. **Do not round-trip to a server for every interaction.** Forge rebuilt UI Kit over this.
4. **Pair primitives with finished templates.** Raycast's screens look right by default; Stripe and Forge ship tables and charts.
5. **Allow styling by token only.** Stripe's typed tokens are the best model found; A2UI removed guest colours.
6. **Define unknown-element behaviour before v1:** drop, warn the developer, show author fallback, never show debug text (Adaptive Cards against A2UI #2013).
7. **Make the wire format the contract, not React.** Raycast's API outlived AppKit; Shopify's React layer became the liability.
8. **Give shared state merge rules and separate per-viewer state.** Figma's lost vote is exactly a daily-game bug.
9. **Deprecate slowly and keep old apps rendering.** Shopify's freeze was gentler than Forge's error screen.
10. **Build first-party apps on the public set.** Shopify developers distrust components they believe Shopify does not use.

### Strongest evidence against our decision

1. **Reddit ran this experiment and ended it.** Same goal (anyone, native look), same use (community games), about 19 months from first web view to Blocks' scheduled removal.
2. **Most platforms here keep a web escape hatch:** Shopify App Home, Forge Custom UI and Frame, Figma iframes. Raycast and Stripe's UI toolkit are the main holdouts, and both serve productivity tools, not games.
3. **The cross-vendor agent standard chose iframes** for simplicity and security. For one maintainer, a sandboxed frame is less to build than a growing component library.
4. **AI tools know HTML.** Reddit names this as a benefit. "Anyone can build" increasingly means "anyone with an assistant", so a private vocabulary needs strong types, examples and machine-readable docs.
5. **The backlog never ends.** Shopify (57 components) and Forge (67) still face missing-component complaints.

Analysis: the decision remains defensible, because the example app is mostly table, form, status and card, and the host is single. It depends on the drawing element. If authors start faking fonts or animation through images, as Pixelary did, treat that as the signal to revisit.

## Part 2 · Drawing and small surfaces

Pages opened 22 December 2026. Primary sources only. "Analysis:" marks my reasoning. "(unverified)" marks what I could not confirm. "Measured" means I fetched the published npm file from unpkg and ran `gzip -9`.

**Short answer.** The closest precedent is Android's Remote Compose: a serialised document of layout, drawing and expressions that a host plays, with hard per-frame limits. No system I read combines data units, people as primitives, and an accessibility tree derived from the drawing. Analysis: that combination is where we can innovate.

### 1. One definition, several small surfaces

#### Apple WidgetKit, Live Activities, App Intents
- **Author declares** SwiftUI views per size family. **Host decides** when to draw: the system [archives a view representation and cannot run app code at render time](https://developer.apple.com/documentation/widgetkit/adding-interactivity-to-widgets-and-live-activities), so buttons and toggles name an App Intent instead of a closure.
- **Time** is a list of dated entries. A frequently viewed widget [typically gets 40 to 70 refreshes a day, with entries at least about 5 minutes apart](https://developer.apple.com/documentation/widgetkit/keeping-a-widget-up-to-date).
- **Priority** is a [score plus a duration](https://developer.apple.com/documentation/widgetkit/timelineentryrelevance), relative to the same provider's other entries. The system may still ignore it.
- **Live Activities**: [4 KB of static plus dynamic data, 8 hours active, up to 4 more on the Lock Screen, possible truncation above 160 points](https://developer.apple.com/documentation/activitykit/displaying-live-data-with-live-activities).
- **Motion**: animations [last at most two seconds, and none run on an Always-On display](https://developer.apple.com/documentation/widgetkit/animating-data-updates-in-widgets-and-live-activities).
- **Surfaces**: every Live Activity must supply compact, minimal, expanded and Lock Screen forms. The system [reuses them elsewhere, including a paired Mac's menu bar](https://developer.apple.com/design/human-interface-guidelines/live-activities).
- **Actions**: one App Intent can serve [Siri, Spotlight, Shortcuts, widgets and controls](https://developer.apple.com/documentation/appintents).
- **Copy**: a few required forms that the host reuses in new places; named actions; a small state payload. **Avoid**: daily budgets, which exist for battery life and would make a voice panel feel dead.

#### Android RemoteViews, Glance, Remote Compose
- **RemoteViews** is a [fixed list of layouts and widgets; subclasses are not supported](https://developer.android.com/reference/android/widget/RemoteViews). API 35 added `DrawInstructions` as an alternative to XML, capped at 21 MB on the same page.
- **Glance** lets authors [name several sizes; the content runs once per size and the system picks the best fit](https://developer.android.com/develop/ui/compose/glance/build-ui).
- **Remote Compose** is still alpha: [1.0.0-alpha26, 16 December 2026](https://developer.android.com/jetpack/androidx/releases/compose-remote). That release added 2D focus navigation.
  - **Format**: a [flat binary list of operations covering rendering, layout, animation, expressions and bindings](https://raw.githubusercontent.com/androidx/androidx/androidx-main/compose/remote/Documentation/parts/rc_intro_wire_format.md), marked work in progress.
  - **Time and data**: values can be [expressions over clock, touch and window size](https://raw.githubusercontent.com/androidx/androidx/androidx-main/compose/remote/remote-core/doc/EXPRESSION_ENGINE.md). Only the dependents of a changed variable are recalculated, so motion needs no round trip.
  - **Limits on the main branch**: [20,000 operations per frame, 60 fps default maximum, 10 fps default sustained average over 10 seconds, 32 operations per expression, 20 MB of bitmaps, 8,000 particles, image URLs off by default](https://raw.githubusercontent.com/androidx/androidx/androidx-main/compose/remote/remote-core/src/main/java/androidx/compose/remote/core/Limits.java). These are internal constants and may change.
  - **Profiles**: a [baseline plus named sets for widgets, Wear and low power](https://raw.githubusercontent.com/androidx/androidx/androidx-main/compose/remote/remote-core/src/main/java/androidx/compose/remote/core/RcProfiles.java).
- **Copy**: the burst-versus-average frame budget, profiles, and expressions evaluated by the host. **Avoid**: its breadth. Matrices, shaders, meshes and particles amount to a graphics engine, too much for one maintainer.

#### Server-driven UI and versioning
- **Flutter rfw** (2.0.0, BSD-3) composes widgets the host already has. Its README says [not to use it for custom painters, drag and drop or page transitions](https://raw.githubusercontent.com/flutter/packages/main/packages/rfw/README.md). Compatibility is best effort, protected by golden tests that users submit.
- **Yelp CHAOS** gives [every component and action its own versioned type, such as `chaos.button.v1`](https://engineeringblog.yelp.com/2024/03/chaos-yelps-unified-framework-for-server-driven-ui.html), and the server tracks which app version supports it.
- **Duolingo** separates layout from data. An old client [keeps its cached layout and receives only fresh data](https://blog.duolingo.com/server-driven-ui/).
- **RevenueCat** reads a [`fallback` subtree on any node of unknown type, and treats misconfiguration as a separate problem](https://www.revenuecat.com/blog/engineering/server-driven-android-sdk.md).
- **Wear OS tiles** expose the [renderer's schema version and prefer built-in fallbacks to version checks](https://developer.android.com/training/wearables/tiles/versioning).
- **Airbnb Ghost Platform**: the article returned HTTP 403, so nothing here relies on it (unverified).

### 2. Declarative drawing systems

| System | Data, time, state | Safety and licence | Web size, gzipped |
|---|---|---|---|
| Rive | [View models bound to properties](https://rive.app/docs/editor/data-binding/overview); state machines | Unknown features are [no-ops within a major version](https://rive.app/docs/runtimes/advanced-topic/format); runtime [MIT](https://registry.npmjs.org/@rive-app%2fcanvas/latest) | Measured WASM: 387 KB lite, 1,016 KB canvas |
| Lottie / dotLottie | Keyframes; dotLottie 2.0 adds [themes and state machines with typed inputs and guards](https://dotlottie.io/spec/2.0/) | [Spec still a work in progress](https://lottie.github.io/lottie-spec/latest/); players [MIT](https://registry.npmjs.org/lottie-web/latest) | Measured: lottie-web 76 KB, light 46 KB, dotLottie WASM 492 KB |
| SVG | No data binding; SMIL/CSS time | [Secure static and secure animated modes](https://www.w3.org/TR/SVG2/conform.html) disable script and external references | Built in |
| Vega / Vega-Lite | Scales in data units; [parameters turn input into data queries](https://vega.github.io/vega-lite/docs/parameter.html); [frame animation since 5.23](https://raw.githubusercontent.com/vega/vega-lite/main/CHANGELOG.md) | [Default expressions use the Function constructor; the CSP-safe interpreter is about 10% slower](https://vega.github.io/vega/usage/interpreter/); [BSD-3](https://registry.npmjs.org/vega/latest) | Measured: 180 KB plus 82 KB |
| Observable Plot | [Scales](https://raw.githubusercontent.com/observablehq/plot/main/docs/features/scales.md) and marks; a JavaScript API | [ISC](https://registry.npmjs.org/@observablehq%2fplot/latest) | Measured: 69 KB, excluding D3 |
| React Native Skia | React drawing tree | [MIT](https://registry.npmjs.org/@shopify%2freact-native-skia/latest) | [2.9 MB CanvasKit](https://wcandillon.github.io/react-native-skia/docs/getting-started/web) |
| react-three-fiber | [Exposes all of three.js](https://r3f.docs.pmnd.rs/getting-started/introduction), so no safe subset | [MIT](https://registry.npmjs.org/@react-three%2ffiber/latest) | Not measured |
| Motion | [`layoutId` matches an element across states and animates it by transform](https://motion.dev/docs/react-layout-animations) | [MIT](https://registry.npmjs.org/motion/latest) | [3.3 KB mini, 23 KB hybrid](https://motion.dev/docs/react-reduce-bundle-size) `useAnimate` |

- **Copy** Vega's scales and named selections, Motion's stable identity, and dotLottie's typed inputs.
- Analysis: draw Scenes as host-generated SVG in React. It needs no new runtime, scales cleanly, takes theme tokens through CSS and can hold focusable elements. Accept author SVG only as a sanitised static picture. Keep Rive or Lottie as a possible later decorative asset type, because a finished animation file is opaque to theme and layout.

### 3. Small creative platforms: what the constraint did

- **PICO-8**: [128×128, 16 colours, 32 KB cartridges](https://www.lexaloffle.com/pico-8.php). Lexaloffle says the limits are chosen to encourage small, expressive designs and a shared look. Any cartridge can be reopened to study its code and art.
- **Playdate**: [400×240, 1-bit, 30 fps by default and 50 at most](https://sdk.play.date/Inside%20Playdate.html). **Pulp** reduces a game to [four tile types: Player, Sprite, Item and World](https://play.date/pulp/docs/). A tile's type already implies behaviour.
- **Bitsy**: [avatar, sprites, items, tiles and rooms, with editing and play in the same tool](https://make.bitsy.org/docs/introduction/overview).
- **Scratch**: its designers aimed for a low floor and wide walls, and chose to [keep widening the walls instead of raising the ceiling](https://web.media.mit.edu/~mres/papers/Scratch-CACM-final.pdf). In 2009, over 15% of shared projects were remixes. The stage is fixed at [480×360 with 300 clones](https://raw.githubusercontent.com/scratchfoundation/scratch-vm/develop/src/engine/runtime.js).
- **Roblox UI**: positions combine [a share of the container and a pixel offset](https://create.roblox.com/docs/ui/position-and-size).
- Analysis: the productive limits are fixed space, few nouns with built-in behaviour, instant play and visible source. We should publish our limits as part of the medium's character, and make every Scene openable and remixable.

### 4. People and shared objects

- **Figma widgets**: rendering [depends only on the widget's state, and code runs only on the client that acted](https://developers.figma.com/docs/widgets/how-widgets-run/). Votes go in a [per-key map so simultaneous clicks merge](https://developers.figma.com/docs/widgets/widget-state-and-multiplayer/).
- **Liveblocks** splits presence, which [resets on disconnect](https://liveblocks.io/docs/api-reference/liveblocks-client), from stored data. The same page gives a default send interval of 100 ms. Rooms are [capped at 10, 50 or 100 connections by plan](https://liveblocks.io/docs/platform/limits).
- **tldraw sync** is [self-hosted in production](https://tldraw.dev/docs/sync), but its licence [forbids production use without a separate agreement](https://raw.githubusercontent.com/tldraw/tldraw/main/LICENSE.md). Avoid depending on it.
- **Discord Activities** give an [instance ID and live participants, but the app builds avatar images itself](https://docs.discord.com/developers/activities/development-guides/multiplayer-experience).
- **SharePlay spatial templates** are the best idea here: the author declares [seats with positions, facing and roles, and the system places people](https://developer.apple.com/documentation/groupactivities/spatialtemplate). Apple advises [tying seat changes to a person's explicit action](https://developer.apple.com/design/human-interface-guidelines/shareplay).
- **Copy**: seats, roles, per-person keys, and separate presence and stored state.

### 5. Accessibility of custom drawing

- **Canvas** needs [one focusable fallback element per interactive region](https://html.spec.whatwg.org/multipage/canvas.html). SwiftUI's Canvas likewise [offers no interactivity or accessibility for individual elements](https://developer.apple.com/documentation/swiftui/canvas).
- **ARIA graphics roles** ([document, object, symbol](https://www.w3.org/TR/graphics-aria-1.0/)) have been a Recommendation since 2018. The [SVG mapping is still a Working Draft, 16 December 2026](https://www.w3.org/TR/svg-aam-1.0/). VoiceOver behaviour in a macOS webview is (unverified). Analysis: use ordinary lists, buttons and labels as the base.
- **Apple's substitute tree**: [`accessibilityRepresentation`](https://developer.apple.com/documentation/swiftui/view/accessibilityrepresentation(representation:)) swaps a drawing for hidden standard controls. [AXChart](https://developer.apple.com/documentation/accessibility/representing-chart-data-as-an-audio-graph) takes a title, a summary, axes with units and labelled points, then builds an audio graph.
- **Highcharts** derives [an information region, a data table and arrow-key navigation](https://www.highcharts.com/docs/accessibility/accessibility-module-feature-overview) from the chart. Its default minimum gap between announcements is [5 seconds](https://api.highcharts.com/highcharts/accessibility.announceNewData).
- **Vega** [generates roles for mark groups and accepts per-item descriptions](https://vega.github.io/vega/docs/marks/). **Plot** lets authors [hide decorative marks](https://raw.githubusercontent.com/observablehq/plot/main/docs/features/accessibility.md).
- **Rive** now has [roles, states and actions that become DOM elements on the web](https://rive.app/docs/editor/accessibility/semantics.md). It also says it [cannot decide which motion to reduce](https://rive.app/docs/editor/accessibility/reduced-motion.md), because it does not know what the motion means.
- **Motion** can [drop transform and layout animation but keep opacity and colour](https://motion.dev/docs/react-accessibility) automatically. WCAG requires a [pause, stop or hide control for automatic movement beyond five seconds beside other content](https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide.html), unless essential.

**Demand from the author** (Analysis): a scene title; a one-sentence summary bound to data; a unit and label per scale; a name for every item; a `decorative` mark on everything else; an action name for anything clickable.

**Derive in the host** (Analysis): a list ordered by scale value ("Ada, 42 metres, second deepest"), focus order, arrow-key movement, hit areas, focus rings, contrast, batched announcements, and the reduced-motion version. The host can do that last part because motion has a declared purpose.

### 6. Proposed minimal Scene vocabulary (12)

| Primitive | Declares | Evidence |
|---|---|---|
| `scene` | Fixed space, aspect limits, title, summary | PICO-8, Scratch; AXChart |
| `scale` | Data range to position, with unit and label; optional visible guide | Vega, Plot, AXChart |
| `layer` | Order, optional parallax, `decorative` | Plot's hidden marks |
| `shape` | Rectangle, ellipse or polygon with theme-token fill | Figma widget [components](https://developers.figma.com/docs/widgets/api/api-reference/) |
| `path` | Line, curve or area through data points | Vega marks |
| `text` | Short text or formatted number in host type styles | Rive infers its label |
| `picture` | Packaged static artwork, light and dark variants, no remote URL | SVG secure static mode; Remote Compose |
| `person` | A member ID; host draws avatar, name and speaking state | Gap left by Discord |
| `item` | Keyed, named object with a value and optional action | Pulp; Motion `layoutId` |
| `seat` | Place with a role and facing, filled by a person or item | SharePlay |
| `each` | Repeats a template over keyed data, with a maximum | Vega marks; Scratch clone limit |
| `motion` | Purpose: `travel`, `enter`, `emphasis` or `ambient`; host picks timing | WidgetKit; Rive's stated gap |

Actions are attributes that name a command. They are not a primitive. Leave out free expressions, per-frame callbacks, filters, shaders, particles and custom fonts.

**Check against the four examples** (Analysis):
- **Ocean**: a depth `scale`, `picture` layers, and `each` over `person`.
- **Race**: a `scale` along a `path`, which needs a rule for placing things on a path.
- **Card table**: `seat` plus `item`.
- **Bracket**: `seat` plus `path`.

Drag and drop, hidden hands and physics are not covered.

**Surfaces.** An app has one state and named actions, plus up to three forms: `line`, `card` and `panel`. Only `line` is required, and notifications and the menu bar reuse it. A Scene may appear in `card` and `panel`.

**Starting limits to test, not published figures** (Analysis): 200 keyed items, 1,000 drawn nodes, 64 KB of state, transitions up to 2 seconds, ambient motion averaging 10 fps, and presence updates at most 10 times a second.

### Lessons

- Send meaning and let the host draw. Host control over theme, motion and access follows from that.
- Put positions in data units. The same declaration then gives layout, sorting, spoken values and smaller forms.
- Make `person` and `seat` first-class. They suit a voice app, and they are the most distinctive part of the design.
- Ask for the purpose of motion, never its curve. Reduced motion then works without author effort.
- Require stable keys, so the host can animate between any two states and keep focus.
- Separate layout from data from the first version, so old clients can keep a known layout with fresh data.
- Version each node type, and let any node carry a fallback subtree. Test old documents with golden images.
- Require one tiny form and reuse it widely. Add larger forms only where they help.
- Publish limits, enforce them when the document is parsed, and show authors a live meter.
- Refuse the graphics-engine path. When authors hit a wall, add a noun before adding an expression language.

## Part 3 · Isolation and shared state

Checked 22 December 2026. Sources are first-party unless marked. **Local** marks results from a throwaway WKWebView harness on macOS 27.0.1 that copies our CSP and Tauri's header behaviour. It is not our built app. The harness was not kept.

### Verdict

1. **On-device UI code: feasible, with one trap.** Our CSP does not cover workers. A worker script served the way Tauri serves it had full network access.
2. **Declared visibility: sound.** The rule already ships in polls. I found no general app platform offering it as a declared primitive. Keep it to a few fixed policies, not a rule language.
3. **Workers only for outside services: mostly holds.** The gap is trusted logic. If author code runs only on members' devices, nothing but our declarations checks a submission.

### A. Running untrusted UI code

#### What others did, and what broke

- **Figma.** An iframe came first and was dropped: async-only calls, and [about 14 s to serialise a large file](https://www.figma.com/blog/how-we-built-the-figma-plugin-system/) (Aug 2019). The Realms shim shipped next. It shared one JS VM between host and guest, and [several escapes followed; QuickJS in WASM replaced it 11 days after the first disclosure](https://www.figma.com/blog/an-update-on-plugin-security/) (Oct 2019). A small replaceable interface made that quick.
- **Shopify.** Extensions run in a [Web Worker without DOM or `window`; bundles are capped at 64 KB; network needs a declared capability](https://shopify.dev/docs/api/checkout-ui-extensions/latest). Shopify also [removes `importScripts`, wraps `fetch`, and serves the sandbox from a separate domain](https://shopify.engineering/remote-rendering-ui-extensibility).
- **Atlassian Forge.** UI Kit allows [only `@forge/react` components, no HTML or DOM](https://developer.atlassian.com/platform/forge/ui-kit/). On 25 Nov 2026 it opened early access to run that code [in a web worker instead of an iframe](https://community.developer.atlassian.com/t/forge-worker-runtime-is-now-in-early-access-program/104211), without publishing numbers.
- **Reddit Devvit: the counter-example.** Blocks was a [native declarative UI set](https://github.com/reddit/devvit-docs/blob/main/versioned_docs/version-0.11/interactive_posts.md), close to our idea. It is now [deprecated in favour of web apps](https://github.com/reddit/devvit-docs/blob/main/docs/changelog.md) (0.15, 19 Oct 2026). Part 1 covers the reasons Reddit gave.
- **Trust-based hosts.** Raycast sends [a JSON tree and patches from a worker thread per extension](https://www.raycast.com/blog/how-raycast-api-extensions-work), but files and network are [not sandboxed](https://developers.raycast.com/information/security). Obsidian ["cannot reliably restrict plugins"](https://obsidian.md/help/plugin-security). VS Code extensions have [the editor's own permissions](https://code.visualstudio.com/docs/configure/extensions/extension-runtime-security).
- **Zed.** [Wasmtime components with typed interfaces](https://zed.dev/blog/zed-decoded-extensions) and [user-narrowable grants](https://zed.dev/docs/extensions/capabilities).
- **SES.** Protects integrity, [not availability: one party can loop forever](https://hardenedjs.org/). Compartment leaks continue, the latest rated [high on 9 Dec 2026](https://github.com/endojs/endo/security/advisories/GHSA-g4q9-f74q-w9rw).
- **Cloudflare.** Isolates are the main boundary, but it adds [a process sandbox, frozen timers and trust-level grouping](https://developers.cloudflare.com/workers/reference/security-model/). Analysis: a worker in our WebContent process has none of those layers.

#### The CSP trap

- A network-loaded worker takes its policy [from its own response; only `blob:` workers clone the creator's](https://html.spec.whatwg.org/multipage/browsers.html#creating-a-policy-container-from-a-fetch-response).
- Tauri 2.12.7, our locked version, sets the CSP header [only when the asset path ends in `.html`](https://github.com/tauri-apps/tauri/blob/tauri-v2.12.7/crates/tauri/src/manager/mod.rs) (read in the local crate source).
- **Local:** on a page with our exact CSP, a worker served without the header could `fetch` another origin, `importScripts` remote code, `eval`, compile WASM and reach the `ipc:` scheme. The page itself could not.
- **Local:** serving the worker with `default-src 'none'; script-src 'self'; worker-src 'none'` closed all of those. Without `worker-src 'none'`, it could still start a same-origin worker that has no CSP.
- IndexedDB, Cache and BroadcastChannel stayed reachable under the strict header. **Local:** an allowlist scrub of the global object before app code ran removed them; no property resisted deletion.
- Tauri documents a hook to change responses, [`on_web_resource_request`](https://docs.rs/tauri/2.12.7/tauri/webview/struct.WebviewWindowBuilder.html#method.on_web_resource_request). Analysis: it should be able to add this header. Not tried in our app.

**Tauri IPC.** Requests need a per-launch key, added after [iframes could reach IPC](https://github.com/tauri-apps/tauri/security/advisories/GHSA-57fm-592m-34r7) (May 2024). Tauri says that key does not protect a compromised window. A worker does not receive it, but the strict CSP should still block `ipc:`. A Sept 2026 advisory let one webview [take another's channel data](https://github.com/tauri-apps/tauri/security/advisories/GHSA-w28w-mhc8-qvjv); it is fixed in 2.11.6, so we are past it. The [isolation pattern](https://v2.tauri.app/concept/inter-process-communication/isolation/) filters IPC; it is not an app sandbox.

#### Killing a runaway

- **WASM in WebKit is not killable today.** [WebKit bug 328618](https://bugs.webkit.org/show_bug.cgi?id=328618) (open, Oct 2026): `terminate()` does not stop a running WASM function. **Local:** a WASM loop still used a full core 12 s after `terminate()`.
- The same report says Safari 27.0.1 fails to stop JavaScript loops too. **Local:** my JS loops stopped within 2 s on 27.0.1. The two conflict, so test each supported macOS version.
- **QuickJS deadlines are not wall-clock.** The engine checks its interrupt handler [every 10,000 polls](https://github.com/bellard/quickjs/blob/master/quickjs.c). **Local:** plain loops and a pathological regex stopped at 101 ms against a 100 ms deadline. Repeated array sorts ran for roughly 12–18 s, and `terminate()` did not help.

#### Cost and engine health

| | Published | Local (200-node tree) |
|---|---|---|
| Native worker | None found | Start 1–2 ms; about 0.05 ms per round trip |
| QuickJS in WASM | [Runtime life cycle under 300 µs](https://bellard.org/quickjs/) (native build) | Load 3–7 ms; 0.2–0.3 ms per render |

- `quickjs-emscripten` 0.32.0 (Feb 2026) ships a 503 KB WASM file. Its README says it has [not been audited](https://github.com/justjake/quickjs-emscripten).
- Its `ng` variant vendors [QuickJS-NG 0.12.1](https://github.com/justjake/quickjs-emscripten/tree/main/vendor), older than the fix for a [critical memory-corruption bug](https://github.com/quickjs-ng/quickjs/security/advisories/GHSA-m53g-qx47-3h38) (May 2026). More high-severity fixes landed in July, [one naming WASM as affected](https://github.com/quickjs-ng/quickjs/security/advisories/GHSA-9wv5-5cgr-grj6). Analysis: WASM contains the damage; the same bug through `rquickjs` would run inside our native process.
- `rquickjs` 0.15.0 (Nov 2026) has [memory, stack and interrupt limits](https://docs.rs/rquickjs/latest/rquickjs/struct.Runtime.html). Boa 0.22 has [loop, recursion and stack limits](https://docs.rs/boa_engine/latest/boa_engine/vm/struct.RuntimeLimits.html); I saw no heap limit there.
- System JavaScriptCore's time limit sits in a [private header](https://github.com/WebKit/WebKit/blob/main/Source/JavaScriptCore/API/JSContextRefPrivate.h).
- Wasmtime offers [deterministic fuel or cheaper epochs](https://docs.wasmtime.dev/examples-interrupting-wasm.html), but had [12 advisories in one April 2026 release](https://bytecodealliance.org/articles/wasmtime-security-advisories) and [about 20 more on 4 Dec](https://github.com/bytecodealliance/wasmtime/security/advisories).

#### Recommendation table for A

| Option | Capability removal | Kill and limits | CSP needs | Cost | Verdict |
|---|---|---|---|---|---|
| **Dedicated worker, own strict CSP, scrubbed globals** | Good; two layers | JS loop killable (conflicting report); no memory cap found | Header on worker script; `'unsafe-eval'` there only if app source arrives as text | No dependency | **Start here** |
| QuickJS in that worker | Best; only the language | Memory cap works; deadline leaky; kill unreliable in WebKit | Worker header adds `'wasm-unsafe-eval'` | ~0.5 MB; engine lag | Keep as the swap-in |
| QuickJS on the page thread | Best | A missed deadline freezes the app | Weakens the page CSP | Same | Reject |
| Sandboxed iframe with worker | Opaque origin helps | As worker | Needs `frame-src` change | More moving parts | Reject for now |
| `rquickjs`, in process | Good | Leaky deadline; cannot kill a thread | None | C engine beside keys and mic | Reject |
| `rquickjs`, helper process | Good | OS can kill it | None | Packaging, signing, IPC | Fallback if WebKit fails |
| Boa, or system JavaScriptCore | Good | Boa: no heap limit seen. JSC: private time-limit API | None | Large crate, or macOS only | Reject |
| WASM components | Best typed boundary | Fuel or epochs | None in Rust | Authors need a toolchain; heavy patching | Reject for TSX |
| SES alone | Shares our realm | None | Needs eval | Compartment leaks | Reject |

Analysis, for any option:
- Keep the guest contract engine-neutral: data in, tree out, named actions back.
- Treat the tree as an exit. Remote image URLs and automatic links could leak data even with the network closed.
- Cap tree size, depth, message rate and bundle size in the host.

### B. Shared state without an author-run server

#### What existing systems teach

| Topic | Evidence | Lesson |
|---|---|---|
| Rules and queries | Firestore: ["rules are not filters"](https://firebase.google.com/docs/firestore/security/rules-query); a query that could return a forbidden document fails. Postgres and Supabase [silently drop rows](https://supabase.com/docs/guides/database/postgres/row-level-security). | Offer neither. Give each viewer one server-built projection. |
| Hidden fields | Firestore [cannot hide a field in a readable document](https://firebase.google.com/docs/firestore/security/rules-fields). | Seal whole records; declare separately what stays public. |
| Defaults | Instant: [unset rules allow](https://www.instantdb.com/docs/permissions). Supabase: views can bypass policies. | No declaration means private to the author, with a build error. |
| Existence | Postgres: [unique and foreign keys bypass row security](https://www.postgresql.org/docs/current/ddl-rowsecurity.html) and can form covert channels. | No uniqueness errors across members on sealed data. |
| Races | The same page shows a policy sub-select leaking under concurrency. | Submit and reveal in one transaction. |
| Aggregates | Firestore allows counts [only where the query is allowed](https://firebase.google.com/docs/firestore/query-data/aggregation-queries). | Aggregates inherit the seal. |
| Per-viewer views | Colyseus [`StateView`](https://docs.colyseus.io/state/view) (0.16) replaced an experimental filter; cost grows per view. boardgame.io's [`playerView`](https://github.com/boardgameio/boardgame.io/blob/main/docs/documentation/secret-state.md) is author code, and [move arguments need separate redaction](https://github.com/boardgameio/boardgame.io/blob/main/docs/documentation/api/Game.md). | Logs and history need the same projection. |
| No hiding | Figma widget state is [synced to all clients](https://developers.figma.com/docs/widgets/widget-state/). Roblox says to [keep secrets out of replicated containers](https://create.roblox.com/docs/scripting/security/security-tactics). | Data that reaches a device is disclosed. |
| Time | Convex: subscribed queries [do not re-run as time passes](https://docs.convex.dev/understanding/best-practices/). | Closing must be a server event as well as a check on read. |
| Jobs | Convex schedules [atomically with the mutation](https://docs.convex.dev/scheduling/scheduled-functions). Devvit allows [10 recurring jobs per install](https://github.com/reddit/devvit-docs/blob/main/docs/capabilities/server/scheduler.mdx). | Store the close with the round; cap jobs. |
| Quotas | Devvit: [data siloed per install; 5 GB published, 100 MB unpublished](https://github.com/reddit/devvit-docs/blob/main/docs/capabilities/server/redis.mdx). | Silo per install; set far smaller caps for a home server. |
| Optimistic updates | Convex [discards the guess when the server answers](https://docs.convex.dev/client/react/optimistic-updates). | Show only your own submission early; never guess a reveal. |
| Migration | Convex [blocks a deploy if data does not fit](https://docs.convex.dev/database/schemas). Colyseus: [append fields, deprecate, never remove](https://docs.colyseus.io/state/schema). Figma clients [may run different widget versions](https://developers.figma.com/docs/widgets/api/properties/widget-usesyncedstate/). | Server pins one version per install; additive changes only at first. |
| Testing | Firebase has [`assertFails`](https://firebase.google.com/docs/rules/unit-tests); Supabase documents [freezing time](https://supabase.com/docs/guides/local-development/testing/pgtap-extended); convex-test has [identities and fake timers](https://docs.convex.dev/testing/convex-test). | Ship "view as this member at this time". |
| Replay | Convex relies on [deterministic, re-runnable mutations](https://docs.convex.dev/database/advanced/occ). | Log inputs and server time; replay through the viewer projection. |

boardgame.io still gets commits (October 2026), but its [last release was 0.50.2, November 2022](https://www.npmjs.com/package/boardgame.io?activeTab=versions).

#### Does "sealed until" already exist?

Yes, as product features:
- **Discourse polls: almost exactly our rule.** Results can be `always`, `on_vote`, `on_close` or `staff_only`, and `on_vote` [also opens at close](https://github.com/discourse/discourse/blob/main/plugins/poll/app/models/poll.rb). It still [sends the voter total while sealed](https://github.com/discourse/discourse/blob/main/plugins/poll/app/serializers/poll_serializer.rb).
- **BeReal** hides friends' posts [until you post](https://help.bereal.com/hc/en-us/articles/7350386715165--Time-to-BeReal) (search extract only; the page refused my fetch).
- **Matrix polls** have an undisclosed kind, but [clients are trusted not to spoil it](https://github.com/matrix-org/matrix-spec-proposals/blob/main/proposals/3381-polls.md).
- **Classic Jazz** has a [`writeOnly` role for blind submissions](https://classic.jazz.tools/docs/react/permissions-and-sharing/overview), with no reveal condition on that page.
- **Cryptography.** ENS uses [commit then reveal](https://docs.ens.domains/registry/eth/). drand offers [time-locked encryption](https://docs.drand.love/docs/timelock-encryption/), released by time only and dependent on an outside network.

Careful claim: "a declared, server-enforced seal that any app can use, with leak-safe defaults". Do not call the rule itself new.

#### Recommended rule model

```ts
results: perMember({
  value: { score: int(0, 100) },
  visible: sealed({ until: anyOf(viewerSubmitted(), roundCloses()) }),
  whileSealed: { who: false, count: false },
  afterSubmit: "locked",
})
```

All of this section is Analysis.

- **Four audiences:** everyone, author only, sealed, and server only.
- **Four reveal conditions:** viewer submitted, round closed, everyone on a fixed roster submitted, host revealed. Combine with `anyOf` or `allOf` only.
- **Reveals go one way.** Once a viewer has seen a record, it never re-seals for them.
- **Submissions lock** by default. Otherwise a member can submit, peek and edit. A junk submission still buys a peek; validation only reduces that.
- **One projection function** feeds state, live events, history, notifications, search, exports, bots and errors.
- **Nothing moves while sealed.** No events, revision gaps, counts, ordering or time-bearing IDs. ULIDs carry a timestamp, so issue a separate ID at reveal.
- **`who` and `count` are explicit opt-ins,** described to the admin in plain words.
- **Server clock only.** Check `now >= closesAt` on every read, so a late job or sleeping home server cannot hold or leak a round.
- **Policy travels with the data.** An update cannot loosen records already submitted.
- **State the limit.** The server operator can read the database. Sealed is not encrypted.

**Rules must NOT be able to express:**
- arbitrary code, loops, regexes or network lookups;
- a condition that reads sealed content ("reveal if yours beats mine");
- aggregates over sealed records, including averages and "is anyone higher?";
- client time or any client-supplied parameter;
- naming or excluding a particular member;
- re-sealing, or conditions that can turn false again;
- reads of chat, presence, other apps or other installs;
- a hidden author, host or admin bypass;
- custom errors on a denied read;
- loosening through an app update.

**Gap for idea 3:** scores, streaks and turn order need trusted checks. Start with declared types, ranges, one-per-round and built-in counters. Anything more needs a worker or server-side code.

### Must be tested locally

| Test, in the packaged app | Pass | Fail |
|---|---|---|
| Worker header | `fetch`, WebSocket, `importScripts`, nested worker and `ipc:` all fail; a listener logs zero hits | Any hit |
| Dev and release parity | Same results under the Vite dev server | Dev is open and nobody notices |
| Global scrub | Only allowlisted names remain on macOS 13, the current macOS, WebView2 and WebKitGTK | Any extra name |
| Runaway JS, 20 times per macOS version | CPU at idle within 2 s of `terminate()` | Any survivor: use the helper process |
| Memory hog | App stays usable, or the worker dies alone | Voice, chat or the window dies |
| Load | 20 visible cards; p95 update under 16 ms; no voice glitches | Dropped frames or audio gaps |
| Hostile tree | Oversized, deep, cyclic and remote-URL trees rejected; zero requests | Hang or request |
| Seal | Two rounds differing in sealed content, or in whether a sealed record exists, give an unsubmitted viewer identical bytes on every endpoint and event | Any difference, including IDs and revisions |
| Reveal race | 1,000 concurrent submit, read and close runs; no early reveal | One early record |
| Late close | Server asleep across the deadline; first read afterwards is revealed, no submission accepted | Stale seal or late entry |
| Upgrade | Looser policy leaves old records sealed | Old record opens |

### Not verified

- Published startup or memory figures for WKWebView workers.
- Behaviour on Windows, Linux and older macOS.
- Response timing as a side channel.
- Whether current Jazz has a blind-submission equivalent.

## Part 4 · Developer experience and sharing

Checked 22 December 2026. Pages were opened unless marked "(unverified)". "Analysis:" marks my inference. Step counts are my own, taken from each official quickstart; I installed and ran nothing.

### Short answer

The best small-app platforms make the **real host the development tool**: one command puts live code inside the app you already use. Raycast and Obsidian do this best. For multi-user apps, two game platforms are far ahead of every chat platform I checked: Rune (all players side by side) and Board Game Arena (any player's view, exact notifications received, resend, save and restore). For sharing without a store, the workable pattern is a link, a preview, explicit trust per app, and a sandbox. Human review is the part that breaks: Obsidian replaced hand review of every first submission with automated scans in May 2026.

### 1. First hour

| Platform | Accounts | Tools | Steps to first run | Friction |
|---|---|---|---|---|
| [Raycast](https://developers.raycast.com/basics/create-your-first-extension.md) | 1 ([sign-in needed for Create Extension](https://developers.raycast.com/basics/getting-started.md)) | Raycast, Node, npm | 3: form, `npm install && npm run dev`, open | Lowest of the coded options; the app stays installed after dev stops |
| [Obsidian](https://raw.githubusercontent.com/obsidianmd/obsidian-developer-docs/main/en/Plugins/Getting%20started/Build%20a%20plugin.md) | 0 | Git, Node, editor | About 5: vault, clone, install, dev, enable | Hot reload is a third-party plugin |
| [VS Code](https://code.visualstudio.com/api/get-started/your-first-extension.md) | 0 | Node, Git | 3: generator, F5, run command | Manual window reload after edits |
| [Devvit](https://developers.reddit.com/docs/quickstart) | Reddit account connected to its developer site | Node, editor | 4: wizard, terminal command, `npm run dev`, open URL | Docs claim about 1 minute; it creates a test community and post for you |
| [Shopify](https://shopify.dev/docs/apps/build/scaffold-app) | Developer account plus dev store | CLI | 4: init, dev, press `p`, install | Uses a Cloudflare tunnel |
| [Slack](https://docs.slack.dev/quickstart) | Workspace or sandbox | CLI | 4: install, login, create, run | Or paste one prompt into a coding agent |
| [Discord Activity](https://docs.discord.com/developers/activities/building-an-activity.md) | Discord | Node, cloudflared | About 10 | Developer mode, portal app, OAuth credentials, redirect URI, tunnel, URL mapping |
| [Figma classic plugin](https://developers.figma.com/docs/plugins/plugin-quickstart-guide/) | Figma | Desktop app, VS Code, Node | About 5 | Files are created from inside the host |
| [Figma generative plugin](https://help.figma.com/hc/en-us/articles/43028920030743-Generate-plugins-with-the-Figma-agent) | Figma, with agent access | None | 2: prompt, test | No code needed |
| [Home Assistant blueprint](https://www.home-assistant.io/docs/automation/using_blueprints/) | 0 to import | None | 3: paste URL, preview, import | Configuration only |

- **Playdate:** an SDK with a local [simulator](https://play.date/dev/), plus a browser editor for non-coders.
- **Roblox:** needs Studio and an [account](https://create.roblox.com/docs/ai/coding-harness.md).
- **Instant remix hosts are failing.** [Glitch](https://blog.glitch.com/post/changes-are-coming-to-glitch/) ended hosting on 8 July 2025, citing cost, age and "bad actors". [Val Town](https://blog.val.town/winding-down) announced its wind-down on 10 November 2026; apps stop on 10 January 2027 because it could not compete in cloud computing.

Analysis: accounts, tunnels and portals cause most of the friction, and a self-hosted server needs none of them. Hosting strangers' code is the cost that sank the remix sites; here each server owner hosts their own.

**Copy:** Raycast's three steps; Devvit's automatic test space. **Avoid:** Discord's portal and tunnel setup. **Cost:** moderate, one CLI plus a developer mode.

### 2. Development loop

**Live in the real host.** [Raycast's dev mode](https://developers.raycast.com/information/developer-tools/cli.md#development) reloads on save, shows stack-trace overlays, streams logs, and keeps the last good build running when a build fails. It also supports [React DevTools](https://developers.raycast.com/basics/debug-an-extension.md) with live prop edits. Cost: moderate. Copy all of it, especially "last good build keeps running".

**Offline host simulator.** Microsoft's [Agents Playground](https://learn.microsoft.com/en-us/microsoftteams/platform/toolkit/debug-your-agents-playground) emulates Teams chat locally with no account or tunnel, and can mock events such as a member joining. Its config defines one `currentUser` plus exactly five other users. The surrounding toolkit is now marked deprecated.

#### Multi-user simulation: who does what

| Capability | Precedent |
|---|---|
| Several people side by side | [Rune](https://developers.rune.ai/docs/playtesting/simulating-multiplayer) runs many instances in one Dev UI, with emulated latency and restarts. [boardgame.io](https://raw.githubusercontent.com/boardgameio/boardgame.io/main/docs/documentation/multiplayer.md) renders one client per player on a page with no server |
| Several clients in windows | [Roblox Studio](https://create.roblox.com/docs/studio/testing-modes), up to eight, also [scriptable](https://create.roblox.com/docs/reference/engine/classes/StudioTestService.md) with joins and disconnects; [Unity](https://docs.unity3d.com/Packages/com.unity.multiplayer.playmode@2.0/manual/index.html), four editor players |
| Switch to any person's view | [Board Game Arena Studio](https://en.doc.boardgamearena.com/Tools_and_tips_of_BGA_Studio) opens any player's or a spectator's perspective in a tab |
| Exactly what a client received | Board Game Arena lists each notification the client received. [Colyseus Playground](https://docs.colyseus.io/tools/playground) shows client state as JSON |
| Replay | Board Game Arena can resend one notification, and save or restore three state slots (same page) |
| Fake time | [Stripe](https://docs.stripe.com/billing/testing.md) advances a simulated clock from its dashboard. [Convex](https://docs.convex.dev/testing/convex-test.md) uses fake timers, in tests only |
| Act as a user | [Convex dashboard](https://docs.convex.dev/dashboard/deployments/functions), one mocked identity per function run |
| Server-side secrecy per person | boardgame.io's [`playerView`](https://raw.githubusercontent.com/boardgameio/boardgame.io/main/docs/documentation/secret-state.md) strips hidden data before sending |

- **Chat and community platforms lag.** Devvit's launch guide tells authors to [test from multiple accounts](https://developers.reddit.com/docs/guides/launch/launch-guide). Its [UI Simulator](https://developers.reddit.com/docs/guides/tools/ui_simulator) covers screen size and theme, and in its [test harness](https://developers.reddit.com/docs/guides/tools/devvit_test) scheduled jobs are listed but time does not advance.
- **Not wholly new for bots.** A tiny third-party [chatbot simulator](https://github.com/hananbenshabat/multi-user-chatbot-simulator) already shows many users side by side.
- Rune also makes a [shareable playtest link](https://developers.rune.ai/docs/playtesting/simulating-multiplayer) that opens the simulator for other developers.

**Cost:** high unless designed in early. Analysis: it becomes cheap if app logic is a function of (state, event, clock, viewer) returning a UI tree. Side-by-side views, replay and time travel then share one mechanism. **Copy:** Rune's layout, Board Game Arena's inspector, Stripe's clock. **Avoid:** requiring several real accounts.

### 3. AI-agent readiness

| Platform | Ships today |
|---|---|
| Slack | A hosted [setup prompt](https://docs.slack.dev/agent-setup/prompt.md) the agent follows, plus [skills and MCP](https://github.com/slackapi/slack-skills-plugin) |
| Shopify | [AI Toolkit](https://shopify.dev/docs/api/ai-toolkit): docs, schemas, and **validation** of queries, templates and UI extensions |
| Roblox | [MCP server inside Studio](https://create.roblox.com/docs/studio/mcp.md): edit, play, click, screenshot, read console |
| Obsidian | [CLI](https://raw.githubusercontent.com/obsidianmd/obsidian-help/master/en/Extending%20Obsidian/Obsidian%20CLI.md) for the running app: reload plugin, errors, DOM, screenshot. The template includes [AGENTS.md](https://raw.githubusercontent.com/obsidianmd/obsidian-sample-plugin/master/AGENTS.md) |
| Convex | [Managed AGENTS.md section](https://docs.convex.dev/ai) pointing to version-matched docs inside the installed package |
| Devvit | [llms.txt and MCP](https://developers.reddit.com/docs/guides/ai) for docs search and experimental log queries |
| Raycast | [llms.txt, Markdown pages, docs MCP](https://developers.raycast.com/llms.txt) |
| Figma | [Prompt-built plugins](https://forum.figma.com/product-updates-3/updates-to-generative-plugins-and-shaders-57397), code viewer, edits by outside agents over MCP |

**Best first-party evidence:** [Vercel's evals (27 January 2026)](https://vercel.com/blog/agents-md-outperforms-skills-in-our-agent-evals) scored 53% with no docs, 53% with a skill, 79% with a skill plus explicit instructions, and 100% with an 8 KB docs index in AGENTS.md. The skill was never invoked in 56% of cases. It is one vendor testing one framework. Obsidian supplies the volume evidence: coding agents [lengthened its review queue](https://obsidian.md/blog/future-of-plugins/).

**Errors:** Stripe errors carry a [`doc_url`](https://docs.stripe.com/api/errors.md). I found no measured evidence that fix-suggesting errors improve agent success.

**Copy:** AGENTS.md index in the scaffold, docs inside the SDK package, a `check` command validating against a component schema, and CLI commands to reload, screenshot and read errors. **Avoid:** relying on a skill alone. **Cost:** low if docs and schema come from the same types; an MCP server can wait.

### 4. Sharing and trust

| Mechanism | What happens | Lesson |
|---|---|---|
| **Raycast monorepo** | [Every update is a pull request](https://developers.raycast.com/basics/review-pullrequest.md), reviewed by staff and community; extensions are [not further sandboxed](https://developers.raycast.com/information/security.md). GitHub search on 22 December showed 281 open and 1,467 merged in about 30 days | Avoid: far beyond one person |
| **Obsidian directory** | Hand review covered only first submissions and fell behind. Since [12 May 2026](https://obsidian.md/blog/future-of-plugins/) every version is scanned; about 2,300 queued items cleared in days. Plugins still [inherit the app's full access](https://raw.githubusercontent.com/obsidianmd/obsidian-help/master/en/Extending%20Obsidian/Plugin%20security.md) | Automate checks. Scans also misfire: [attestation false positive](https://forum.obsidian.md/t/scorecard-false-positive-release-asset-attestations-reported-as-failing-cryptographic-verification/116203) |
| **HACS** | Built into Home Assistant as the [Marketplace in 2026.11](https://www.home-assistant.io/blog/2026/11/04/release-202611/). The catalog is a [list of GitHub repositories](https://contributors.home-assistant.io/marketplace/how-it-works/); any repo can be [added by link](https://www.home-assistant.io/integrations/marketplace/). A "critical" flag uninstalls harmful items | Copy add-by-link and the kill list |
| **My links** | A web link opens a page in *your* instance; the address [stays in the browser](https://www.home-assistant.io/integrations/my/) | Copy: solves install links when every server has its own address |
| **Homebrew taps** | Any Git repo works. Since [6.0.0 (11 June 2026)](https://brew.sh/2026/06/11/homebrew-6.0.0/) outside code needs [explicit trust](https://docs.brew.sh/Tap-Trust), preferably per item | Copy per-app trust |
| **Sandstorm** | Self-hosted. App ID [is the public signing key](https://docs.sandstorm.io/en/latest/developing/raw-packaging-guide/), so only the key holder can update. Aims to run [arbitrary apps from arbitrary authors](https://docs.sandstorm.io/en/latest/using/security-practices/) safely | Closest match to this product. Key loss ends updates, so plan recovery |
| **Chrome extensions** | New warning-level permission [disables the extension until accepted](https://developer.chrome.com/docs/extensions/develop/concepts/permission-warnings) | Copy, but keep the old version running |
| **Figma manifest** | Declared [network domains are enforced](https://developers.figma.com/docs/plugins/manifest/) | Copy |
| **VS Code** | Extensions have the editor's full permissions; the Marketplace adds [publisher trust, scans, signatures and a block list](https://code.visualstudio.com/docs/configure/extensions/extension-runtime-security.md) | Avoid: heavy machinery compensating for no sandbox |

- **npm lesson.** The 2025 worm hit [over 500 packages](https://www.cisa.gov/news-events/alerts/2025/09/23/widespread-supply-chain-compromise-impacting-npm-ecosystem) by stealing publishing credentials and running install scripts. GitHub announced that npm 12 [blocks dependency scripts by default](https://github.blog/changelog/2026-06-09-upcoming-breaking-changes-for-npm-v12/). Bundles should arrive prebuilt, with nothing executed at install.
- **Trusted code draws complaints.** A [November 2026 thread](https://community.home-assistant.io/t/wth-does-every-integration-get-the-keys-to-my-whole-house/1033549) objects that a compromised package could reach other integrations' credentials. A community member prototyping isolation named memory on small devices as the main obstacle. (Read through a page summary; no staff reply was visible.)
- **Remix.** Raycast has a [Fork Extension action](https://developers.raycast.com/basics/contribute-to-an-extension.md) in the host. Around 25% of recent Scratch projects were remixes in June 2024, per the [community-run Scratch Wiki](https://en.scratch-wiki.info/wiki/Remix) (secondary source).
- **Files work too.** Playdate allows [sideloading from anywhere](https://help.play.date/games/sideloading/); PICO-8 programs [travel as image files](https://www.lexaloffle.com/dl/docs/pico-8_manual.html).

**Works without a store:** link or file, preview, content hash, author key pinned at first install, enforced permissions, re-consent when they grow, and source included for remixing. Analysis: a hash proves the bytes match and a key proves the same author; neither proves the app is safe. Only the sandbox limits damage.

### 5. Longevity

- **Roblox:** staff say deprecated APIs go only ["after quite a long time"](https://devforum.roblox.com/t/updates-to-collision-groups/1990215) and when hard to maintain. Its chat migration promised a [compatibility mode](https://devforum.roblox.com/t/update-on-legacy-chat-deprecation-and-textchatservice-migration/3376880).
- **Raycast:** [no breaking changes within a major version](https://developers.raycast.com/information/versioning.md), no author-managed versions, and [`ray migrate` codemods](https://developers.raycast.com/misc/migration.md).
- **Shopify:** [quarterly versions, each supported at least 12 months](https://shopify.dev/docs/api/usage/versioning). Older UI extension versions keep working, but new deploys must target recent ones. Authors complain about [forced REST-to-GraphQL rebuilds](https://community.shopify.com/t/deprecating-rest-api/342441) and unclear timelines.
- **Figma:** plugins name an API version and are [not upgraded automatically](https://developers.figma.com/docs/plugins/manifest/).
- **PICO-8:** the [changelog](https://www.lexaloffle.com/dl/docs/pico-8_changelog.txt) shows fixes made for backward compatibility. I found no formal promise.
- **Warning for this design:** Devvit has [deprecated Blocks](https://developers.reddit.com/docs/changelog), its earlier component UI, in favour of web apps. Part 1 covers the reasons Reddit gave.
- **Runtime risk:** the Deno team will [end runtime development after one more year](https://deno.com/blog/cloudflare) (9 October 2026), though it will keep supporting `rusty_v8`.

**Copy:** a declared API level, additive changes, old levels rendered by the host, codemods. **Avoid:** calendar-driven expiry. **Cost:** a small component set is the main control, because every component is a lasting promise.

### Ideal first evening

1. Turn on developer mode in the app you already use; no new account or tunnel (Obsidian, VS Code).
2. Run one command, or paste one prompt into a coding agent (Slack).
3. Get a working multi-user starter, AGENTS.md and version-matched docs (Obsidian, Convex).
4. See it live in the real client, in an automatic private test space (Raycast, Devvit).
5. Save; it reloads, and a broken build leaves the last good one running (Raycast).
6. Watch three pretend friends side by side (Rune).
7. Skip to tomorrow morning (Stripe's clock).
8. Click a person to see exactly what they received, then resend it (Board Game Arena).
9. Let the agent validate, reload, screenshot and read errors (Shopify, Obsidian, Roblox).
10. Install it on your own server from a file or link, after a preview (Home Assistant).
11. Friends approve listed permissions; growth asks again (Chrome).
12. A friend presses "Remix" (Raycast's fork action).

### No precedent found

These are search results, not proof of absence.

1. **One first-party tool combining** side-by-side people, a movable clock, event replay, per-person payload inspection and host-native UI. Every part exists separately.
2. **A chat platform with first-party side-by-side member simulation.** Agents Playground came closest.
3. **Replaying a real server's recorded events against edited app code, shown per member.**

How I searched: the docs above; keyword filters over the Discord, Slack and Devvit `llms.txt` indexes; and three broad web searches on multi-user bot simulators, multiplayer replay with clock control, and combined "view as" plus time travel. The Slack filter returned nothing, which may reflect its index format. I did not check Telegram, Matrix, Zulip or Mattermost tooling in depth.

### Lessons

1. Make the real client the development tool, with one command.
2. Ship the multi-user simulator as the signature feature; claim the combination is new, not the parts.
3. Design app logic around state, event, clock and viewer from day one.
4. Filter private data on the server, and let authors see each person's payload.
5. Put a compact docs index in AGENTS.md; add skills and MCP later.
6. Give agents `check`, `reload`, `screenshot` and `errors` commands.
7. Skip the store and human review. Use links, author keys, hashes and a small kill list.
8. Sandbox from the start; retrofitting it is painful.
9. Ship prebuilt bundles with source, no install scripts, and a remix button.
10. Keep the component set small and old API levels working.
