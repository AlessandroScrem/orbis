# Asset loading pipeline

Importers prepare CPU-side assets without modifying the runtime asset store or creating GPU resources. Every importer returns the same `LoadedScene` representation; only source-file parsing is format-specific.

## Flow

```mermaid
flowchart TD
    A["glTF loader"] --> P["LoadedScene"]
    B["OBJ loader"] --> P
    P --> R["AssetStore::register"]
    R --> I["Remap prepared IDs to global IDs"]
    I --> S["Spawn ECS scene"]
    S --> U["Runtime::sync_gpu_assets"]
    U --> GPU["GPU resources"]
```

## Responsibilities

- **Format loaders** parse source data and build a `LoadedScene` payload. They translate source-specific hierarchy data into the common `LoadedNode` representation.
- **LoadedScene** is the format-independent payload passed from an importer to scene spawning. It contains the common node hierarchy, `LoadedMeshId` references, and isolated CPU assets. Dropping it discards an import that was never registered.
- **PreparedAssets** is an implementation detail owned by `LoadedScene`; it is not a second payload that loaders or scene code need to manage.
- **AssetStore::register** is format-independent. It transfers textures, materials, and meshes in dependency order, remaps references to global IDs, and returns global mesh references for scene creation.
- **Scene spawning** transfers mesh references to ECS entities. It does not parse source files or create GPU resources.
- **Runtime::sync_gpu_assets** remains responsible for creating and uploading GPU resources from asset events.

## Texture identity

The glTF importer resolves texture references before creating materials. Its lookup key is the pair `(source texture index, TextureUsage)`: one source texture used in different material slots may require different GPU formats, while repeated references with the same usage reuse the same prepared texture ID.

This source identity is local to the glTF document. `LoadedMeshId` and the prepared store IDs are local to one `LoadedScene`. `AssetStore::register` remaps them to global runtime IDs.
