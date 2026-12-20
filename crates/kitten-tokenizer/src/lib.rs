//! Byte-level BPE. Control tokens are only inserted via the typed API.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const BOS: u32 = 256;
pub const EOS: u32 = 257;
pub const PREFIX: u32 = 258;
pub const SUFFIX: u32 = 259;
pub const MIDDLE: u32 = 260;
pub const ANSWER: u32 = 261;
pub const BASE: usize = 262;

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tokenizer {
    merges: Vec<(u32, u32)>,
}

fn merge(ids: &mut Vec<u32>, pair: (u32, u32), id: u32) {
    let (mut r, mut w) = (0, 0);
    while r < ids.len() {
        if ids[r] == pair.0 && ids.get(r + 1) == Some(&pair.1) {
            ids[w] = id;
            r += 2;
        } else {
            ids[w] = ids[r];
            r += 1;
        }
        w += 1;
    }
    ids.truncate(w);
}
fn class(b: u8) -> u8 {
    if b.is_ascii_whitespace() {
        0
    } else if b.is_ascii_alphanumeric() || b == b'_' || b > 127 {
        1
    } else {
        2
    }
}
fn chunks(s: &str) -> impl Iterator<Item = Vec<u32>> + '_ {
    s.as_bytes()
        .chunk_by(|a, b| class(*a) == class(*b))
        .map(|chunk| chunk.iter().map(|&b| u32::from(b)).collect())
}

impl Tokenizer {
    pub fn train<'a>(texts: impl IntoIterator<Item = &'a str>, target: usize) -> Result<Self> {
        ensure!(
            (BASE..=131072).contains(&target),
            "taille du vocabulaire invalide"
        );
        let mut words = BTreeMap::<Vec<u32>, usize>::new();
        for word in texts.into_iter().flat_map(chunks) {
            *words.entry(word).or_default() += 1;
        }
        let mut words: Vec<_> = words.into_iter().collect();
        let mut tok = Self::default();
        while tok.len() < target {
            let mut freq = BTreeMap::<(u32, u32), usize>::new();
            for (ids, n) in &words {
                for w in ids.windows(2) {
                    *freq.entry((w[0], w[1])).or_default() += n;
                }
            }
            let Some((pair, _)) = freq
                .into_iter()
                .filter(|(_, n)| *n >= 2)
                .max_by_key(|(_, n)| *n)
            else {
                break;
            };
            for (ids, _) in &mut words {
                merge(ids, pair, tok.len() as u32);
            }
            tok.merges.push(pair);
        }
        Ok(tok)
    }
    pub fn len(&self) -> usize {
        BASE + self.merges.len()
    }
    pub fn is_empty(&self) -> bool {
        false
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.len() <= 131072, "vocabulaire trop grand");
        let mut sizes = vec![1usize; BASE];
        for &(x, y) in &self.merges {
            for id in [x as usize, y as usize] {
                ensure!(
                    id < sizes.len() && !(256..BASE).contains(&id),
                    "fusion invalide"
                );
            }
            let n = sizes[x as usize] + sizes[y as usize];
            ensure!(n <= 65536, "token trop long");
            sizes.push(n);
        }
        Ok(())
    }
    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut result = Vec::new();
        for mut ids in chunks(text) {
            for (i, &pair) in self.merges.iter().enumerate() {
                if ids.len() < 2 {
                    break;
                }
                merge(&mut ids, pair, (BASE + i) as u32);
            }
            result.extend(ids);
        }
        result
    }
    pub fn bytes(&self, ids: &[u32]) -> Result<Vec<u8>> {
        self.validate()?;
        let mut stack: Vec<_> = ids.iter().rev().copied().collect();
        let mut out = Vec::new();
        while let Some(id) = stack.pop() {
            match id as usize {
                0..256 => out.push(id as u8),
                256..BASE => {}
                n => {
                    ensure!(n < self.len(), "token inconnu");
                    let (a, b) = self.merges[n - BASE];
                    stack.extend([b, a]);
                }
            }
        }
        Ok(out)
    }
    pub fn decode(&self, ids: &[u32]) -> Result<String> {
        Ok(String::from_utf8(self.bytes(ids)?)?)
    }
    pub fn fim(&self, left: &str, right: &str) -> Vec<u32> {
        let mut ids = vec![BOS, PREFIX];
        ids.extend(self.encode(left));
        ids.push(SUFFIX);
        ids.extend(self.encode(right));
        ids.push(MIDDLE);
        ids
    }
    pub fn instruction(&self, text: &str) -> Vec<u32> {
        let mut ids = vec![BOS];
        ids.extend(self.encode(text));
        ids.push(ANSWER);
        ids
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact() {
        let s = "\t    fn é_猫(x: u64) -> bool {\r\n    x != 0 && x <= 5 // 🐈\n}\0<FIM>";
        let tok = Tokenizer::train([s, s], 400).unwrap();
        let ids = tok.encode(s);
        assert!(ids.len() < s.len());
        assert!(!ids.contains(&PREFIX));
        assert_eq!(s, tok.decode(&ids).unwrap());
        assert_eq!(tok.fim("a", "b"), [BOS, PREFIX, 97, SUFFIX, 98, MIDDLE]);
        assert!(tok.decode(&[u32::MAX]).is_err());
    }
}
