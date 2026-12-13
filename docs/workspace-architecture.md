# Proposed Workspace Architecture

## Status

This document describes the **target architecture** for the phased separation of the application from the engine. It is an architectural proposal, not a description of the current code layout and not an instruction to perform the whole migration in one change.

The first refactor phase is documentation-only. Later phases will move responsibilities incrementally while keeping the workspace buildable.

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

- ECS integration and engine-level systems/utilities;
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
- editor workflows, selection and inspection;
- scene setup and application-level scene loading policy;
- domain events and commands;
- editor panels, menus, inspectors and other UI composition;
- application-specific settings and interaction logic.

The application may use the engine's public API, but it must not reach into renderer internals or manipulate GPU managers directly.

A different application should be able to use `orbis-engine` without depending on `orbis-app`.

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
    A --> E
    P --> L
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

The exact order of UI composition and rendering preparation may be refined during implementation. The invariant is that application update and UI behavior do not directly perform GPU synchronization or rendering.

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
