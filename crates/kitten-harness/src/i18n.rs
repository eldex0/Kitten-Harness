//! Offline translations for the main desktop controls.
use std::{cell::Cell, collections::HashMap, sync::LazyLock};

pub use crate::languages::LANGUAGES;

thread_local! {
    static LANGUAGE: Cell<usize> = const { Cell::new(0) };
}

static CATALOG: LazyLock<HashMap<&'static str, [&'static str; 20]>> = LazyLock::new(|| {
    include_str!("i18n.tsv")
        .lines()
        .filter_map(|line| {
            let values: [&str; 20] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
            Some((values[0], values))
        })
        .collect()
});

pub fn select(code: &str) {
    LANGUAGE.set(
        LANGUAGES
            .iter()
            .position(|(id, _)| *id == code)
            .unwrap_or_default(),
    );
}

pub fn name(code: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|(id, _)| *id == code)
        .map_or("Français", |(_, name)| name)
}

pub fn tr(text: &str) -> &str {
    let index = LANGUAGE.get();
    if index == 0 {
        return text;
    }
    CATALOG.get(text).map_or(text, |values| values[index])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_twenty_complete_columns_and_unique_keys() {
        let lines = include_str!("i18n.tsv").lines().count();
        assert_eq!(lines, CATALOG.len());
        assert!(lines >= 80);
        for values in CATALOG.values() {
            assert!(values.iter().all(|text| !text.trim().is_empty()));
        }
        for (locale, _) in LANGUAGES {
            select(locale);
            assert!(!tr("Envoyer").is_empty());
        }
        select("de");
        assert_eq!(tr("Envoyer"), "Senden");
        select("invalid-code");
        assert_eq!(tr("Envoyer"), "Envoyer");
    }
}
