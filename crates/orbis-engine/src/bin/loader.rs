fn main() {
    let paths = [
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skybox/right.png"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skybox/left.png"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skybox/top.png"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skybox/bottom.png"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skybox/front.png"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skybox/back.png"),
    ];

    let start = std::time::Instant::now();
    let buffer = std::fs::read(&paths[0]).expect("unable to read file");
    let elapsed = start.elapsed();

    println!("Read {} bytes in {:?}", buffer.len(), elapsed);

    let start = std::time::Instant::now();
    let image = image::load_from_memory(&buffer).unwrap();
    println!("Read image : {:?}", image.color());

    let elapsed = start.elapsed();
    println!(
        "Read from memory{} bytes in {:?}",
        image.as_bytes().len(),
        elapsed
    );

    let start = std::time::Instant::now();
    let image = image::ImageReader::open(&paths[0])
        .unwrap()
        .decode()
        .unwrap();

    let elapsed = start.elapsed();
    println!(
        "Read fromImageReader {} bytes in {:?}",
        image.as_bytes().len(),
        elapsed
    );
}
