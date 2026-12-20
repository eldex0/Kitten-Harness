use flate2::{Compression, write::DeflateEncoder};
use sha2::{Digest, Sha256};
use std::{env, fs, io::Write, path::PathBuf};

const ASSETS: &[&str] = &[
    "Kitten Harness.exe",
    "kitten.exe",
    "Lisez-moi.txt",
    "Notices.txt",
    "configs/mini.json",
    "data/demo.jsonl",
    "data/arithmetic.jsonl",
    "data/dialogue-fr.jsonl",
    "data/README.md",
    "runs/dialogue-fr/step-004000/model.safetensors",
    "runs/dialogue-fr/step-004000/state.json",
    "runs/dialogue-fr/step-004000/network.bin",
    "runs/dialogue-fr/step-004000/adam.bin",
    "runs/documents/step-006000/model.safetensors",
    "runs/documents/step-006000/state.json",
    "runs/documents/step-006000/network.bin",
    "runs/documents/step-006000/adam.bin",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-env-changed=KITTEN_SETUP_PAYLOAD");
    println!("cargo:rerun-if-changed=../kitten-harness/assets/kitten-harness.ico");
    println!("cargo:rerun-if-changed=../kitten-harness/assets/kitten-harness.png");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut list = String::from("pub const PAYLOAD: &[Asset] = &[\n");
    if let Some(directory) = env::var_os("KITTEN_SETUP_PAYLOAD") {
        let directory = PathBuf::from(directory);
        for (index, relative) in ASSETS.iter().enumerate() {
            let path = directory.join(relative);
            println!("cargo:rerun-if-changed={}", path.display());
            let bytes = fs::read(&path)?;
            let digest = format!("{:x}", Sha256::digest(&bytes));
            let packed = format!("asset-{index}.deflate");
            let mut writer =
                DeflateEncoder::new(fs::File::create(out.join(&packed))?, Compression::best());
            writer.write_all(&bytes)?;
            writer.finish()?;
            list.push_str(&format!(
                "Asset {{ path: {relative:?}, size: {}, hash: {digest:?}, bytes: include_bytes!({packed:?}) }},\n",
                bytes.len()
            ));
        }
    }
    list.push_str("];\n");
    fs::write(out.join("payload.rs"), list)?;
    if env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        let icon = image::open("../kitten-harness/assets/kitten-harness.png")?
            .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        fs::write(out.join("icon-64.rgba"), icon.as_raw())?;
        winresource::WindowsResource::new()
            .set_icon("../kitten-harness/assets/kitten-harness.ico")
            .set_manifest(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
</assembly>"#,
            )
            .set("ProductName", "Kitten Harness Setup")
            .set("FileDescription", "Installation de Kitten Harness")
            .set("CompanyName", "KittenCode")
            .compile()?;
    }
    Ok(())
}
