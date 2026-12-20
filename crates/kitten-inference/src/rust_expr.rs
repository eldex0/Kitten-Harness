//! Optional syntax mask for a small subset of Rust. No mapping from names to answers.
use anyhow::{Context, Result, ensure};
use kitten_tokenizer::{BOS, EOS, Tokenizer};

#[derive(Clone, Copy)]
enum Next {
    Value,
    Operator,
    End,
}

pub struct RustExpr {
    pub prompt: Vec<u32>,
    pub prefix: String,
    values: Vec<Vec<u32>>,
    operators: Vec<Vec<u32>>,
    close: Vec<u32>,
    pending: Vec<(Vec<u32>, Next)>,
}

impl RustExpr {
    pub fn new(tok: &Tokenizer, code: &str, fix: bool) -> Result<Self> {
        let (sig, body) = code
            .split_once('{')
            .context("signature Rust attendue avec une accolade")?;
        let (name, args) = sig
            .trim()
            .strip_prefix("fn ")
            .and_then(|s| s.split_once('('))
            .context("fonction Rust attendue")?;
        let (args, ret) = args.split_once(')').context("arguments invalides")?;
        let ty = ret
            .trim()
            .strip_prefix("->")
            .context("type de retour requis")?
            .trim();
        ensure!(
            matches!(ty, "i16" | "i32" | "i64" | "u16" | "u32" | "u64") && identifier(name),
            "signature non prise en charge"
        );
        let mut values: Vec<_> = (0..10).map(|d| tok.encode(&format!(" {d}"))).collect();
        for arg in args.split(',') {
            let (id, t) = arg.split_once(':').context("argument attendu")?;
            let id = id.trim();
            ensure!(
                identifier(id) && t.trim() == ty,
                "arguments entiers de même type attendus"
            );
            values.push(tok.encode(&format!(" {id}")));
        }
        let mut prefix = String::new();
        let mut prompt;
        let close = if fix {
            let old = body
                .trim()
                .strip_suffix('}')
                .context("corps incomplet")?
                .trim();
            ensure!(
                !old.is_empty() && !old.contains(['\n', '\r', '{', '}', ';']),
                "une expression simple attendue"
            );
            prefix = format!("- {old}\n+");
            prompt = tok.instruction(&format!("Corrige\n{code}"));
            prompt.extend(tok.encode(&prefix));
            vec![EOS]
        } else {
            ensure!(
                body.is_empty(),
                "le préfixe doit se terminer par l'accolade ouvrante"
            );
            prompt = vec![BOS];
            prompt.extend(tok.encode(code));
            tok.encode(" }")
        };
        let operators = [" +", " -", " *", " &", " |", " ^"]
            .map(|s| tok.encode(s))
            .to_vec();
        let mut this = Self {
            prompt,
            prefix,
            values,
            operators,
            close,
            pending: Vec::new(),
        };
        this.expand(Next::Value);
        Ok(this)
    }
    fn expand(&mut self, next: Next) {
        match next {
            Next::Value => self
                .pending
                .extend(self.values.iter().cloned().map(|v| (v, Next::Operator))),
            Next::Operator => {
                self.pending
                    .extend(self.operators.iter().cloned().map(|op| (op, Next::Value)));
                self.pending.push((self.close.clone(), Next::End));
            }
            Next::End => self.pending.push((vec![EOS], Next::End)),
        }
    }
    pub(super) fn allowed(&self, id: u32) -> bool {
        self.pending
            .iter()
            .any(|(path, _)| path.first() == Some(&id))
    }
    pub(super) fn advance(&mut self, id: u32) {
        let candidates = std::mem::take(&mut self.pending);
        for (mut path, next) in candidates {
            if path.first() != Some(&id) {
                continue;
            }
            path.remove(0);
            if path.is_empty() {
                self.expand(next);
            } else {
                self.pending.push((path, next));
            }
        }
    }
}
fn identifier(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variables_are_scoped() {
        let t = Tokenizer::default();
        let mut g = RustExpr::new(&t, "fn f(left: i32, right: i32) -> i32 {", false).unwrap();
        for id in t.encode(" left + right }") {
            assert!(!g.allowed(b'x' as u32));
            assert!(g.allowed(id));
            g.advance(id);
        }
        assert!(g.allowed(EOS));
        assert!(RustExpr::new(&t, "fn f(a: f32) -> f32 {", false).is_err());
    }
}
