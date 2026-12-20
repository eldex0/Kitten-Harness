use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Split {
    Train,
    Validation,
    Test,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub source: String,
    pub license: String,
    pub text: String,
    pub instruction: Option<String>,
    pub split: Split,
}
#[derive(Debug)]
pub struct Corpus {
    pub samples: Vec<Sample>,
    pub hash: String,
    pub duplicates: usize,
}
impl Corpus {
    pub fn read(path: &Path) -> Result<Self> {
        Self::parse(&fs::read_to_string(path)?)
    }
    pub fn parse(raw: &str) -> Result<Self> {
        let mut samples = Vec::new();
        let mut seen = HashMap::new();
        let mut duplicates = 0;
        for (i, line) in raw.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let mut s: Sample =
                serde_json::from_str(line).with_context(|| format!("ligne {}", i + 1))?;
            ensure!(
                !s.source.trim().is_empty()
                    && matches!(s.license.as_str(), "CC0-1.0" | "MIT" | "Apache-2.0"),
                "source ou licence refusée ligne {}",
                i + 1
            );
            s.text = s.text.replace("\r\n", "\n");
            ensure!(
                !s.text.trim().is_empty()
                    && !s.text.contains('\0')
                    && s.instruction.as_ref().is_none_or(|x| !x.trim().is_empty()),
                "exemple invalide ligne {}",
                i + 1
            );
            let key = (s.instruction.clone(), s.text.trim().to_owned());
            if let Some(other) = seen.insert(key, s.split) {
                ensure!(other == s.split, "doublon entre partitions ligne {}", i + 1);
                duplicates += 1;
                continue;
            }
            samples.push(s);
        }
        let corpus = Self {
            samples,
            hash: format!("{:x}", Sha256::digest(raw)),
            duplicates,
        };
        for split in [Split::Train, Split::Validation, Split::Test] {
            ensure!(
                corpus.partition(split).next().is_some(),
                "partition vide {split:?}"
            );
        }
        Ok(corpus)
    }
    pub fn partition(&self, split: Split) -> impl Iterator<Item = &Sample> {
        self.samples.iter().filter(move |s| s.split == split)
    }
    pub fn texts(&self, split: Split) -> impl Iterator<Item = &str> {
        self.partition(split).flat_map(|s| {
            s.instruction
                .as_deref()
                .into_iter()
                .chain([s.text.as_str()])
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_leaks() {
        let demo = include_str!("../../../data/demo.jsonl");
        let row = demo.lines().next().unwrap();
        assert_eq!(
            Corpus::parse(&format!("{demo}\n{row}")).unwrap().duplicates,
            1
        );
        assert!(Corpus::parse(&format!("{demo}\n{}", row.replace("train", "test"))).is_err());
        assert!(Corpus::parse(&demo.replace("CC0-1.0", "unknown")).is_err());
    }
}
