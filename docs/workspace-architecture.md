# Proposed Workspace Architecture

## Status

This document describes the **target architecture** and tracks the phased separation of the application from the engine. It is both the architectural reference and a record of the implementation progress; it is not an instruction to perform the whole migration in one change.

The application and platform crate extraction is implemented. The remaining work is public API hardening, documentation alignment and final workspace validation.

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

- renderer-facing scene data contracts and reusable scene/asset primitives (application ECS implementations remain application-owned);
- scene primitives and reusable scene functionality;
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

The launcher is allowed to know all three layers because its job is wiring them together. It should contain little or no domain logic.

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

Owned by `orbis-app`. It defines what the user sees and what interactions mean:

- editor layout and panels;
- hierarchy, inspector, menus and settings;
- application-specific UI state;
- conversion of user interactions into application commands;
- presentation of application data.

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

- ImGui platform/renderer integration where appropriate;
- GPU buffers and textures used by UI rendering;
- conversion/submission of UI draw data;
- UI render pass and presentation.

The backend renders UI data; it does not define editor panels or decide what an interaction does.

The exact placement of ImGui context and platform integration will be decided during the UI migration. The architectural boundary must remain valid even if the underlying UI library changes.

## Frame lifecycle

The launcher coordinates platform events, application updates and engine rendering. A conceptual frame is:

```text
Platform event
    -> input/event translation
    -> application event handling
    -> application update (ECS and domain state)
    -> application UI composition
    -> engine asset/GPU synchronization
    -> renderer frame preparation and render passes
    -> UI rendering
    -> present
```

In the current implementation, `orbis-platform` forwards native events to the UI adapter and translates input into neutral events. The engine forwards input facts to `orbis-app`; the app updates domain/ECS state and services editor queries; the UI frontend builds draw data; the engine synchronizes GPU assets, renders and presents. UI behavior never performs GPU synchronization directly.

The engine owns rendering and GPU resource lifecycle. The application owns application state and decides what should change. The launcher coordinates their lifecycle without becoming a place for domain logic.

## Ownership boundaries

| Concern | Owner | Notes |
| --- | --- | --- |
| ECS infrastructure and reusable engine systems | Engine | Application registers/uses application-specific systems |
| Application components and domain systems | App | Not part of the generic engine |
| Scene primitives and reusable scene operations | Engine | App owns scene setup and editor workflows |
| CPU asset IDs, AssetStore and dependencies | Engine | No GPU objects in the CPU asset store |
| GPU assets, caches and synchronization | Engine | Hidden behind engine/renderer APIs |
| Render graph, passes and pipelines | Engine | No editor-specific decisions |
| Window and native events | Platform | Exposes capabilities/events, not app behavior |
| Input interpretation | Shared boundary | Platform acquires input; App assigns application meaning |
| Editor panels and commands | App | Frontend and command semantics |
| UI GPU rendering | Engine | Backend only |
| CLI and application composition | Launcher | Entry point and dependency wiring |

## Migration plan

The architecture will be implemented in small pull requests. Each phase should leave the workspace buildable and behavior unchanged unless a behavior change is explicitly part of that phase.

1. **Architecture documentation** — record the target workspace, dependency rules, ownership boundaries and migration sequence. No Rust code movement.
2. **Application boundary** — identify and move application/domain/editor responsibilities out of engine modules; define the narrow application-facing engine API.
3. **UI separation** — move editor UI composition and interaction logic into the application; keep only UI rendering integration in the engine; replace direct runtime/GPU access with explicit data and command contracts.
4. **Runtime and platform separation** — isolate windowing, native events and input acquisition; make the launcher the composition root and clarify frame orchestration.
5. **Engine API hardening** — reduce public implementation exposure, remove reverse dependencies and verify that the engine can be built/tested without the editor.
6. **Validation and cleanup** — update examples, tests, documentation and CI commands for the final workspace.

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
- editor UI composition and command handling are application-owned;
- UI rendering is the only UI responsibility retained by the engine;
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
- Engine requests remain behind `EngineRequestSink`; the engine's request queue is private to the lifecycle coordinator. The platform-neutral `InputFrame` and `PlatformEvent` contracts are the only lifecycle input facts passed to the application.

