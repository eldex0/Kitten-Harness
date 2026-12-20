use anyhow::{Result, ensure};
use burn::{
    module::{Initializer, ModuleVisitor, Param},
    nn::{
        Embedding, EmbeddingConfig, Linear, LinearConfig, RmsNorm, RmsNormConfig, RotaryEncoding,
        RotaryEncodingConfig,
    },
    prelude::*,
    tensor::activation::{silu, softmax},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ShapeConfig {
    pub layers: usize,
    pub width: usize,
    pub heads: usize,
    pub kv: usize,
    pub ff: usize,
    pub vocab: usize,
    pub context: usize,
}

impl ShapeConfig {
    pub fn validate(self) -> Result<()> {
        ensure!(
            (1..=128).contains(&self.layers)
                && (2..=16384).contains(&self.width)
                && (1..=65536).contains(&self.ff),
            "dimensions invalides"
        );
        ensure!(
            (1..=self.width).contains(&self.heads)
                && self.kv > 0
                && self.heads.is_multiple_of(self.kv)
                && self.width.is_multiple_of(2 * self.heads),
            "GQA ou dimension RoPE invalide"
        );
        ensure!(
            (262..=131072).contains(&self.vocab) && (2..=16384).contains(&self.context),
            "vocabulaire ou contexte invalide"
        );
        Ok(())
    }
    pub fn parameters(self) -> usize {
        let d = self.width;
        d * (self.vocab
            + 1
            + self.layers * (2 * d + 2 * self.kv * (d / self.heads) + 3 * self.ff + 2))
    }
    pub fn kv_bytes(self, tokens: usize, element_bytes: usize) -> usize {
        2 * self.layers * tokens * self.kv * (self.width / self.heads) * element_bytes
    }
    pub fn init<B: Backend>(self, device: &B::Device) -> Result<Kitten<B>> {
        self.validate()?;
        let d = self.width;
        let head = d / self.heads;
        let linear = |i, o| LinearConfig::new(i, o).with_bias(false).init(device);
        let norm = || RmsNormConfig::new(d).init(device);
        let blocks = (0..self.layers)
            .map(|_| Block {
                attn_norm: norm(),
                q: linear(d, d),
                k: linear(d, self.kv * head),
                v: linear(d, self.kv * head),
                out: linear(d, d),
                mlp_norm: norm(),
                gate: linear(d, self.ff),
                up: linear(d, self.ff),
                down: linear(self.ff, d),
            })
            .collect();
        Ok(Kitten {
            embedding: EmbeddingConfig::new(self.vocab, d)
                .with_initializer(Initializer::Normal {
                    mean: 0.,
                    std: 0.02,
                })
                .init(device),
            rope: RotaryEncodingConfig::new(self.context, head).init(device),
            norm: norm(),
            blocks,
            heads: self.heads,
            kv: self.kv,
            limit: self.context,
        })
    }
}

#[derive(Module, Debug)]
struct Block<B: Backend> {
    attn_norm: RmsNorm<B>,
    q: Linear<B>,
    k: Linear<B>,
    v: Linear<B>,
    out: Linear<B>,
    mlp_norm: RmsNorm<B>,
    gate: Linear<B>,
    up: Linear<B>,
    down: Linear<B>,
}

#[derive(Module, Debug)]
pub struct Kitten<B: Backend> {
    pub embedding: Embedding<B>,
    blocks: Vec<Block<B>>,
    norm: RmsNorm<B>,
    rope: RotaryEncoding<B>,
    heads: usize,
    kv: usize,
    limit: usize,
}

type Pair<B> = (Tensor<B, 4>, Tensor<B, 4>);
pub struct Cache<B: Backend> {
    layers: Vec<Pair<B>>,
    len: usize,
}
impl<B: Backend> Default for Cache<B> {
    fn default() -> Self {
        Self {
            layers: Vec::new(),
            len: 0,
        }
    }
}

struct Counter(usize);
impl<B: Backend> ModuleVisitor<B> for Counter {
    fn visit_float<const D: usize>(&mut self, p: &Param<Tensor<B, D>>) {
        self.0 += p.lazy_shape().num_elements();
    }
}

impl<B: Backend> Kitten<B> {
    pub fn count_weights(&self) -> usize {
        let mut counter = Counter(0);
        self.visit(&mut counter);
        counter.0
    }

    pub fn forward(
        &self,
        ids: Tensor<B, 2, Int>,
        mut cache: Option<&mut Cache<B>>,
    ) -> Result<Tensor<B, 3>> {
        let [b, t] = ids.dims();
        let start = cache.as_ref().map_or(0, |c| c.len);
        let total = start + t;
        ensure!(
            b > 0 && t > 0 && total <= self.limit,
            "contexte dépassé ou vide"
        );
        if let Some(c) = &cache
            && start > 0
        {
            ensure!(
                c.layers.len() == self.blocks.len() && c.layers[0].0.dims()[0] == b,
                "cache incompatible"
            );
        }
        let mask = (t > 1).then(|| {
            Tensor::<B, 4, Bool>::tril_mask([1, 1, t, total], start as i64, &ids.device())
        });
        let mut x = self.embedding.forward(ids);
        let d = x.dims()[2];
        let h = d / self.heads;
        let groups = self.heads / self.kv;
        let split = |z: Tensor<B, 3>, n| z.reshape([b, t, n, h]).swap_dims(1, 2);
        for (i, layer) in self.blocks.iter().enumerate() {
            let z = layer.attn_norm.forward(x.clone());
            let q = self
                .rope
                .apply(split(layer.q.forward(z.clone()), self.heads), start);
            let mut k = self
                .rope
                .apply(split(layer.k.forward(z.clone()), self.kv), start);
            let mut v = split(layer.v.forward(z), self.kv);
            if let Some(c) = cache.as_deref_mut() {
                if start > 0 {
                    let old = &mut c.layers[i];
                    k = Tensor::cat(vec![old.0.clone(), k], 2);
                    v = Tensor::cat(vec![old.1.clone(), v], 2);
                    *old = (k.clone(), v.clone());
                } else {
                    c.layers.push((k.clone(), v.clone()));
                }
            }
            // Fold query groups into the row dimension, never duplicate KV heads.
            let rows = [b * self.kv, groups * t, h];
            let cols = [b * self.kv, total, h];
            let mut scores = q
                .reshape(rows)
                .matmul(k.reshape(cols).transpose())
                .div_scalar((h as f32).sqrt())
                .reshape([b, self.heads, t, total]);
            if let Some(m) = &mask {
                scores = scores.mask_fill(m.clone(), f32::NEG_INFINITY);
            }
            let mixed = softmax(scores, 3)
                .reshape([b * self.kv, groups * t, total])
                .matmul(v.reshape(cols))
                .reshape([b, self.heads, t, h])
                .swap_dims(1, 2)
                .reshape([b, t, d]);
            x = x + layer.out.forward(mixed);
            let z = layer.mlp_norm.forward(x.clone());
            x = x + layer
                .down
                .forward(silu(layer.gate.forward(z.clone())) * layer.up.forward(z));
        }
        if let Some(c) = cache {
            c.len = total;
            x = x.slice([0..b, t - 1..t, 0..d]);
        }
        Ok(self
            .norm
            .forward(x)
            .matmul(self.embedding.weight.val().transpose().unsqueeze()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use burn::backend::{Autodiff, NdArray};
    type Cpu = NdArray<f32>;
    fn tiny() -> ShapeConfig {
        ShapeConfig {
            layers: 2,
            width: 16,
            heads: 4,
            kv: 2,
            ff: 32,
            vocab: 300,
            context: 16,
        }
    }
    #[test]
    fn causal_and_cached() {
        let dev = Default::default();
        let net = tiny().init::<Cpu>(&dev).unwrap();
        assert_eq!(net.num_params(), tiny().parameters());
        let mut c = Cache::default();
        let full = net
            .forward(Tensor::from_ints([[1, 2, 3, 4]], &dev), None)
            .unwrap();
        let a = net
            .forward(Tensor::from_ints([[1, 2]], &dev), Some(&mut c))
            .unwrap();
        let b = net
            .forward(Tensor::from_ints([[3, 4]], &dev), Some(&mut c))
            .unwrap();
        for (out, i) in [(a, 1), (b, 3)] {
            let reference = full.clone().slice([0..1, i..i + 1, 0..300]);
            assert!((reference - out).abs().max().into_scalar() < 1e-4);
        }
    }
    #[test]
    fn gradients_reach_first_block() {
        let dev = Default::default();
        let net = tiny().init::<Autodiff<Cpu>>(&dev).unwrap();
        let loss = net
            .forward(Tensor::from_ints([[1, 2, 3]], &dev), None)
            .unwrap()
            .square()
            .mean();
        let grads = loss.backward();
        for w in [
            &net.embedding.weight,
            &net.blocks[0].q.weight,
            &net.blocks[0].k.weight,
            &net.blocks[0].gate.weight,
        ] {
            let g = w.val().grad(&grads).unwrap().abs().sum().into_scalar();
            assert!(g.is_finite() && g > 0.);
        }
    }
}
