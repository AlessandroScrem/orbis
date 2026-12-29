# Proposed Workspace Architecture

## Status

This document describes the **target architecture** and tracks the phased separation of the application from the engine. It is both the architectural reference and a record of the implementation progress; it is not an instruction to perform the whole migration in one change.

The application, editor UI and platform crate extraction is implemented. Engine API hardening is complete; final workspace validation remains.

## Goals

The workspace should support more than one application using Orbis Engine (for example, the current editor/viewer and a future game) without requiring application-specific code to live in the engine.

The central dependency rule is:

> Applications use the engine. The engine does not know which application is using it.

The separation is about ownership and dependencies, not merely moving files into different directories.

## Target workspace

The proposed workspace keeps a small number of focused crates:

```text
orbis/
├── Cargo.toml
├── crates/
│   ├── orbis-engine/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── core/
│   │       ├── scene/
│   │       ├── assets/
│   │       ├── gpu/
│   │       ├── renderer/
│   │       ├── resources/
│   │       └── runtime/
│   │
│   ├── orbis-platform/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── window/
│   │       ├── events/
│   │       └── input/
│   │
│   ├── orbis-app/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── application/
│   │       ├── domain/
│   │       ├── scene/
│   │       ├── systems/
│   │       ├── editor/
│   │       └── ui/
│   │
│   ├── orbis-editor-ui/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── ui/
│   │
│   └── orbis-launcher/
│       ├── Cargo.toml
│       └── src/
│           └── main.rs
│
└── docs/
```

This is a logical target, not a requirement that every directory become a separate module immediately. Modules should be introduced when they establish a useful boundary.

### `orbis-engine`

The reusable engine library. It owns engine capabilities and implementation details:

- renderer-facing scene data contracts and reusable scene/asset primitives;
- CPU asset identity, storage and dependency management;
- GPU context/resources, GPU caches and synchronization;
- renderer, render graph, render passes and presentation;
- frame-level coordination that is independent of a particular application;
- the UI rendering backend required to submit UI draw data to the GPU.

The engine may expose a small public API, but its internal managers and implementation modules should remain private where possible.

The CPU `AssetStore` remains distinct from GPU resource storage. Asset registration and dependency ownership are engine/core concerns; GPU upload, caching and release are renderer/backend concerns.

### `orbis-platform`

The platform integration layer owns operating-system-facing concerns:

- window and event-loop creation;
- native window events and resize notifications;
- keyboard and mouse input acquisition;
- translation of platform events into platform-neutral input/event data;
- platform-specific details required to create and present a rendering surface.

It must not own editor behavior, scene semantics, selection rules or application state.

The platform crate should not become a second runtime. Its job is to adapt the operating system to the interfaces used by the launcher and engine.

### `orbis-app`

The application library owns the behavior and state of one concrete application:

- application lifecycle and state;
- application-specific ECS components and systems;
- editor workflows, selection, inspection and editor command/query protocol;
- scene setup and application-level scene loading policy;
- domain events and commands;
- application-level UI state and the contracts consumed by the editor frontend;
- application-specific settings and interaction logic.

The application may use the engine's public API, but it must not reach into renderer internals or manipulate GPU managers directly.

A different application should be able to use `orbis-engine` without depending on `orbis-app`.

### `orbis-editor-ui`

The editor presentation crate owns ImGui panels, menus, inspectors and editor-specific visual composition. It consumes the editor protocol from `orbis-app` and implements the engine's UI frontend contract. It does not own application domain state or Winit event-loop integration.

### `orbis-launcher`

The executable and composition root. It creates the platform, engine and application, connects them, parses command-line options and starts the event loop.

The launcher is allowed to know all workspace layers because its job is wiring them together. It should contain little or no domain logic.

## Dependency direction

The intended dependency graph is:

```mermaid
flowchart TD
    L[orbis-launcher] --> A[orbis-app]
    L --> P[orbis-platform]
    L --> E[orbis-engine]
    L --> U[orbis-editor-ui]
    A --> E
    U --> A
    U --> E
    U --> P
```

The diagram represents composition rather than a requirement for a direct Rust dependency from the platform crate to the launcher. In code, the launcher owns the integration and passes platform capabilities into engine startup through narrow interfaces.

The following dependencies are forbidden:

- `orbis-engine` must not depend on `orbis-app`;
- `orbis-engine` must not contain editor-specific commands, panels or domain models;
- `orbis-platform` must not depend on application behavior;
- `orbis-app` must not depend on private GPU implementation types;
- renderer code must not query or mutate editor state.

