use anyhow::{Context, Result, ensure};
use burn::{
    backend::Autodiff,
    module::AutodiffModule,
    nn::loss::CrossEntropyLossConfig,
    optim::{AdamWConfig, GradientsParams, Optimizer},
    prelude::*,
    record::{BinFileRecorder, FullPrecisionSettings, Recorder},
    tensor::TensorData,
};
use burn_store::{ModuleSnapshot, SafetensorsStore};
use kitten_datasets::{Corpus, Split};
use kitten_model::{Kitten, ShapeConfig};
use kitten_tokenizer::{BOS, EOS, MIDDLE, PREFIX, SUFFIX, Tokenizer};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Mixed,
    Pretrain,
    Fim,
    Instruct,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub model: ShapeConfig,
    pub seq: usize,
    pub batch: usize,
    pub lr: f64,
    pub seed: u64,
    pub stage: Stage,
    #[serde(default)]
    pub documents: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    pub settings: Settings,
    pub tokenizer: Tokenizer,
    pub step: usize,
    pub corpus_hash: String,
}
impl State {
    pub fn read(dir: &Path) -> Result<Self> {
        let state: Self = serde_json::from_slice(&fs::read(dir.join("state.json"))?)?;
        state.settings.model.validate()?;
        state.tokenizer.validate()?;
        ensure!(
            state.tokenizer.len() <= state.settings.model.vocab,
            "vocabulaire incompatible"
        );
        Ok(state)
    }
}

pub struct Run {
    pub stop_file: Option<PathBuf>,
    pub out: PathBuf,
    pub resume: Option<PathBuf>,
    pub init_from: Option<PathBuf>,
    pub steps: usize,
    pub save_every: usize,
    pub memory_mib: usize,
    pub hourly_usd: Option<f64>,
}

// Conservative planning guard. Allocator fragmentation and backend workspaces vary.
pub fn check_memory(
    cfg: ShapeConfig,
    batch: usize,
    seq: usize,
    training: bool,
    budget: usize,
) -> Result<()> {
    cfg.validate()?;
    ensure!(
        (1..=1024).contains(&batch) && (1..=cfg.context).contains(&seq),
        "batch ou longueur invalide"
    );
    let weights = cfg.parameters() as u128 * if training { 24 } else { 4 };
    let per_token = cfg.heads * seq * 3 + cfg.width * 12 + cfg.ff * 4;
    let buffers = batch as u128
        * seq as u128
        * 4
        * (cfg.vocab * 3 + per_token * if training { cfg.layers } else { 1 }) as u128;
    let kv = cfg.kv_bytes(seq, 4) as u128 * batch as u128;
    let estimated = (weights + buffers + kv).div_ceil(1 << 20);
    ensure!(
        estimated <= budget as u128,
        "estimation de travail {estimated} Mio > budget {budget} Mio. Réduire batch, séquence ou modèle."
    );
    Ok(())
}

pub fn load<B: Backend>(
    dir: &Path,
    state: &State,
    device: &B::Device,
    budget: usize,
    seq: usize,
) -> Result<Kitten<B>> {
    check_memory(state.settings.model, 1, seq, false, budget)?;
    let mut net = state.settings.model.init::<B>(device)?;
    let mut store = SafetensorsStore::from_file(dir.join("model.safetensors"))
        .validate(true)
        .allow_partial(false);
    net.load_from(&mut store)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok(net)
}

