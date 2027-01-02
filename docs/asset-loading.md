# Asset loading pipeline

Importers decode source files into raw CPU-side vectors. They do not depend on `AssetStore`, allocate global asset IDs, or create GPU resources. Every importer returns the same format-independent `LoadedScene` representation.

## Flow

```mermaid
flowchart TD
    A["glTF loader"] --> P["LoadedScene"]
    B["OBJ loader"] --> P
    P --> R["AssetStore::register"]
    R --> I["Create global IDs and resolve dependencies"]
    I --> S["Spawn ECS scene"]
    S --> U["Runtime::sync_gpu_assets"]
    U --> GPU["GPU resources"]
```

## Responsibilities

- **Format loaders** parse source data and populate the `meshes`, `materials`, `textures`, and `nodes` vectors.
- **LoadedScene** is the temporary, format-independent CPU payload. Its typed `Loaded*Id` values refer only to entries inside that scene.
- **AssetStore::register** validates local references, creates global texture/material/mesh assets in dependency order, and returns the global mesh IDs associated with each local mesh ID.
- **Scene spawning** remaps node mesh references and transfers global mesh ownership to ECS entities. It does not parse source files or create GPU resources.
- **Runtime::sync_gpu_assets** remains responsible for creating and uploading GPU resources from asset events.

## Local references and dependencies

The local dependency chain is:

`LoadedMesh -> LoadedMaterial -> LoadedTexture`

The glTF importer first resolves source texture references, including the `TextureUsage` distinction, then stores local texture references in each loaded material. Mesh submeshes refer to local material IDs. The importer does not construct `MeshAsset`, `MaterialAsset`, or `TextureAsset` instances and never calls `AssetStore::create_*`.

During registration, AssetStore creates global IDs and translates each local reference. One source texture used with different usages remains represented by separate loaded texture entries, while repeated references with the same source texture and usage share one local ID.

## Runtime asset paths

Runtime asset paths are resolved by `asset_path()` in `orbis-app`:

- When `ORBIS_ASSETS_DIR` is set, assets are loaded relative to that directory.
- When the variable is absent, assets are loaded from the `assets` directory beside the executable.

The function is crate-private and is used by the application to resolve paths for settings, scenes, and other runtime assets. `orbis-engine` does not provide or use this path-resolution function.

The asset root is discovered once per process and cached. Each call only joins the requested relative path to that cached root; it does not query the executable location or environment again.

Persistent scene asset references (for example, model references) remain relative to the asset directory. They are resolved to filesystem paths only when the application needs to read or write the corresponding files. Paths selected outside the asset directory remain external filesystem paths.

The build does not copy runtime assets into Cargo's `target` directory. Release packaging is responsible for placing the `assets` directory beside the executable. There is no fallback between the two locations.