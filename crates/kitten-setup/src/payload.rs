use anyhow::{Context, Result, ensure};
use flate2::read::DeflateDecoder;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const RECEIPT: &str = ".kitten-setup-files.json";

pub struct Asset {
    pub path: &'static str,
    pub size: u64,
    pub hash: &'static str,
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

fn inspect(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(info) => {
            ensure!(
                !info.file_type().is_symlink(),
                "Lien symbolique refusé dans le dossier d’installation."
            );
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                const REPARSE_POINT: u32 = 0x400;
                ensure!(
                    info.file_attributes() & REPARSE_POINT == 0,
                    "Point de réanalyse refusé dans le dossier d’installation."
                );
            }
            Ok(Some(info))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn path_in(root: &Path, relative: &Path) -> Result<PathBuf> {
    inspect(root)?;
    let mut path = root.to_path_buf();
    for piece in relative.components() {
        let std::path::Component::Normal(piece) = piece else {
            anyhow::bail!("Chemin relatif d’installation invalide.");
        };
        path.push(piece);
        inspect(&path)?;
    }
    Ok(path)
}

pub fn installed(root: &Path) -> bool {
    path_in(root, Path::new(RECEIPT)).is_ok_and(|path| path.is_file())
}

fn receipt(root: &Path) -> Result<BTreeSet<String>> {
    let path = path_in(root, Path::new(RECEIPT))?;
    if !path.try_exists()? {
        return Ok(BTreeSet::new());
    }
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(32 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 32 * 1024,
        "Le reçu d’installation est trop volumineux."
    );
    serde_json::from_slice(&bytes).context("Le reçu d’installation est illisible")
}

fn exact(path: &Path, asset: &Asset) -> Result<bool> {
    let Some(info) = inspect(path)? else {
        return Ok(false);
    };
    ensure!(
        info.is_file(),
        "Un dossier occupe un emplacement réservé à un fichier."
    );
    if info.len() != asset.size {
        return Ok(false);
    }
    let mut input = File::open(path)?.take(asset.size + 1);
    let mut digest = Sha256::new();
    let size = io::copy(&mut input, &mut digest)?;
    Ok(size == asset.size && format!("{:x}", digest.finalize()) == asset.hash)
}

fn extract(asset: &Asset, path: &Path) -> Result<()> {
    let mut input = DeflateDecoder::new(asset.bytes).take(asset.size + 1);
    let mut output = File::create(path)?;
    let len = io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    ensure!(
        len == asset.size && exact(path, asset)?,
        "Fichier intégré endommagé."
    );
    Ok(())
}

pub fn install(root: &Path, assets: &[Asset], progress: impl Fn(usize, usize)) -> Result<()> {
    ensure!(
        !assets.is_empty(),
        "Cette compilation ne contient pas les fichiers du Harness."
    );
    inspect(root)?;
    fs::create_dir_all(root)?;
    let marker = path_in(root, Path::new(RECEIPT))?;
    let mut owned = receipt(root)?;
    let stage =
        tempfile::tempdir_in(root).context("Impossible de préparer le dossier d’installation")?;
    let mut prepared = Vec::new();
    for (index, asset) in assets.iter().enumerate() {
        let destination = path_in(root, Path::new(asset.path))?;
        let exists = destination.try_exists()?;
        if exists && exact(&destination, asset)? {
            progress(index + 1, assets.len());
            continue;
        }
        let program = matches!(asset.path, "Kitten Harness.exe" | "kitten.exe");
        if exists && !program {
            // Local changes to examples, models and preferences belong to the user.
            progress(index + 1, assets.len());
            continue;
        }
        ensure!(
            !exists || owned.contains(asset.path),
            "Un exécutable étranger existe déjà dans le dossier d’installation."
        );
        let staged = stage.path().join(format!("new-{index}"));
        let backup = stage.path().join(format!("old-{index}"));
        extract(asset, &staged).with_context(|| format!("Préparation de {}", asset.path))?;
        owned.insert(asset.path.to_owned());
        prepared.push((destination, staged, backup, exists));
        progress(index + 1, assets.len());
    }

    let mut changes = Vec::new();
    let result = (|| -> Result<()> {
        for (destination, staged, backup, exists) in prepared {
            fs::create_dir_all(destination.parent().unwrap())?;
            if exists {
                fs::rename(&destination, &backup)
                    .context("Fermez Kitten Harness avant de réparer l’installation")?;
            } else {
                ensure!(
                    !destination.try_exists()?,
                    "Un fichier est apparu pendant la préparation."
                );
            }
            changes.push((destination, backup, exists, false));
            let (destination, _, _, committed) = changes.last_mut().unwrap();
            fs::rename(staged, destination)?;
            *committed = true;
        }
        let mut file = tempfile::NamedTempFile::new_in(stage.path())?;
        serde_json::to_writer(&mut file, &owned)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(marker)?;
        Ok(())
    })();
    if let Err(error) = result {
        let mut rollback_error = None;
        for (path, backup, existed, committed) in changes.into_iter().rev() {
            if committed && let Err(failure) = fs::remove_file(&path) {
                rollback_error = Some(failure);
                continue;
            }
            if existed && let Err(failure) = fs::rename(backup, path) {
                rollback_error = Some(failure);
            }
        }
        if let Some(failure) = rollback_error {
            let path = stage.keep();
            anyhow::bail!(
                "{error:#}. Restauration incomplète ({failure}). Les copies sont dans {}.",
                path.display()
            );
        }
        return Err(error);
    }
    Ok(())
}

pub fn remove(root: &Path, assets: &[Asset], progress: impl Fn(usize, usize)) -> Result<()> {
    let mut owned = receipt(root)?;
    if !installed(root) {
        return Ok(());
    }
    for (index, asset) in assets.iter().enumerate() {
        if owned.contains(asset.path) {
            let path = path_in(root, Path::new(asset.path))?;
            if exact(&path, asset)? {
                fs::remove_file(path)
                    .context("Fermez Kitten Harness puis relancez la désinstallation")?;
            }
            owned.remove(asset.path);
        }
        progress(index + 1, assets.len());
    }
    Ok(())
}

pub fn clear_receipt(root: &Path) -> Result<()> {
    let path = path_in(root, Path::new(RECEIPT))?;
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::DeflateEncoder};

    fn test_asset(path: &'static str, data: &[u8]) -> Asset {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(data).unwrap();
        Asset {
            path,
            size: data.len() as u64,
            hash: Box::leak(format!("{:x}", Sha256::digest(data)).into_boxed_str()),
            bytes: Box::leak(encoder.finish().unwrap().into_boxed_slice()),
        }
    }

    #[test]
    fn install_repair_and_remove_preserve_data_and_edited_examples() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Kitten été");
        let assets = [
            test_asset("Kitten Harness.exe", b"old"),
            test_asset("data/demo.txt", b"demo"),
            test_asset("kitten.exe", b"engine"),
        ];
        install(&root, &assets, |_, _| {}).unwrap();
        assert!(installed(&root));
        fs::create_dir(root.join("runs")).unwrap();
        fs::write(root.join("runs/preferences.json"), b"{}").unwrap();
        fs::write(root.join("data/demo.txt"), b"edited").unwrap();
        fs::remove_file(root.join("kitten.exe")).unwrap();
        install(&root, &assets, |_, _| {}).unwrap();
        assert_eq!(fs::read(root.join("kitten.exe")).unwrap(), b"engine");
        remove(&root, &assets, |_, _| {}).unwrap();
        clear_receipt(&root).unwrap();
        assert!(!root.join("Kitten Harness.exe").exists());
        assert_eq!(fs::read(root.join("data/demo.txt")).unwrap(), b"edited");
        assert_eq!(fs::read(root.join("runs/preferences.json")).unwrap(), b"{}");
    }

    #[test]
    fn foreign_program_or_corrupt_payload_leaves_destination_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let first = test_asset("Kitten Harness.exe", b"original");
        let mut second = test_asset("kitten.exe", b"engine");
        second.hash = "0000";
        assert!(install(root, &[first, second], |_, _| {}).is_err());
        assert!(!root.join("Kitten Harness.exe").exists());
        fs::write(root.join("Kitten Harness.exe"), b"foreign").unwrap();
        assert!(
            install(
                root,
                &[test_asset("Kitten Harness.exe", b"original")],
                |_, _| {}
            )
            .is_err()
        );
        assert_eq!(
            fs::read(root.join("Kitten Harness.exe")).unwrap(),
            b"foreign"
        );
    }
}
