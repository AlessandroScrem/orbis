use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_dir = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("Could not find workspace root");
    let workspace_assets = workspace_dir.join("assets");
    let engine_assets = manifest_dir.join("assets");

    println!(
        "cargo:rustc-env=ORBIS_WORKSPACE_DIR={}",
        workspace_dir.display()
    );
    copy_assets_to_target(&workspace_assets);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dest_path = out_dir.join("static_textures.rs");
    let mut output = String::new();

    let textures = [
        ("WHITE_TEXTURE", engine_assets.join("core/white.png")),
        ("BLACK_TEXTURE", engine_assets.join("core/black.png")),
        (
            "LIGHTBULB_TEXTURE",
            engine_assets.join("core/lightbulb-icon32.png"),
        ),
        (
            "NORMAL_TEXTURE",
            engine_assets.join("core/empty_normal.png"),
        ),
    ];

    for (var_name, path) in textures {
        println!("cargo:rerun-if-changed={}", path.display());

        let img = image::open(&path).expect("Failed to open image").to_rgba8();
        let (width, height) = img.dimensions();
        let data = img.into_raw();

        output.push_str(&format!(
            "const {name}_WIDTH: u32 = {w};\n",
            name = var_name,
            w = width
        ));
        output.push_str(&format!(
            "const {name}_HEIGHT: u32 = {h};\n",
            name = var_name,
            h = height
        ));
        output.push_str(&format!("const {name}: &[u8] = &[\n", name = var_name));

        for chunk in data.chunks(12) {
            output.push_str("    ");
            for byte in chunk {
                output.push_str(&format!("{}, ", byte));
            }
            output.push('\n');
        }

        output.push_str("];\n\n");
    }

    fs::write(dest_path, output).unwrap();
}

fn copy_assets_to_target(source: &Path) {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .expect("Cargo OUT_DIR is not inside target/<profile>/build/<package>/out");

    let target_assets = profile_dir.join("assets");
    let marker = target_assets.join(".orbis-assets");

    println!("cargo:rerun-if-changed={}", marker.display());

    if marker.exists() {
        return;
    }

    copy_dir_all(source, &target_assets).unwrap_or_else(|error| {
        panic!(
            "Failed to copy assets beside executable at {}: {error}",
            target_assets.display()
        )
    });

    fs::write(&marker, "ORBIS assets").unwrap();
}

fn copy_dir_all(source: &Path, destination: &Path) -> std::io::Result<()> {
    println!("cargo:rerun-if-changed={}", source.display());
    fs::create_dir_all(destination)?;

    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());

        if source_path.is_dir() {
            copy_dir_all(&source_path, &destination_path)?;
        } else {
            println!("cargo:rerun-if-changed={}", source_path.display());
            fs::copy(source_path, destination_path)?;
        }
    }

    Ok(())
}