fn stream(c: &Corpus, tok: &Tokenizer, split: Split, stage: Stage) -> Result<Vec<i32>> {
    let mut out = Vec::new();
    for (i, s) in c.partition(split).enumerate() {
        let text = tok.encode(&s.text);
        if let Some(q) = &s.instruction {
            if matches!(stage, Stage::Instruct | Stage::Mixed) {
                out.extend(tok.instruction(q));
                out.extend(text);
                out.push(EOS);
            }
        } else if stage != Stage::Instruct {
            if stage != Stage::Fim {
                out.push(BOS);
                out.extend_from_slice(&text);
                out.push(EOS);
            }
            if text.len() >= 3 && (stage == Stage::Fim || (stage == Stage::Mixed && i % 4 == 0)) {
                let a = text.len() / 3;
                let b = 2 * text.len() / 3;
                out.extend([BOS, PREFIX]);
                out.extend_from_slice(&text[..a]);
                out.push(SUFFIX);
                out.extend_from_slice(&text[b..]);
                out.push(MIDDLE);
                out.extend_from_slice(&text[a..b]);
                out.push(EOS);
            }
        }
    }
    ensure!(out.len() > 1, "aucun exemple pour {stage:?} dans {split:?}");
    Ok(out.into_iter().map(|x| x as i32).collect())
}

fn loss<B: Backend>(
    net: &Kitten<B>,
    data: &[i32],
    offset: usize,
    batch: usize,
    seq: usize,
    device: &B::Device,
) -> Result<Tensor<B, 1>> {
    let n = batch * seq;
    let window: Vec<_> = data
        .iter()
        .cycle()
        .skip(offset % data.len())
        .take(n + 1)
        .copied()
        .collect();
    let ids = Tensor::from_ints(TensorData::new(window[..n].to_vec(), [batch, seq]), device);
    let labels = Tensor::from_ints(TensorData::new(window[1..].to_vec(), [n]), device);
    let logits = net.forward(ids, None)?.flatten(0, 1);
    Ok(CrossEntropyLossConfig::new()
        .init(device)
        .forward(logits, labels))
}

