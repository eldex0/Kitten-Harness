use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ExtendedColorType, imageops::FilterType};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SOURCE: &str = "assets/kitten-harness.png";
    println!("cargo:rerun-if-changed={SOURCE}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let original = image::open(SOURCE)?;
    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let pixels = original
            .resize_exact(size, size, FilterType::Lanczos3)
            .into_rgba8();
        if size == 256 {
            fs::write(out.join("icon-256.rgba"), pixels.as_raw())?;
        }
        frames.push(IcoFrame::as_png(
            &pixels,
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    if env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        let path = out.join("kitten-harness.ico");
        IcoEncoder::new(fs::File::create(&path)?).encode_images(&frames)?;
        winresource::WindowsResource::new()
            .set_icon(&path.to_string_lossy().replace('\\', "/"))
            .set("ProductName", "Kitten Harness")
            .set("FileDescription", "Kitten Harness")
            .compile()?;
    }
    Ok(())
}
