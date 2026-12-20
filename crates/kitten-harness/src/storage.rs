use anyhow::{Result, ensure};
use std::{fs::File, io::Read, path::Path};

pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    let info = file.metadata()?;
    ensure!(info.is_file(), "Un fichier ordinaire est requis.");
    ensure!(info.len() <= limit, "Fichier trop volumineux.");
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "Fichier trop volumineux.");
    Ok(bytes)
}

#[test]
fn bounded_read_rejects_files_over_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    std::fs::write(&file, b"{}").unwrap();
    assert_eq!(read_bounded(&file, 2).unwrap(), b"{}");
    assert!(read_bounded(&file, 1).is_err());
}
