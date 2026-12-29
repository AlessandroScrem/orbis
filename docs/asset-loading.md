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

Runtime assets are resolved by `orbis_engine::asset_path()`:

- When `ORBIS_WORKSPACE_DIR` is set, assets are loaded from `$ORBIS_WORKSPACE_DIR/assets`. The repository's `.cargo/config.toml` sets it to the workspace root for Cargo commands (including `cargo run`, `cargo test`, and release profiles); the VS Code launch configuration also sets it for direct debugger launches.
- When the variable is absent, assets are loaded from the `assets` directory beside the executable. Release packaging copies the workspace assets into that location.

The build does not copy runtime assets into Cargo's `target` directory. The build script still embeds the Engine's small built-in textures into the executable; these are separate from the runtime asset directory. Only the release packaging steps assemble the distribution asset directory. There is no fallback between the two locations.