The AssetStore review confirms that external code can read assets through typed stores (`get`, `iter`, `len`, `is_empty`) while insert/remove operations remain internal to the store/AssetStore implementation. Public AssetStore operations cover application needs such as texture/IBL creation, scene registration, reference retention/release and material updates. Linux CI on commit `190c711` passed both workspace build and tests; Windows/macOS jobs are intentionally skipped by the Linux-only PR workflow.

## Boundary contract: decisions for the first extraction

The following rules constrain the implementation of the application boundary. They intentionally describe ownership and data flow rather than prematurely fixing public Rust type names.

### 1. Separate event ownership

- Domain events and their queue/dispatch belong to the application.
- Runtime events and runtime requests belong to the engine/platform boundary.
- Engine input handling must not construct application domain events. It should expose input facts or neutral interaction data; the application interprets those facts and updates its own state.
- The application may request engine operations through an explicit command/result boundary. The engine must not send application domain events.
- A shared event bus must not contain both application domain events and engine runtime events.

In particular, resize, close, dropped-file and window-title handling are runtime/platform concerns. Camera orbit/pan/zoom and selection semantics are application concerns, even when their raw input originates in the platform.

### 2. Keep editor services application-owned

Editor commands, queries, DTOs, revisions and panel state belong to the application. The engine may provide rendering facilities needed by the UI, but it must not require an `EditorBackend` implementation or process editor commands.

The launcher or application composition layer will connect the editor frontend to application command/query handlers. The engine runtime will receive only the UI rendering output it needs to render.

### 3. Replace the aggregate render-data contract

The current `AppRenderData` is not a suitable public boundary: it combines app state with renderer implementation types and engine-owned asset storage.

The replacement must be split by responsibility:

- Application-owned scene/domain state remains private to the application.
- The engine owns extraction of renderer-facing objects from engine scene/ECS data, or exposes a narrow scene submission API for the application to use.
- The renderer consumes an engine-owned frame input/snapshot. It must not query application state or know editor selection/domain types.
- Selection highlighting and debug visualization must be expressed as renderer-facing data, not by exposing a Legion `Entity` or the application's `Globals` object to the renderer.
- CPU asset registration remains an engine capability; GPU synchronization remains engine-owned. The application should not receive GPU cache/manager references.

Before choosing the exact snapshot representation, inspect the existing scene-to-`RenderObjects` extraction path and identify which data is truly reusable engine scene data versus editor-only state. Do not introduce a second copy of scene or asset data merely to satisfy the interface.

### 4. Make application composition explicit

The engine does not instantiate a concrete application. The launcher constructs `App` and passes it to `Engine`. The engine-facing `Application` trait contains lifecycle hooks and neutral platform/input facts plus renderer-facing frame data (`RenderFrameInput`); it does not mention `DomainEvent`, editor services, Legion entities, `GpuManager` or UI panel types. `RenderObjects` is a renderer DTO, not an application-domain model.

The concrete API will be introduced only after the scene extraction and event ownership have been traced end-to-end. This avoids freezing a misleading abstraction that would immediately need to be broken during the crate split.

## Implementation sequence and remaining work

The initial extraction sequence is now implemented:

1. Scene-to-render extraction produces plain renderer-facing data and opaque object IDs.
2. Domain event dispatch, editor commands/queries, DTOs and editor communication are owned by `orbis-app`.
3. Platform input is translated into neutral input facts; application-to-engine work uses `EngineRequestSink`.
4. The lifecycle coordinator accepts an application supplied by the launcher.
5. `orbis-app`, `orbis-platform` and the editor UI are separate workspace crates with one-way dependencies.

The remaining work is a final review of AssetStore's public mutation boundary, removal of stale documentation and verification that the final PR head remains green. The current Linux workspace build and test suite are green. Any behavior changes must remain isolated and tested separately.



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

The application/platform extraction is implemented as separate crates. `orbis-app` owns the concrete App, Legion ECS, camera/global state, scene and render extraction, and editor protocol. `orbis-platform` owns Winit and ImGui platform integration. `orbis-engine` has no App, editor protocol, Legion or Winit dependency; its UI frontend and lifecycle contracts are platform-neutral. The remaining boundary work is to review and narrow the public AssetStore/store surface and validate the full workspace.
