//! Installer strings in the same locale order as the desktop application.
use crate::languages::LANGUAGES;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Locale(usize);

impl Locale {
    pub fn from_code(code: &str) -> Self {
        Self(
            LANGUAGES
                .iter()
                .position(|(id, _)| *id == code.trim())
                .unwrap_or_default(),
        )
    }
    pub fn code(self) -> &'static str {
        LANGUAGES[self.0].0
    }
    pub fn name(self) -> &'static str {
        LANGUAGES[self.0].1
    }
    pub fn text(self, key: Text) -> &'static str {
        CATALOG[key.name()][self.0]
    }
}

macro_rules! texts {
    ($($name:ident),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub enum Text { $($name),+ }

        impl Text {
            const fn name(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),+ }
            }
        }

        #[cfg(test)]
        const KEYS: &[Text] = &[$(Text::$name),+];
    }
}

texts!(
    InstallTitle,
    RepairTitle,
    RemoveTitle,
    Installing,
    Removing,
    Ready,
    Uninstalled,
    Failed,
    Contents,
    PerUser,
    RemoveContents,
    Keep,
    Folder,
    Desktop,
    Preparing,
    CopyFiles,
    Shortcuts,
    Register,
    RemoveFiles,
    OpenFailed,
    Details,
    Retry,
    Uninstall,
    Repair,
    Install,
    Open,
    Finish,
    Language,
    Cancel,
    Close,
);

static CATALOG: LazyLock<HashMap<&'static str, [&'static str; 20]>> = LazyLock::new(|| {
    include_str!("locale.tsv")
        .lines()
        .map(|line| {
            let (key, values) = line.split_once('\t').expect("text key and locales");
            let strings = values
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .expect("20 locale columns");
            (key, strings)
        })
        .collect()
});

#[test]
fn all_installer_texts_are_available_in_twenty_languages() {
    assert_eq!(LANGUAGES.len(), 20);
    assert_eq!(CATALOG.len(), KEYS.len());
    for (code, name) in LANGUAGES {
        let locale = Locale::from_code(code);
        assert_eq!(locale.name(), name);
        for &key in KEYS {
            assert!(
                !locale.text(key).trim().is_empty(),
                "{code}: {}",
                key.name()
            );
        }
    }
    assert_eq!(Locale::from_code("de").text(Text::Install), "Installieren");
    assert_eq!(Locale::from_code("uk").text(Text::Uninstall), "Видалити");
    assert_eq!(Locale::from_code("bad").code(), "fr");
}