Prefer interfaces and data passed across boundaries over references to concrete implementation objects.

## UI architecture

The UI is split by responsibility, not by whether it uses ImGui.

### Application UI (frontend)

The application semantics are owned by `orbis-app`; visual composition is implemented by `orbis-editor-ui`.

- `orbis-app` owns editor state, the command/query protocol and the meaning of interactions.
- `orbis-editor-ui` owns editor layout, hierarchy, inspector, menus, settings presentation and conversion of UI gestures into application commands.

The frontend must not access `GpuContext`, `GpuManager`, `GpuCache`, `PipelineManager`, render-graph internals or GPU resources.

### UI contract

The application and UI frontend communicate with application-owned data and commands. The intended direction is:

```text
Application state
    -> UI snapshot / view data
    -> UI frontend

User interaction
    -> application command
    -> application/domain handler
    -> application state
```

Names such as `UiSnapshot`, `UiCommand` and `UiEvent` are illustrative contracts, not types that must be introduced verbatim in the first phase.

The contract should be explicit and independent of GPU implementation details. The application owns the meaning and handling of its commands.

### UI rendering backend

Owned by `orbis-engine` because it is an integration with the renderer:

- GPU buffers and textures used by UI rendering;
- conversion/submission of UI draw data;
- UI render pass and presentation.

The backend renders UI data; it does not define editor panels or decide what an interaction does.

The engine's `UiFrontend` contract accepts draw data without Winit types. The Winit event adapter and ImGui platform integration are implemented outside the engine, in the platform/editor-UI integration.

## Frame lifecycle

The launcher coordinates platform events, application updates and engine rendering. A conceptual frame is:

```text
Platform event
    -> Winit UI event forwarding + neutral input translation
    -> application input handling
    -> application update (ECS and domain state)
    -> engine asset/GPU synchronization
    -> editor query/event servicing
    -> editor UI builds draw data
    -> renderer frame preparation and render passes
    -> present
```

In the current implementation, `orbis-platform` forwards native events to the UI adapter and translates native input into neutral events. Platform lifecycle messages are consumed by the engine: it resizes the rendering surface, controls shutdown and translates relevant lifecycle consequences into narrow application callbacks (`on_viewport_resized`, `on_file_dropped`, `on_shutdown`). The application never receives the platform event enum. It interprets only application-level consequences, updates domain/ECS state and services editor queries; the UI frontend builds draw data; the engine synchronizes GPU assets, renders and presents. UI behavior never performs GPU synchronization directly.

The engine owns rendering and GPU resource lifecycle. The application owns application state and decides what should change. The launcher coordinates their lifecycle without becoming a place for domain logic.

## Ownership boundaries

| Concern | Owner | Notes |
| --- | --- | --- |
| ECS world, components and systems | App | Legion and application-specific systems are application-owned |
| Imported scene data and asset registration | Engine | App owns ECS scene state, persistence and spawn policy |
| CPU asset IDs, AssetStore and dependencies | Engine | No GPU objects in the CPU asset store |
| GPU assets, caches and synchronization | Engine | Hidden behind engine/renderer APIs |
| Render graph, passes and pipelines | Engine | No editor-specific decisions |
| Window and native events | Platform | Exposes capabilities/events, not app behavior |
| Input interpretation | Shared boundary | Platform acquires input; App assigns application meaning |
| Editor panels and visual composition | Editor UI | Consumes the app-owned editor protocol |
| Editor commands, queries and state | App | Domain semantics and service handling |
| UI GPU rendering | Engine | Draw-data rendering backend only |
| CLI and application composition | Launcher | Entry point and dependency wiring |

## Migration plan

The architecture will be implemented in small pull requests. Each phase should leave the workspace buildable and behavior unchanged unless a behavior change is explicitly part of that phase.

1. **Architecture documentation** — complete.
2. **Application boundary** — complete: `orbis-app` owns App, domain/editor workflows, ECS, scene policy and render extraction.
3. **UI separation** — complete: `orbis-editor-ui` owns visual composition; app owns command/query semantics; engine retains only the UI draw-data rendering contract.
4. **Runtime and platform separation** — complete: `orbis-platform` owns Winit lifecycle, native events and input translation; launcher composes the crates.
5. **Engine API hardening** — complete: the implementation module is crate-private, typed stores are re-exported from `orbis_engine::assets`, and store mutation remains coordinated by `AssetStore`.
6. **Validation and cleanup** — complete: the hardened API and documentation have passed the complete Linux workspace build and tests.

