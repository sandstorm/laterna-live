# Surfaces as nodes in the Routing (2026-12-21)

The owner's concept, built: a surface is a distributor in the routing. One feed of an ME goes in, several outputs come out, each
with a section of the ME's picture. The Surfaces screen is gone; the Routing board has three columns (feeds, surfaces, outputs) and
a surface's **arrange** opens the former screen as a dialog.

## Decisions

- **The engine does not change.** It still plays routes (`Shown::Me` + `Route.section`). laterna-core has `show/surface.rs`:
  `Surface { id: SurfaceId, name, me, feed }` and `Route.surface: Option<SurfaceId>` (JSON `"surface": n`). Invariant, kept by
  `surface::normalized` when show.json is read and when a routing request comes: a route on a surface has the surface's ME and feed
  (the surface wins), a route without one has no section. The page keeps the same rule (`model/plan/surfaces.ts` `normalized`).
- **Where they live:** show.json `"surfaces"` beside `"outputs"` (left out when there are none); `ShowConfig.surfaces`; the
  switcher's `Routing.surfaces` beside `routes`; `OutputsView.surfaces` / the page's `Outputs.surfaces`. `ConfigStore::save_routes`
  and `save_for_restart` take the surfaces.
- **Requests:** `RouteRequest.surfaces` / `RoutingRequest.surfaces` are optional: none means "as they are" (the DeckLink wizard and
  the window keys change routes only). `routing::resolved` fills them in and normalizes the routes before `check`. An adjust request
  (dragging) takes sections only for outputs on a surface.
- **Never drastic.** A surface's new input or name is live. In `livePart` a surface on a new ME waits with the ME (as it is now, if it
  is there); a surface that is to go stays while an output that goes on until Apply is on it.
- **Migration:** a route with a section and no surface gets one surface per (ME, feed), called after the ME (with the feed where one
  ME gets two). Ids: `free_id` = largest + 1, also on the page (`freeSurfaceId` over applied and draft).
- **MEs renamed or removed:** surfaces follow the name (`edit_mes` → `follow_surfaces`, `surface::on_new_names`, page `changeMe`) or go
  with the ME (`removeMe`).
- **The ME's size is never changed by a surface** (owner). "fit to outputs" is gone; "side by side" places the sections next to each
  other within the ME's picture, made smaller alike where they do not fit. The size is shown read-only in the card and the dialog.
- **Routing by taps:** the selection is one key: an output's, or `surface:<id>` (`surfaceKey`). Output "route" then a feed → on
  the feed (off its surface, whole picture); then a surface card → on the surface (its section kept when it stays on the same ME).
  Surface "route" then a feed → the surface's input; the multiview is no input for a surface.
- **Colours:** an output on a surface has its own colour (index among the surface's outputs, the palette of the arrange view), on its
  card, its wire and its section. Feed → surface wires are in the ME's colour.
- **Test grid** is per surface now (`TestImages.grid`: a surface id): the outputs on that surface show the grid over the ME's picture.
- **Remove** a surface: no question asked; its outputs stay on the surface's feed, whole picture. Nothing goes off air.

## Not done

- Several pictures for one surface (projection mapping) and the grid per section stay as in surfaces-2026-12-21.md.
- Outputs are not grouped by surface in the right column; the operator orders them by the grip.
