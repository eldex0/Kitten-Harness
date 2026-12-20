use crate::{
    locale::{Locale, Text},
    payload,
};
use anyhow::{Context, Result, ensure};
use std::{
    ffi::{OsString, c_void},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::{Com::*, Registry::*},
        UI::Shell::*,
    },
    core::{GUID, Interface, PCWSTR},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const APP: &str = "Kitten Harness.exe";
const SHORTCUT: &str = "Kitten Harness 1.0.0.lnk";
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KittenCode.Harness.Custom";
const LOCALE_FILE: &str = "interface-language.txt";

#[derive(Clone)]
pub struct Places {
    pub app: PathBuf,
    pub maintenance: PathBuf,
    start_menu: PathBuf,
    desktop: PathBuf,
    registry: String,
}

impl Places {
    pub fn current() -> Result<Self> {
        let local = known_folder(&FOLDERID_LocalAppData)?;
        Ok(Self {
            app: payload::path_in(&local, Path::new("Programs/Kitten Harness Desktop"))?,
            maintenance: payload::path_in(&local, Path::new("KittenCode/Kitten Harness Setup"))?,
            start_menu: known_folder(&FOLDERID_Programs)?,
            desktop: known_folder(&FOLDERID_Desktop)?,
            registry: KEY.to_owned(),
        })
    }

    pub fn launch(&self) -> Result<()> {
        std::process::Command::new(self.app.join(APP))
            .current_dir(&self.app)
            .spawn()?;
        Ok(())
    }

    pub fn locale(&self) -> Locale {
        let value = (|| -> Result<String> {
            let path = payload::path_in(&self.maintenance, Path::new(LOCALE_FILE))?;
            let mut value = String::new();
            File::open(path)?.take(65).read_to_string(&mut value)?;
            ensure!(value.len() <= 64);
            Ok(value)
        })();
        value.as_deref().map(Locale::from_code).unwrap_or_default()
    }

    fn save_locale(&self, locale: Locale) -> Result<()> {
        let path = payload::path_in(&self.maintenance, Path::new(LOCALE_FILE))?;
        let mut file = tempfile::NamedTempFile::new_in(&self.maintenance)?;
        file.write_all(locale.code().as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }

    fn seed_app_locale(&self, locale: Locale) -> Result<()> {
        let path = payload::path_in(&self.app, Path::new("runs/preferences.json"))?;
        if path.try_exists()? {
            return Ok(());
        }
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, &serde_json::json!({"locale":locale.code()}))?;
        file.as_file().sync_all()?;
        match file.persist_noclobber(path) {
            Ok(_) => Ok(()),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    fn lock(&self) -> Result<File> {
        fs::create_dir_all(&self.maintenance)?;
        let path = payload::path_in(&self.maintenance, Path::new("setup.lock"))?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        file.try_lock()
            .map_err(|error| anyhow::anyhow!("Une autre installation est en cours. {error}"))?;
        Ok(file)
    }

    pub fn install(
        &self,
        source: &Path,
        desktop: bool,
        locale: Locale,
        assets: &[payload::Asset],
        progress: impl Fn(usize, usize, Text),
    ) -> Result<()> {
        let _lock = self.lock()?;
        payload::install(&self.app, assets, |done, total| {
            progress(done, total + 2, Text::CopyFiles)
        })?;
        self.seed_app_locale(locale)?;
        self.save_locale(locale)?;
        progress(assets.len(), assets.len() + 2, Text::Shortcuts);
        let setup = payload::path_in(&self.maintenance, Path::new("Kitten Harness Setup.exe"))?;
        if !setup
            .canonicalize()
            .is_ok_and(|dest| source.canonicalize().is_ok_and(|src| src == dest))
        {
            let mut file = tempfile::NamedTempFile::new_in(&self.maintenance)?;
            io::copy(&mut File::open(source)?, file.as_file_mut())?;
            file.as_file().sync_all()?;
            file.persist(&setup)?;
        }
        let target = self.app.join(APP);
        create_shortcut(&self.start_menu.join(SHORTCUT), &target, &self.app)
            .context("Raccourci du menu Démarrer")?;
        if desktop {
            create_shortcut(&self.desktop.join(SHORTCUT), &target, &self.app)
                .context("Raccourci du Bureau")?;
        }
        progress(assets.len() + 1, assets.len() + 2, Text::Register);
        register(&self.registry, &setup, &target, &self.app)?;
        progress(assets.len() + 2, assets.len() + 2, Text::Ready);
        Ok(())
    }

    pub fn uninstall(
        &self,
        assets: &[payload::Asset],
        progress: impl Fn(usize, usize, Text),
    ) -> Result<()> {
        let _lock = self.lock()?;
        let target = self.app.join(APP);
        payload::remove(&self.app, assets, |done, total| {
            progress(done, total + 1, Text::RemoveFiles)
        })?;
        for dir in [&self.desktop, &self.start_menu] {
            let link = dir.join(SHORTCUT);
            if shortcut_points_to(&link, &target)? {
                fs::remove_file(link)?;
            }
        }
        unregister(&self.registry)?;
        payload::clear_receipt(&self.app)?;
        progress(assets.len() + 1, assets.len() + 1, Text::Uninstalled);
        Ok(())
    }
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn known_folder(id: &GUID) -> Result<PathBuf> {
    // The returned buffer is allocated by COM and must be released by the caller.
    let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)? };
    let native = unsafe { OsString::from_wide(path.as_wide()) };
    unsafe { CoTaskMemFree(Some(path.0.cast::<c_void>())) };
    Ok(PathBuf::from(native))
}

struct Apartment;
impl Apartment {
    fn new() -> Result<Self> {
        // Shell links are created on the installer worker thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn create_shortcut(file: &Path, target: &Path, working: &Path) -> Result<()> {
    if file.try_exists()? {
        ensure!(
            shortcut_points_to(file, target)?,
            "Un autre raccourci porte déjà ce nom."
        );
        return Ok(());
    }
    let _apartment = Apartment::new()?;
    let native_file = wide(file.as_os_str());
    let native_target = wide(target.as_os_str());
    let native_working = wide(working.as_os_str());
    // Each UTF-16 buffer is kept alive through the COM call.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(native_target.as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(native_working.as_ptr()))?;
        link.SetIconLocation(PCWSTR(native_target.as_ptr()), 0)?;
        link.SetDescription(windows::core::w!("Ouvrir Kitten Harness"))?;
        let persist: IPersistFile = link.cast()?;
        persist.Save(PCWSTR(native_file.as_ptr()), true)?;
    }
    Ok(())
}

fn shortcut_points_to(path: &Path, target: &Path) -> Result<bool> {
    if !path.try_exists()? {
        return Ok(false);
    }
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Ok(false);
    }
    let _apartment = Apartment::new()?;
    let native = wide(path.as_os_str());
    // Load only the shortcut metadata. Do not resolve or launch its destination.
    let mut buffer = vec![0u16; 32768];
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let persist: IPersistFile = link.cast()?;
        if persist.Load(PCWSTR(native.as_ptr()), STGM_READ).is_err()
            || link
                .GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
                .is_err()
        {
            return Ok(false);
        }
    }
    buffer.truncate(
        buffer
            .iter()
            .position(|ch| *ch == 0)
            .unwrap_or(buffer.len()),
    );
    let actual = PathBuf::from(OsString::from_wide(&buffer));
    Ok(actual == target)
}

