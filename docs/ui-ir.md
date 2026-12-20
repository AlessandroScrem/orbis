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

The editor composition and Engine frame lifecycle use the IR directly.
The ImGui backend contains a private low-level adapter used only to interpret
semantic nodes; application code does not receive an immediate-mode UI object.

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
- The menu bar is represented by semantic menu-bar/menu/menu-item nodes, including nested Recent Files. Undo, Redo, and Show Stats remain visible but disabled because the application command model does not yet provide those actions.
- Viewport Ctrl-drag picking is represented by a `RegionSelection` node and emits a `RegionSelected` interaction.

## Second backend feasibility

A visual backend based on egui is compatible with the current renderer stack:
`egui-wgpu 0.34.2` targets `wgpu 29.0.1`. Its native WGPU texture
registration API, however, requires `Rgba8Unorm` textures. ORBIS currently
renders the material preview into `Rgba16Float`, and sampled assets may also
use sRGB or floating-point formats.

The backend must not silently reinterpret those textures or make the editor
depend on egui. Before enabling a second backend for the full editor, provide
an explicit display-texture path that converts engine-owned preview resources
to a backend-compatible presentation format, or define a backend-neutral
texture capability/conversion contract. Keep the existing opaque
`UiTextureId` boundary.

This is a concrete compatibility requirement, not a reason to weaken the IR or
change the material preview's HDR render target.

### UI texture presentation contract

The Engine should own a presentation layer between renderer resources and
`UiWgpuBackend`. A backend must receive presentation textures rather than
assuming that arbitrary renderer textures are directly displayable.

- `UiTextureId` remains the only texture handle exposed to the IR and editor.
- The Engine retains the source texture and creates/updates a display resource
  in a backend-compatible format. The original GPU resource remains unchanged.
- Conversion is selected from the source's meaning, not only its byte format:
  color assets preserve their color-space interpretation, HDR previews are
  tone-mapped for display, and shadow/depth visualizations use an explicit
  visualization mapping.
- Unsupported source kinds (for example integer picking buffers) are not
  exposed as ordinary UI images.
- The presentation resource follows the source resource's lifetime and
  revision. Replacing or removing a source updates or unregisters its
  `UiTextureId` without leaking the previous display allocation.

This keeps format conversion, tone mapping, and resource lifetime in Engine;
neither the editor composition nor a toolkit backend needs to know renderer
formats or perform renderer-specific conversions.

Material previews use a separate `Rgba8Unorm` display target. The HDR
`Rgba16Float` render target remains unchanged; an Engine-owned fullscreen pass
applies ACES tone mapping into the display target. The existing shadow-map
visualization is already `Rgba8Unorm`.

The Engine now also owns a format-aware asset presentation path:
- `Rgba8` assets can be registered directly.
- `Srgba8` assets are sampled with their sRGB interpretation and copied into
  an `Rgba8Unorm` display texture.
- `Rgbaf16` and `Rgbaf32` assets are tone-mapped with ACES and encoded for
  display into `Rgba8Unorm`.
- Integer pick buffers and depth resources are not registered as ordinary
  color images. The shadow map is exposed through its dedicated RGBA8
  visualization instead.

Presentation textures are cached by source texture/view identity. Replacing or
removing a source updates or unregisters the same opaque `UiTextureId` without
recreating unchanged display resources each frame.

## Second backend implementation

The workspace now contains `orbis-ui-egui`, an independent egui + egui-wgpu
implementation of `UiBackend`, `UiIrBackend`, and `UiWgpuBackend`. The
launcher can select it with `--ui-backend egui`; ImGui remains the default
(`--ui-backend imgui`). Both backends consume the same `UiTree` and return
the same `UiInteraction` vocabulary. The egui crate does not depend on
`orbis-editor-ui`, `orbis-engine`, or ImGui.

The first egui implementation covers the current IR node set, including
panels, menu bars, nested menus, toolbars, tree nodes, context menus, editing
controls, region selection, and images. It intentionally does not try to
recreate ImGui docking: docking is a toolkit-specific feature, not part of the
shared IR contract.

egui-wgpu 0.34.2 is pinned because it uses wgpu 29.0.1, matching ORBIS. Its
native texture registration accepts only `Rgba8Unorm`; the backend therefore
rejects other formats rather than sampling them with an invalid interpretation.
Material-preview presentation and the shadow-map visualization use
`Rgba8Unorm` and are supported. General conversion of arbitrary asset formats
remains an Engine presentation-layer task.

## Remaining validation

1. Run the application with both `--ui-backend imgui` and
   `--ui-backend egui`, checking interaction parity, viewport compositing,
   texture previews, resizing, and focus/input behavior.
2. Run a visual regression pass for panel persistence and editable controls.
   ImGui docking remains available only when using the ImGui backend.

The editor composition, editor session, and `PlatformUi` contract exchange
only `UiTree` and `UiInteraction`. The Engine builds the tree through the
native IR backend path. The mixed-frame callback, the Engine's immediate-mode
`tick_ui` entry point, and the callback-based `UiBackend::build` method have
been removed. The low-level `Ui` operations remain an implementation detail
of the ImGui interpreter, not part of the application-facing Engine API.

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
