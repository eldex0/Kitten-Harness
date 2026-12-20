use anyhow::{Result, ensure};
use burn::{prelude::*, tensor::TensorData};
use kitten_model::{Cache, Kitten};
use kitten_tokenizer::{BASE, EOS, Tokenizer};
use std::time::Instant;
mod rust_expr;
use rust_expr::RustExpr;

pub struct Output {
    pub ids: Vec<u32>,
    pub text: String,
    pub first_ms: f64,
    pub elapsed_s: f64,
    pub stopped: bool,
}
impl Output {
    pub fn tokens_per_second(&self) -> f64 {
        (self.ids.len() + usize::from(self.stopped)) as f64 / self.elapsed_s
    }
}

pub struct Decoder<'a, B: Backend> {
    pub net: &'a Kitten<B>,
    pub tok: &'a Tokenizer,
    pub device: &'a B::Device,
    pub context: usize,
}

impl<B: Backend> Decoder<'_, B> {
    pub fn rust_completion(
        &self,
        code: &str,
        fix: bool,
        limit: usize,
        cached: bool,
    ) -> Result<(String, usize)> {
        let (text, tokens, _) = self.rust_completion_with(code, fix, limit, cached, |_| Ok(()))?;
        Ok((text, tokens))
    }

    pub fn rust_completion_with(
        &self,
        code: &str,
        fix: bool,
        limit: usize,
        cached: bool,
        mut emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<(String, usize, bool)> {
        let mut grammar = RustExpr::new(self.tok, code, fix)?;
        let input = std::mem::take(&mut grammar.prompt);
        emit(grammar.prefix.as_bytes())?;
        let out = self.decode(&input, limit, cached, false, Some(&mut grammar), emit)?;
        let tokens = input.len() + out.ids.len() + usize::from(out.stopped);
        Ok((grammar.prefix + &out.text, tokens, out.stopped))
    }

    pub fn generate(
        &self,
        prompt: &[u32],
        limit: usize,
        cached: bool,
        benchmark: bool,
    ) -> Result<Output> {
        self.generate_with(prompt, limit, cached, benchmark, |_| Ok(()))
    }

    pub fn generate_with(
        &self,
        prompt: &[u32],
        limit: usize,
        cached: bool,
        benchmark: bool,
        emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<Output> {
        self.decode(prompt, limit, cached, benchmark, None, emit)
    }

    fn decode(
        &self,
        prompt: &[u32],
        limit: usize,
        cached: bool,
        benchmark: bool,
        mut grammar: Option<&mut RustExpr>,
        mut emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<Output> {
        ensure!(
            !prompt.is_empty() && limit > 0 && prompt.len().saturating_add(limit) <= self.context,
            "budget de contexte dépassé ou vide"
        );
        ensure!(
            prompt.iter().all(|&id| (id as usize) < self.tok.len()),
            "token inconnu"
        );
        let mut ids = Vec::with_capacity(limit);
        let mut cache = Cache::default();
        let mut input: Vec<i32> = prompt.iter().map(|&x| x as i32).collect();
        let (mut first_ms, mut stopped) = (0., false);
        let timer = Instant::now();
        for i in 0..limit {
            let n = input.len();
            let tensor = Tensor::from_ints(TensorData::new(input.clone(), [1, n]), self.device);
            let logits = self.net.forward(tensor, cached.then_some(&mut cache))?;
            let t = logits.dims()[1];
            let data = logits
                .slice([0..1, t - 1..t, 0..self.tok.len()])
                .into_data()
                .convert::<f32>();
            let scores = data
                .as_slice::<f32>()
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            ensure!(scores.iter().all(|x| x.is_finite()), "logits non finis");
            let (id, _) = scores
                .iter()
                .enumerate()
                .filter(|&(j, _)| !(256..BASE).contains(&j) || (!benchmark && j == EOS as usize))
                .filter(|&(j, _)| grammar.as_ref().is_none_or(|g| g.allowed(j as u32)))
                .max_by(|a, b| a.1.total_cmp(b.1))
                .ok_or_else(|| anyhow::anyhow!("vocabulaire vide"))?;
            if i == 0 {
                first_ms = timer.elapsed().as_secs_f64() * 1000.;
            }
            if id == EOS as usize {
                stopped = true;
                break;
            }
            ids.push(id as u32);
            emit(&self.tok.bytes(&[id as u32])?)?;
            if let Some(g) = grammar.as_deref_mut() {
                g.advance(id as u32);
            }
            if cached {
                input.clear();
            }
            input.push(id as i32);
        }
        let elapsed_s = timer.elapsed().as_secs_f64();
        let text = String::from_utf8_lossy(&self.tok.bytes(&ids)?).into_owned();
        Ok(Output {
            ids,
            text,
            first_ms,
            elapsed_s,
            stopped,
        })
    }
}