The order may be adjusted if code dependencies require it, but the dependency rules above remain the acceptance criteria.

## Non-goals for the first phases

- No renderer rewrite or render-graph redesign.
- No immediate switch to a multi-threaded renderer.
- No change to the ECS library solely for this separation.
- No large-scale public API redesign before current ownership boundaries are understood.
- No unnecessary crate-per-module split.
- No application behavior changes hidden inside structural commits.

## Acceptance criteria

The separation is successful when:

- an application can use the engine without importing editor-specific code;
- engine code has no dependency on the application crate or its domain types;
- editor UI composition lives in `orbis-editor-ui`, while command/query semantics remain in `orbis-app`;
- UI draw-data rendering is the only UI responsibility retained by the engine;
- application code cannot directly mutate GPU managers or renderer internals;
- platform/windowing code contains no application-specific behavior;
- the launcher is the only composition root;
- the workspace remains testable and buildable after each migration phase.

## Current implementation findings

The application and platform crates have now been extracted as real workspace members. The dependency direction is one-way: launcher composes application, editor UI, platform and engine; application depends on engine; editor UI depends on application and engine; platform depends on engine.

- `orbis-app` owns the concrete `App`, domain-event queue and dispatch, camera/global state, Legion world and systems, scene persistence/spawning, render-object extraction, editor commands/queries/DTOs and editor communication channels.
- `orbis-editor-ui` consumes the application-owned editor protocol and implements the engine's UI frontend contract. It does not expose Winit types through the engine API.
- `orbis-platform` owns Winit event-loop/window creation, native input translation and ImGui platform event forwarding. It creates the UI frontend and drives the engine lifecycle.
- `orbis-engine` owns asset storage/import data, GPU resources, renderer and runtime coordination. It no longer contains the concrete App, editor protocol, application ECS, camera/global state, Legion dependency or Winit dependency.
- Imported `LoadedScene` data now uses engine-neutral `LoadedTransform` values rather than application ECS components. The application converts those values into its own `TransformComponent` when spawning a scene.
- The application submits renderer-facing `RenderFrameInput` values with extracted `RenderObjects`, camera frame values and an opaque selected-object ID. The renderer does not query Legion or receive application ECS entities.
- Engine requests remain behind `EngineRequestSink`; the engine's request queue is private to the lifecycle coordinator. `InputFrame` and narrow application lifecycle callbacks are the only platform-derived facts exposed to the application; the `PlatformEvent` enum is confined to the platform-to-engine boundary.

The AssetStore review now keeps the implementation module crate-private and re-exports `AssetStore` plus the typed stores from `orbis_engine::assets`. External code can query stores through `get`, `iter`, `len` and `is_empty`; per-asset insertion/removal remains internal and lifetime/dependency changes go through `AssetStore`. Public AssetStore operations cover application needs such as texture/IBL creation, scene registration, reference retention/release and material updates. Linux CI on the current PR head `aa5c62bc` passed both the workspace build and all tests. Windows/macOS jobs are intentionally skipped by the Linux-only PR workflow.

## Boundary contract: decisions for the first extraction

The following rules constrain the implementation of the application boundary. They intentionally describe ownership and data flow rather than prematurely fixing public Rust type names.

### 1. Separate event ownership

- Domain events and their queue/dispatch belong to the application.
- Runtime events and runtime requests belong to the engine/platform boundary.
- Engine input handling must not construct application domain events. It should expose input facts or neutral interaction data; the application interprets those facts and updates its own state.
- The application may request engine operations through an explicit command/result boundary. The engine must not send application domain events.
- A shared event bus must not contain both application domain events and engine runtime events.

In particular, native resize, close, dropped-file event acquisition and window-title application are platform/runtime concerns. The engine consumes those platform events and owns surface resizing and exit state. It may notify the application through narrow, platform-neutral lifecycle callbacks when application state must react (for example, updating camera aspect, applying file-import policy, or saving settings before shutdown); the application must not receive or interpret the platform event enum. Camera orbit/pan/zoom and selection semantics remain application concerns, even when their raw input originates in the platform.

### 2. Keep editor services application-owned

Editor commands, queries, DTOs, revisions and panel state belong to the application. The engine may provide rendering facilities needed by the UI, but it must not require an `EditorBackend` implementation or process editor commands.

