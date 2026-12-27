# Artifacts in Rune: proposal

Status: for discussion. Nothing here is implemented.

The `artifacts` branch of krad-ade (joordih/krad-ade#55) paints agent-made artifacts with atria on
GPUI. This compares that with what opencode does on Rune and proposes how to bring artifacts here.

## What opencode does

`anomalyco/opencode-rune` is archived. The code continues in `anomalyco/opencode`, under
`packages/desktop`, with an MIT license. It has two separate systems.

**`ui` fences in a reply (`rune-parts`, native).** The agent calls no tool: it writes an indented
outline inside its reply, and Rune paints it while it streams, one whole line at a time.

```text
row
  box Before
    item {risk} Parser · fails
  arrow
  box After
    item {done} Parser · landed
```

- A closed catalog of 18 parts. Colour comes only from tone words such as `{done}` or `{risk}`.
- The parser, the checker and the skill that teaches agents the syntax share that catalog.
- No charts, tables, versions or actions. Buttons and fields are drawings.

**Published artifacts (HTML).** The agent publishes files or a folder with a tool. They open as
`artifact://<id>/` in a Chromium (CEF) sidecar, downloaded on first use. Each preview has its own
random origin and a strict CSP that only allows requests to that origin.

## Compared with atria

| | `ui` fence | HTML in CEF | atria |
|---|---|---|---|
| Painted natively | Yes | No | Yes |
| Charts and tables | No | Yes | Yes |
| Actions sent back to the chat | No | None found | Yes |
| Versions | No | None found | Yes |
| Cost to add here | Low | Very high | Medium |

## What can be reused

| Piece | State |
|---|---|
| `a2ui-core`, `a2ui-llm` | Do not depend on GPUI. Validation, tools and prompt can be used as they are. |
| `a2ui-gpui` | About 6,000 lines tied to GPUI. Needs a Rune counterpart. |
| `artifacts` branch of krad-ade | Domain, protocol, store, runtime and MCP can be ported by hand. The runtime has been restructured since, so it is not a cherry-pick. |
| `rune-parts` | Passes `cargo check` against the Rune revision pinned here. |

## Proposal

1. **`ui` fences.** Copy `rune-parts` into `krad-rune` as a module, keeping its MIT notice, and paint
   the fence from `Look::block` in `ui/markdown/view.rs`. Agents need to be told the syntax.
2. **Artifacts with atria.** Port the parts without interface and add an `a2ui-rune` crate to the
   atria repository. An artifact has a card in the chat and opens in a tab of the side panel.
3. **No HTML artifacts.** A CEF sidecar is a project of its own, and atria exists to avoid a webview.

Steps 1 and 2 are independent. Step 1 is smaller and shows results first; step 2 is what matches
krad-ade.

## To decide

- Start with step 1, or go straight to step 2?
- Does `a2ui-rune` belong in the atria repository? It would have to pin the same Rune revision as
  this workspace, and both would move together.
- Are `a2ui-core`, `a2ui-llm` and `a2ui-rune` accepted as new dependencies?
