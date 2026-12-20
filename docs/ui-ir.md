# ORBIS UI intermediate representation

## Goal

The editor should describe the interface in terms of semantic widgets and
relationships. A toolkit backend owns placement, hit testing, hover, focus,
tooltips, and native widget details.

The IR must not encode a sequence of toolkit calls. In particular, it must not
contain operations equivalent to `same_line`, `is_item_hovered`, or
begin/end pairs.

## First slice

`orbis-ui::UiTree` is a frame description composed of `UiNode` values.
Nodes have stable `WidgetId` identities, semantic kinds, and child nodes.
Interactive controls refer to application-defined `UiActionId` values.
Backends report semantic `UiInteraction` values after rendering.

The first slice intentionally coexists with the existing immediate-mode
`Ui` trait. Existing panels continue to work while the IR model and backend
contract are reviewed and extended.

## Ownership rules

- `orbis-editor-ui` owns the tree composition and maps application state to
  semantic widget values and action IDs.
- `orbis-ui` owns the toolkit-independent IR types and interaction vocabulary.
- A concrete backend owns layout, native widget state, hover/focus handling,
  tooltips, hit testing, and conversion to native toolkit calls.
- The application handles returned actions and value changes. It must not
  query the last submitted widget to discover hover or click state.
- GPU texture handles remain opaque `UiTextureId` values.

## Migration status

- The Entity List is described by IR nodes, including its hierarchy, toolbar,
  row actions, context menus, selection, and expansion state.
- The Properties inspector uses IR for entity name, transform, mesh,
  bounding-box, and light controls. Transform edit boundaries are translated
  into application commands so undo grouping remains independent of ImGui.
- The light shadow-map preview is represented by an opaque `UiTextureId` image node.
- Material editing is described by IR controls, including base/emissive colors,
  scalar factors, alpha mode, texture-slot assignment and enablement, UV
  transforms, transmission, volume, IOR, and sheen. Value changes are translated
  into `MaterialCommand::Update`; the legacy material renderer has been removed.
- Settings is described by IR nodes for resource statistics, frame statistics, renderer toggles, exposure, IBL intensity, environment rotation, debug and tonemapping modes, IBL selection/loading, shadow-map preview, and camera controls. Value changes and actions are translated into editor commands.
- The menu bar is represented by semantic menu-bar/menu/menu-item nodes, including nested Recent Files.
- Viewport Ctrl-drag picking is represented by a `RegionSelection` node and emits a `RegionSelected` interaction.

## Next migration steps

1. Add deterministic headless interaction tests for the migrated panels,
   including material edits and texture-slot selection.
2. Remove the mixed immediate-mode callback from the Engine/Runtime frame path
   once no legacy application UI consumer remains.
3. Remove the remaining immediate-mode contract and backend methods when no
   internal consumer needs them.
4. Implement a second toolkit backend to validate the abstraction.

The editor composition, editor session, and `PlatformUi` contract now exchange
only `UiTree` and `UiInteraction`. The Engine still uses an internal mixed-frame
adapter to keep the ImGui frame lifecycle intact during this transition; the
immediate-mode `Ui` trait remains available to legacy Engine consumers.

The IR is not intended to model every native toolkit feature. Backend-specific
custom drawing remains an explicit escape hatch rather than becoming part of
the common widget vocabulary.


## Editable controls

The IR can describe editable text, scalar and vector drags, sliders, color
editors, and indexed option lists. Backends translate edits into
`UiInteraction::ValueChanged` values (`Text`, `F32`, `Vec2`, `Vec3`,
`Vec4`, or `Index`). Editable widgets also report `EditStarted` and
`EditFinished` around a user edit. Applications can use these boundaries to
group undoable operations (for example, one transform drag) without exposing
toolkit-specific activation state. Application UI code remains responsible for
validating and applying values through application commands; the backend does
not own editor state.