The launcher or application composition layer will connect the editor frontend to application command/query handlers. The engine runtime will receive only the UI rendering output it needs to render.

### 3. Replace the aggregate render-data contract

The former aggregate `AppRenderData` contract has been replaced. The implemented boundary is:

- Application-owned scene/domain state and Legion ECS remain private to `orbis-app`.
- `orbis-app` extracts renderer-facing objects into `RenderObjects`; it does not expose Legion entities or application component types.
- The engine consumes `RenderFrameInput`, `CameraFrame` and `RenderSettings` as renderer-facing data. The renderer does not query application state or know editor selection/domain types.
- Selection highlighting and debug visualization use opaque numeric object IDs, not Legion entities or the application's `Globals`.
- CPU asset registration remains an engine capability; GPU synchronization remains engine-owned. The application receives no GPU cache/manager references.

### 4. Make application composition explicit

The engine does not instantiate a concrete application. The launcher constructs `App` and passes it to `Engine`. The engine-facing `Application` trait exposes lifecycle hooks, neutral input/platform events and renderer-facing frame data (`RenderFrameInput`). It does not expose domain events, editor services, Legion entities, GPU managers or UI panel types. `RenderObjects` is a renderer DTO, not an application-domain model.

## Implementation sequence and remaining work

The initial extraction sequence is now implemented:

1. Scene-to-render extraction produces plain renderer-facing data and opaque object IDs.
2. Domain event dispatch, editor commands/queries, DTOs and editor communication are owned by `orbis-app`.
3. Platform input is translated into neutral input facts; application-to-engine work uses `EngineRequestSink`.
4. The lifecycle coordinator accepts an application supplied by the launcher.
5. `orbis-app`, `orbis-platform` and `orbis-editor-ui` are separate workspace crates with one-way dependencies.

The AssetStore public boundary has been reviewed and narrowed. The API/documentation cleanup has passed the final CI run. Any future behavior changes should remain isolated and tested separately.



### 5. Separate ECS extraction from renderer input

The extraction policy belongs to `orbis-app`, because it depends on application-owned ECS components and inherited-visibility rules. The renderer remains an engine capability and consumes only plain renderer-facing values.

- `orbis-app` owns the Legion `World`, ECS components/systems, scene hierarchy, global transforms and render-object extraction.
- `RenderObjects` contains plain mesh/light/bounds data and opaque `RenderObjectId` values. It does not contain Legion entities or application component types.
- `FrameBuilder` batches mesh/material IDs, creates instances, light uniforms and debug lines. It does not query ECS or receive application `Globals`.
- Picking/highlighting uses the opaque numeric ID. The application owns the mapping between that ID and its Legion entities.
- Renderer configuration and camera input are passed as engine-owned frame values (`RenderSettings` and `CameraFrame`), not as application settings or camera objects.

The data flow is now:

```text
App World + App ECS components/systems
    -> App scene extraction
    -> RenderObjects + CameraFrame + RenderSettings
    -> Engine FrameBuilder / FrameData
    -> SceneRenderer
```

The CPU `AssetStore` remains an engine capability. Mesh/material IDs cross the boundary as typed handles; the application does not own GPU caches or renderer internals.

### Render extraction implementation status

The scene extraction and renderer-input boundary are implemented in the current branch:

- Application-side `app::render_extraction` reads the Legion world and application components, including inherited visibility.
- Renderer-facing `RenderObjects` contains plain mesh/light/bounds data and an opaque `RenderObjectId`; renderer modules no longer query ECS or import application components.
- `FrameBuilder` consumes those render-facing values and no longer accepts `Globals`.
- Picking/highlighting frame tasks and shadow selection use the opaque numeric ID rather than `legion::Entity`.
- Tests cover mesh/light/bounds extraction and inherited hidden state.
- `RenderFrameInput` now lives in the renderer module and contains the renderer-facing scene data, camera matrices/position and opaque selected-object ID. The CPU `AssetStore` is passed separately to frame preparation rather than being embedded in the frame snapshot.

The application/platform extraction is implemented as separate crates. `orbis-app` owns the concrete App, Legion ECS, camera/global state, scene and render extraction, and editor protocol. `orbis-editor-ui` owns editor panels and visual composition. `orbis-platform` owns Winit and forwards native events to the UI adapter. `orbis-engine` has no App, editor protocol, Legion or Winit dependency; its UI frontend and lifecycle contracts are platform-neutral. The AssetStore API review is complete, and the full Linux workspace validation is green.