struct RegistryKey(HKEY);
impl Drop for RegistryKey {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn register(key: &str, setup: &Path, app: &Path, folder: &Path) -> Result<()> {
    let path = wide(key.as_ref());
    let mut handle = HKEY::default();
    // The installer writes its own per-user registration.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut handle,
            None,
        )
        .ok()?;
    }
    let handle = RegistryKey(handle);
    let command = format!("\"{}\" --uninstall", setup.display());
    for (name, value) in [
        ("DisplayName", "Kitten Harness"),
        ("DisplayVersion", VERSION),
        ("Publisher", "KittenCode"),
        ("InstallLocation", &folder.to_string_lossy()),
        ("DisplayIcon", &app.to_string_lossy()),
        ("UninstallString", &command),
    ] {
        let name = wide(name.as_ref());
        let value = wide(value.as_ref());
        let bytes: Vec<_> = value.iter().flat_map(|ch| ch.to_le_bytes()).collect();
        unsafe {
            RegSetValueExW(handle.0, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&bytes)).ok()?
        };
    }
    unsafe {
        RegSetValueExW(
            handle.0,
            windows::core::w!("NoModify"),
            None,
            REG_DWORD,
            Some(&1u32.to_le_bytes()),
        )
        .ok()?
    };
    Ok(())
}

fn unregister(key: &str) -> Result<()> {
    let path = wide(key.as_ref());
    let result = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr())) };
    if result != ERROR_FILE_NOT_FOUND {
        result.ok()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Uses a disposable Windows uninstall registration and test shortcuts"]
    fn installation_creates_a_shortcut_and_keeps_personal_files_on_uninstall() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let paths = Places {
            app: dir.join("Application été"),
            maintenance: dir.join("Maintenance"),
            start_menu: dir.to_owned(),
            desktop: dir.join("Bureau"),
            registry: format!(
                r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KittenCode.Harness.Test.{}",
                dir.file_name().unwrap().to_string_lossy()
            ),
        };
        fs::create_dir_all(&paths.desktop).unwrap();
        let source = dir.join("setup.exe");
        fs::write(&source, b"setup test").unwrap();
        let outcome = (|| -> Result<()> {
            let french = Locale::default();
            let ukrainian = Locale::from_code("uk");
            paths.install(&source, true, ukrainian, payload::PAYLOAD, |_, _, _| {})?;
            ensure!(paths.locale() == ukrainian);
            let app = paths.app.join(APP);
            ensure!(app.is_file());
            ensure!(shortcut_points_to(&paths.start_menu.join(SHORTCUT), &app)?);
            ensure!(shortcut_points_to(&paths.desktop.join(SHORTCUT), &app)?);
            let preference = paths.app.join("runs/preferences.json");
            let app_settings: serde_json::Value = serde_json::from_slice(&fs::read(&preference)?)?;
            ensure!(app_settings["locale"] == "uk");
            paths.install(&source, true, french, payload::PAYLOAD, |_, _, _| {})?;
            ensure!(paths.locale() == french);
            ensure!(fs::read(&preference)? == b"{\"locale\":\"uk\"}");
            let reply = std::process::Command::new(paths.app.join("kitten.exe"))
                .current_dir(&paths.app)
                .args([
                    "--checkpoint",
                    "runs/dialogue-fr/step-004000",
                    "--max-new",
                    "48",
                    "chat",
                    "salut",
                ])
                .output()?;
            ensure!(
                reply.status.success()
                    && String::from_utf8_lossy(&reply.stdout).starts_with("Salut !"),
                "Le moteur installé n’a pas répondu."
            );
            paths.uninstall(payload::PAYLOAD, |_, _, _| {})?;
            ensure!(!app.exists());
            ensure!(!paths.start_menu.join(SHORTCUT).exists());
            ensure!(!paths.desktop.join(SHORTCUT).exists());
            ensure!(preference.is_file());
            ensure!(paths.locale() == french);
            Ok(())
        })();
        unregister(&paths.registry).unwrap();
        outcome.unwrap();
    }
}
