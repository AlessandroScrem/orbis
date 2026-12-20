<div align="center">
  <img src="etc/320_orbit_logo.png" width="320" alt="Orbis logo">
<h1>Orbis - a modern Rust game engine</h1>
</div>



[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE-MIT.txt)
[![Rust Linux](https://github.com/AlessandroScrem/app/actions/workflows/rust-linux.yml/badge.svg)](https://github.com/AlessandroScrem/app/actions/workflows/rust-linux.yml)
[![Rust Windows](https://github.com/AlessandroScrem/app/actions/workflows/rust-windows.yml/badge.svg)](https://github.com/AlessandroScrem/app/actions/workflows/rust-windows.yml)
[![Rust macOS](https://github.com/AlessandroScrem/app/actions/workflows/rust-macos.yml/badge.svg)](https://github.com/AlessandroScrem/app/actions/workflows/rust-macos.yml)
[![Lines of Code](https://img.shields.io/endpoint?url=https%3A%2F%2Ftokei.kojix2.net%2Fapi%2Fbadge%2Flines%3Furl%3Dhttps%3A%2F%2Fgithub.com%2FAlessandroScrem%2Forbis.git)](https://github.com/AlessandroScrem/orbis)

# A modern 3D/2D render engine that uses wgpu 

```toml
[dependencies]
wgpu = "29"
imgui-wgpu = "0.28.0"
imgui = "0.12"
winit = "0.30.9"
legion = {version = "0.4.0", features = ["extended-tuple-impls"]}
cgmath = "0.18.0"
```


## Features

- [x] Ecs 
- [x] Phong shading
- [x] Imgui
- [x] Mesh entity
- [x] Light entity
- [x] SkyBox
- [x] IBL
- [x] PBR
- [x] Exposure
- [x] Tonemapping
- [x] Skybox selctor
- [x] xyz Axis
- [x] Docking Gui
- [x] Mesh Bounding box
- [x] Entity selection
- [x] Outline selection
- [x] Hierarchy entity
- [x] Import gltf with hierarchy
- [x] Material Editor per Submesh
- [x] Material gltf Transmission
- [x] Material gltf Volume
- [x] Material gltf Ior
- [x] Material gltf TextureTransform
- [x] Material gltf TextureCoords[0,1]
- [x] Material gltf Sheen
- [x] Environment rotation
- [x] Mesh Instance
- [x] Metarial preview
- [x] Object toggle visiblility 
- [x] Direct Light shadow
- [ ] SSAO   
- [ ] 

## Platforms
 - [x] Windows
 - [ ] Linux
 - [ ] MacOs

## Documentation

- [Asset loading](docs/asset-loading.md) — format-independent CPU preparation, dependency registration, and runtime GPU synchronization.
- [Resource IDs](docs/resource-id.md) — identity model, asset handles, GPU caches, runtime resources, and usage rules.
- [Workspace architecture](docs/workspace-architecture.md) — proposed separation of Engine, App, Platform and Launcher, including UI ownership and the phased migration plan.

## Compiling and running

```bash
git clone https://github.com/AlessandroScrem/orbis.git
cd orbis

cargo build
cargo test --workspace --lib
cargo run -p orbis --release -- -v

// run with options 
cargo run -p orbis --release -- --help
cargo run -p orbis --release -- -w<WIDTH> -h<HEIGHT> --verbose
```


## UI backends

The editor UI is rendered through a selectable backend. Choose it at launch with
`--ui-backend`:

```bash
# Dear ImGui (default; includes docking support)
cargo run -p orbis --release -- --ui-backend imgui

# egui (alternative backend; docking is not currently supported)
cargo run -p orbis --release -- --ui-backend egui

# Combine the backend option with the usual application arguments
cargo run -p orbis --release -- scene.gltf --width 1600 --height 900 --ui-backend egui
```

Available values are `imgui` and `egui`. If the option is omitted, the launcher
uses `imgui`. Docking is currently an ImGui-specific feature and is not part of
the toolkit-independent UI interface.

## Screenshots
![Hello PBR Cube](/crates/orbis-engine/assets/screenshots/hello_cube-2025-09-27.jpg?raw=true "Hello PBR cube!")

## Known issues
| Fixed    | Prioriry |              Description                                                   |
| :---:    | :---:    | :---                                                                       |
| `todo`   |   Low    | Background color is influenced by final filtering (gamma,  color filtering)|    
| `todo`   |   Low    | Environment / Skybox orientation different fromGltfViewer -90 Y            |    
| `fixed`  |   High   | Panic if click on bbox ui if no meshes in scene                            |    
| `fixed`  |   Low    | WGSL std140 / std430 uniform/storage buffer require allignemets to 16 bytes|    