pub fn train<B: Backend>(
    settings: Settings,
    run: &Run,
    corpus: &Corpus,
    device: &B::Device,
) -> Result<PathBuf> {
    let Settings {
        model,
        seq,
        batch,
        lr,
        seed,
        stage,
        documents,
    } = settings;
    ensure!(!documents || batch == 1, "--documents demande --batch 1");
    check_memory(model, batch, seq, true, run.memory_mib)?;
    ensure!(
        run.resume.is_none() || run.init_from.is_none(),
        "reprise et initialisation incompatibles"
    );
    ensure!(
        lr.is_finite()
            && lr > 0.
            && run.save_every > 0
            && run.hourly_usd.is_none_or(|n| n.is_finite() && n >= 0.),
        "hyperparamètre invalide"
    );
    ensure!(run.steps.checked_mul(batch * seq).is_some(), "trop de pas");
    type Ad<T> = Autodiff<T>;
    B::seed(device, seed);
    let mut net = model.init::<Ad<B>>(device)?;
    ensure!(
        net.count_weights() == model.parameters(),
        "comptage incohérent"
    );
    let mut opt = AdamWConfig::new().init::<Ad<B>, Kitten<Ad<B>>>();
    let recorder = BinFileRecorder::<FullPrecisionSettings>::default();
    let mut state = if let Some(dir) = &run.resume {
        let st = State::read(dir)?;
        ensure!(
            st.settings == settings && st.corpus_hash == corpus.hash,
            "configuration ou corpus modifié depuis la sauvegarde"
        );
        net = net.load_file(dir.join("network"), &recorder, device)?;
        opt = opt.load_record(Recorder::<Ad<B>>::load(
            &recorder,
            dir.join("adam"),
            device,
        )?);
        st
    } else {
        let tokenizer = if let Some(dir) = &run.init_from {
            let previous = State::read(dir)?;
            ensure!(
                previous.settings.model == model,
                "architecture incompatible pour cette phase"
            );
            net = net.load_file(dir.join("network"), &recorder, device)?;
            previous.tokenizer
        } else {
            Tokenizer::train(corpus.texts(Split::Train), model.vocab)?
        };
        State {
            settings,
            tokenizer,
            step: 0,
            corpus_hash: corpus.hash.clone(),
        }
    };
    let start = state.step;
    ensure!(run.steps > start, "--steps doit dépasser {start}");
    let data = stream(corpus, &state.tokenizer, Split::Train, stage)?;
    let valid = stream(corpus, &state.tokenizer, Split::Validation, Stage::Mixed)?;
    // Keep unrelated documents out of the same attention window. BOS is
    // reserved and cannot occur in the encoded body of a training example.
    let mut windows = Vec::new();
    if documents {
        let mut start = 0;
        for doc in data.split_inclusive(|&id| id == EOS as i32) {
            for i in (0..doc.len() - 1).step_by(seq) {
                windows.push((start + i, seq.min(doc.len() - 1 - i)));
            }
            start += doc.len();
        }
        // Fixed permutation makes the data cursor exactly recoverable on resume.
        use std::hash::{DefaultHasher, Hash, Hasher};
        windows.sort_by_cached_key(|&(offset, _)| {
            let mut h = DefaultHasher::new();
            (seed, offset).hash(&mut h);
            h.finish()
        });
    }
    fs::create_dir_all(&run.out)?;
    let dir_for = |i| run.out.join(format!("step-{i:06}"));
    let first_save = run
        .save_every
        .saturating_mul((start / run.save_every) + 1)
        .min(run.steps);
    ensure!(
        !dir_for(first_save).exists() && !dir_for(run.steps).exists(),
        "sauvegarde déjà présente, utiliser un autre --out ou --resume"
    );
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(run.out.join("metrics.jsonl"))?;
    let timer = Instant::now();
    let mut tokens = 0;
    for step in (start + 1)..=run.steps {
        let (offset, length) = if documents {
            windows[(step - 1) % windows.len()]
        } else {
            ((step - 1) * batch * seq, seq)
        };
        let l = loss(&net, &data, offset, batch, length, device)?;
        tokens += length * batch;
        let value = l.clone().into_scalar().elem::<f32>();
        ensure!(value.is_finite(), "perte non finie au pas {step}");
        let grads = GradientsParams::from_grads(l.backward(), &net);
        net = opt.step(lr, net, grads);
        let stopping = run.stop_file.as_ref().is_some_and(|p| p.is_file());
        let save = stopping || step % run.save_every == 0 || step == run.steps;
        let mut validation = None;
        if save {
            let eval = net.valid();
            let mut sum = 0.;
            for offset in (0..valid.len() - 1).step_by(seq) {
                let n = seq.min(valid.len() - 1 - offset);
                sum += loss(&eval, &valid, offset, 1, n, device)?
                    .into_scalar()
                    .elem::<f64>()
                    * n as f64;
            }
            let v = sum / (valid.len() - 1) as f64;
            ensure!(v.is_finite(), "perte de validation non finie");
            validation = Some(v);
            state.step = step;
            let dir = dir_for(step);
            let tmp = run.out.join(format!(".step-{step}-{}", std::process::id()));
            fs::create_dir(&tmp).context("création de la sauvegarde temporaire")?;
            net.clone().save_file(tmp.join("network"), &recorder)?;
            Recorder::<Ad<B>>::record(&recorder, opt.to_record(), tmp.join("adam"))?;
            eval.save_into(&mut SafetensorsStore::from_file(
                tmp.join("model.safetensors"),
            ))
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            fs::write(tmp.join("state.json"), serde_json::to_vec_pretty(&state)?)?;
            fs::rename(tmp, dir)?;
        }
        let elapsed = timer.elapsed().as_secs_f64();
        let metrics = serde_json::json!({"step":step,"loss":value,"validation_loss":validation,
            "elapsed_s":elapsed,"tokens":tokens,"tokens_per_s":tokens as f64/elapsed,
            "estimated_usd":run.hourly_usd.map(|rate|elapsed*rate/3600.)});
        writeln!(log, "{metrics}")?;
        if save || step == start + 1 {
            println!("{metrics}");
        }
        if stopping {
            return Ok(dir_for(step));
        }
    }
    Ok(dir_for(run.steps))
}
