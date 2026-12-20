//! Symmetric per-block quantization for storage. Decoding returns F32 weights.
use anyhow::{Context, Result, ensure};
use safetensors::{
    Dtype, SafeTensors,
    tensor::{TensorView, serialize},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::Path};

const GROUP: usize = 64;
#[derive(Serialize, Deserialize)]
struct Format {
    bits: u8,
    shapes: HashMap<String, Vec<usize>>,
}

fn pack(values: &[f32], bits: u8) -> Result<(Vec<u8>, Vec<u8>)> {
    ensure!(matches!(bits, 4 | 8), "choisir 4 ou 8 bits");
    ensure!(values.iter().all(|v| v.is_finite()), "poids non fini");
    let max = (1i32 << (bits - 1)) - 1;
    let mut scales = Vec::new();
    let mut packed = Vec::new();
    for block in values.chunks(GROUP) {
        let peak = block.iter().map(|x| x.abs()).fold(0., f32::max);
        let scale = if peak == 0. {
            1.
        } else {
            (peak / max as f32).max(f32::MIN_POSITIVE)
        };
        scales.extend(scale.to_le_bytes());
        for pair in block.chunks(8 / bits as usize) {
            let mut byte = 0;
            for (i, &v) in pair.iter().enumerate() {
                let q = ((v / scale).round() as i32).clamp(-max, max) + max;
                byte |= (q as u8) << (i * bits as usize);
            }
            packed.push(byte);
        }
    }
    Ok((packed, scales))
}
fn floats(data: &[u8]) -> impl Iterator<Item = f32> + '_ {
    data.as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(f32::from_le_bytes)
}
fn unpack(data: &[u8], scales: &[u8], n: usize, bits: u8) -> Result<Vec<f32>> {
    ensure!(matches!(bits, 4 | 8), "format inconnu");
    let per = 8 / bits as usize;
    ensure!(
        data.len() == n.div_ceil(per) && scales.len() == n.div_ceil(GROUP) * 4,
        "taille invalide"
    );
    let mask = u8::MAX >> (8 - bits);
    let mut out = Vec::with_capacity(n);
    for (i, scale) in floats(scales).enumerate() {
        ensure!(scale.is_finite() && scale > 0., "échelle invalide");
        for j in i * GROUP..n.min((i + 1) * GROUP) {
            let q = (data[j / per] >> ((j % per) * bits as usize)) & mask;
            out.push((q as f32 - (mask / 2) as f32) * scale);
        }
    }
    Ok(out)
}

pub fn quantize(input: &Path, output: &Path, bits: u8) -> Result<f64> {
    let bytes = fs::read(input)?;
    let source = SafeTensors::deserialize(&bytes)?;
    let mut fmt = Format {
        bits,
        shapes: HashMap::new(),
    };
    let mut blocks = Vec::new();
    let (mut sq, mut n) = (0., 0usize);
    for (name, t) in source.tensors() {
        ensure!(t.dtype() == Dtype::F32, "F32 attendu");
        let vals: Vec<_> = floats(t.data()).collect();
        let (q, s) = pack(&vals, bits)?;
        let decoded = unpack(&q, &s, vals.len(), bits)?;
        for (&a, b) in vals.iter().zip(decoded) {
            sq += f64::from(a - b).powi(2);
        }
        n += vals.len();
        fmt.shapes.insert(name.clone(), t.shape().to_vec());
        blocks.push((name, q, s));
    }
    ensure!(n > 0, "aucun poids");
    let mut views = Vec::new();
    for (name, q, s) in &blocks {
        views.push((
            format!("{name}.codes"),
            TensorView::new(Dtype::U8, vec![q.len()], q)?,
        ));
        views.push((
            format!("{name}.scales"),
            TensorView::new(Dtype::F32, vec![s.len() / 4], s)?,
        ));
    }
    let metadata = HashMap::from([("kitten_sym64_v1".to_string(), serde_json::to_string(&fmt)?)]);
    let result = serialize(views, Some(metadata))?;
    use std::io::Write;
    fs::File::create_new(output)?.write_all(&result)?;
    Ok((sq / n as f64).sqrt())
}
pub fn restore(input: &Path, output: &Path) -> Result<()> {
    let bytes = fs::read(input)?;
    let source = SafeTensors::deserialize(&bytes)?;
    let (_, meta) = SafeTensors::read_metadata(&bytes)?;
    let info = meta
        .metadata()
        .as_ref()
        .and_then(|m| m.get("kitten_sym64_v1"))
        .context("format Kitten absent")?;
    let fmt: Format = serde_json::from_str(info)?;
    let mut blocks = Vec::new();
    for (name, shape) in fmt.shapes {
        let q = source.tensor(&format!("{name}.codes"))?;
        let s = source.tensor(&format!("{name}.scales"))?;
        let n = shape
            .iter()
            .try_fold(1usize, |a, &b| a.checked_mul(b))
            .context("taille excessive")?;
        let values = unpack(q.data(), s.data(), n, fmt.bits)?;
        let data: Vec<_> = values.into_iter().flat_map(f32::to_le_bytes).collect();
        blocks.push((name, shape, data));
    }
    let views = blocks
        .iter()
        .map(|(name, shape, data)| Ok((name, TensorView::new(Dtype::F32, shape.clone(), data)?)))
        .collect::<Result<Vec<_>>>()?;
    let result = serialize(views, None)?;
    use std::io::Write;
    fs::File::create_new(output)?.write_all(&result)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn error_bounds_and_odd_blocks() {
        let mut values = vec![0.; 64];
        values.extend((-32..=32).map(|i| i as f32));
        for bits in [4, 8] {
            let (q, s) = pack(&values, bits).unwrap();
            let out = unpack(&q, &s, values.len(), bits).unwrap();
            for (a, b) in values.iter().zip(out) {
                assert!((a - b).abs() <= 16. / if bits == 4 { 7. } else { 127. } + 1e-5);
            }
        }
        assert!(pack(&[f32::NAN], 8).is_err());
    }
}
