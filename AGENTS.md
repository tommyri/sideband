# Sideband repository instructions

## Client and server compatibility

Until the first major release, target clients and servers built from the
same revision. Change both ends together. Avoid extra negotiation, alternate
wire formats, fallback paths and tests solely for mixed versions. Incidental
interoperability is fine. Keep permission checks, support for configurable
features and protection for persisted data. Revisit this policy before the
first major release.

## UI and UX changes

Implement the approved FigCraft design as drawn. Inspect the relevant frame,
component states and interaction plan before changing the UI. If you see a
gap or have an improvement in mind, explain it to the maintainer and ask for
confirmation. After approval, update the FigCraft workspace, then implement
the revised design. Compare the running UI with the approved frame before
calling the work complete. When implementation lands, keep a few scenes of the
design, move its rules to **Interaction plan** and remove the other frames.
Every scenario stays in the file only until it is built.
[After a design is built](docs/design/README.md#after-a-design-is-built)
Refer to designs by page, section and frame. Keep temporary review exports
out of Git. Select screenshots of the finished app before the final release.
Approved states that were removed stay in Git history. [FigCraft workflow](docs/design/README.md#implementing-a-design)

Keep all design work in `docs/design/Sideband workspace.figcraft`; never add
a second `.figcraft` file or a copy. Work in progress goes on a temporary page
named `Drafts · <topic> (#issues)`, whose sections move to the themed pages
when the maintainer approves; then the draft page is deleted. Build each draft
page with a replay script, and when the workspace file changed on `main`, take
that file and re-run the script instead of merging. For a review, open
the branch's workspace file in FigCraft for the maintainer and give the page,
section and frame name of each state.
[Draft pages](docs/design/README.md#one-workspace-file-and-draft-pages)
