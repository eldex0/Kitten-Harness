use anyhow::{Result, ensure};
use burn::{backend::NdArray, prelude::*};
use clap::{Args, Parser, Subcommand};
use kitten_datasets::{Corpus, Split};
use kitten_evaluation::{GpuMonitor, cost, evaluate, peak_rss_bytes};
use kitten_inference::Decoder;
use kitten_model::ShapeConfig;
use kitten_tokenizer::BOS;
use kitten_tokenizer::{BASE, Tokenizer};
use kitten_training::{Run, Settings, train};
use kitten_training::{State, load};
use serde_json::json;
use std::io::{self, BufRead, Read, Write};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(
    name = "kitten",
    version,
    about = "Kitten AI 1.0 — prototype expérimental"
)]
struct Cli {
    #[arg(long, global = true)]
    cuda: bool,
    #[arg(long, global = true, default_value_t = 3072)]
    memory_mib: usize,
    #[arg(long, global = true, default_value = "runs/mini/step-000400")]
    checkpoint: PathBuf,
    #[arg(long, global = true, default_value_t = 48)]
    max_new: usize,
    #[arg(long, global = true)]
    context: Option<usize>,
    /// Recalcule le préfixe complet à chaque token.
    #[arg(long, global = true)]
    no_cache: bool,
    /// Limite generate, fix et evaluate à des expressions entières Rust.
    #[arg(long, global = true)]
    rust_expr: bool,
    /// Écrit les fragments de la réponse sur stdout dès qu’ils sont produits.
    #[arg(long, global = true)]
    stream: bool,
    /// Lit une requête JSON sur stdin pour protéger la demande et son contexte.
    #[arg(long, global = true)]
    stdin_request: bool,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Compte les paramètres Burn et estime la mémoire minimale.
    Inspect {
        #[arg(default_value = "configs/5b.json")]
        config: PathBuf,
    },
    /// Compare le BPE sur la partition de validation.
    Tokenizer {
        #[arg(default_value = "data/demo.jsonl")]
        data: PathBuf,
        #[arg(long, value_delimiter = ',', default_value = "262,288,320,384")]
        sizes: Vec<usize>,
    },
    /// Entraîne depuis zéro ou reprend une sauvegarde.
    Train(Box<Training>),
    /// Complète un préfixe, éventuellement avec un suffixe FIM.
    Generate {
        prompt: String,
        #[arg(long)]
        suffix: Option<String>,
    },
    /// Dialogue expérimental. Sans argument, lit une ligne par tour.
    Chat {
        prompt: Option<String>,
        /// Recherche uniquement les extraits liés à la question.
        #[arg(long)]
        project: Option<PathBuf>,
        #[arg(long, default_value = "")]
        constraints: String,
    },
    /// Propose un diff court. Ne modifie aucun fichier.
    Fix { code: String },
    /// Demande une explication au modèle.
    Explain {
        code: String,
        #[arg(long)]
        detailed: bool,
    },
    /// Extrait des passages pertinents dans un budget de tokens.
    Search {
        query: String,
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value_t = 512)]
        budget: usize,
    },
    /// Lit les métadonnées et les sections d'un fichier objet.
    Analyze { file: PathBuf },
    /// Compare le cache KV à un recalcul complet.
    Benchmark {
        #[arg(long, default_value_t = 32)]
        prompt_tokens: usize,
        #[arg(long, default_value_t = 3)]
        repeats: usize,
    },
    /// Évalue trois complétions Rust et deux corrections.
    Evaluate,
    /// Quantifie un fichier Safetensors F32.
    Quantize {
        input: PathBuf,
        output: PathBuf,
        #[arg(long, default_value_t = 4)]
        bits: u8,
    },
    /// Restitue des poids F32 approximatifs.
    Restore { input: PathBuf, output: PathBuf },
    /// Estime le coût à partir d'un débit mesuré et d'un tarif total.
    Cost {
        #[arg(long)]
        tokens: u64,
        #[arg(long)]
        measured_tps: f64,
        #[arg(long)]
        hourly_usd: f64,
    },
}
#[derive(Args)]
struct Training {
    #[arg(long, default_value = "configs/mini.json")]
    config: PathBuf,
    #[arg(long, default_value = "data/demo.jsonl")]
    data: PathBuf,
    #[arg(long, default_value = "runs/mini")]
    out: PathBuf,
    #[arg(long)]
    resume: Option<PathBuf>,
    /// Commence une nouvelle phase avec les poids et le tokenizer précédents.
    #[arg(long, conflicts_with = "resume")]
    init_from: Option<PathBuf>,
    #[arg(long, default_value_t = 400)]
    steps: usize,
    #[arg(long, default_value_t = 50)]
    save_every: usize,
    /// Sauvegarde le pas courant et quitte dès que ce fichier existe.
    #[arg(long)]
    stop_file: Option<PathBuf>,
    #[arg(long, default_value_t = 2)]
    batch: usize,
    /// Empêche le mélange des documents dans une fenêtre (batch 1).
    #[arg(long)]
    documents: bool,
    #[arg(long, default_value_t = 48)]
    seq: usize,
    #[arg(long, default_value_t = 0.003)]
    lr: f64,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    #[arg(long,default_value="mixed",value_parser=["mixed","pretrain","fim","instruct"])]
    stage: String,
    #[arg(long)]
    hourly_usd: Option<f64>,
}
fn config(path: &Path) -> Result<ShapeConfig> {
    let cfg: ShapeConfig = serde_json::from_slice(&fs::read(path)?)?;
    cfg.validate()?;
    Ok(cfg)
}
fn main() -> Result<()> {
    let mut cli = Cli::parse();
    if cli.stdin_request {
        #[derive(serde::Deserialize)]
        struct Request {
            prompt: String,
            context: String,
        }
        const LIMIT: u64 = 1024 * 1024;
        let mut bytes = Vec::new();
        io::stdin().lock().take(LIMIT + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= LIMIT as usize, "Requête trop volumineuse.");
        let request: Request = serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("Requête JSON invalide."))?;
        match &mut cli.command {
            Action::Chat {
                prompt,
                constraints,
                ..
            } => {
                *prompt = Some(request.prompt);
                *constraints = request.context;
            }
            Action::Generate { prompt, .. }
            | Action::Fix { code: prompt }
            | Action::Explain { code: prompt, .. } => {
                *prompt = request.prompt;
            }
            _ => anyhow::bail!("Cette action n’accepte pas une requête JSON."),
        }
    }
    if cli.cuda {
        #[cfg(feature = "cuda")]
        return execute::<burn::backend::Cuda<f32>>(cli);
        #[cfg(not(feature = "cuda"))]
        anyhow::bail!("recompiler avec --features cuda");
    }
    execute::<NdArray<f32>>(cli)
}

fn execute<B: Backend>(cli: Cli) -> Result<()> {
    let device = B::Device::default();
    let memory_mib = cli.memory_mib;
    match cli.command {
        Action::Inspect { config: path } => {
            let cfg = config(&path)?;
            let n = cfg
                .init::<NdArray<f32>>(&Default::default())?
                .count_weights();
            ensure!(n == cfg.parameters(), "comptage incohérent");
            println!(
                "parameters={n} fp32_bytes={} adamw_fp32_min_bytes={}",
                4 * n,
                16 * n
            );
            for t in [1024, 2048, 16384]
                .into_iter()
                .filter(|&t| t <= cfg.context)
            {
                println!(
                    "context={t} kv_fp16_bytes={} kv_fp32_bytes={} q4_group64_approx_bytes={}",
                    cfg.kv_bytes(t, 2),
                    cfg.kv_bytes(t, 4),
                    n.div_ceil(2) + 4 * n.div_ceil(64)
                );
            }
        }
        Action::Tokenizer { data, sizes } => {
            let c = Corpus::read(&data)?;
            for target in sizes {
                let tok = Tokenizer::train(c.texts(Split::Train), target)?;
                let (mut bytes, mut tokens) = (0, 0);
                for s in c.texts(Split::Validation) {
                    let ids = tok.encode(s);
                    ensure!(tok.decode(&ids)? == s, "échec de réversibilité");
                    bytes += s.len();
                    tokens += ids.len();
                }
                println!(
                    "target={target} actual={} base={BASE} bytes={bytes} tokens={tokens}",
                    tok.len()
                );
            }
        }
        Action::Cost {
            tokens,
            measured_tps,
            hourly_usd,
        } => println!("{}", cost(tokens, measured_tps, hourly_usd)?),
        Action::Analyze { file } => print!("{}", kitten_binary_analysis::inspect(&file)?),
        Action::Quantize {
            input,
            output,
            bits,
        } => {
            let rmse = kitten_quantization::quantize(&input, &output, bits)?;
            println!(
                "{}",
                json!({"weight_rmse":rmse,"bytes":fs::metadata(output)?.len(),"bits":bits})
            );
        }
        Action::Restore { input, output } => kitten_quantization::restore(&input, &output)?,
        Action::Search {
            query,
            root,
            budget,
        } => {
            let tok = State::read(&cli.checkpoint)?.tokenizer;
            let out = kitten_context::select(&root, &query, budget, &tok)?;
            eprintln!("tokens={}", tok.encode(&out).len());
            print!("{out}");
        }
        Action::Train(t) => {
            let model = config(&t.config)?;
            let corpus = Corpus::read(&t.data)?;
            let stage = serde_json::from_value(t.stage.into())?;
            let settings = Settings {
                model,
                stage,
                batch: t.batch,
                documents: t.documents,
                seq: t.seq,
                seed: t.seed,
                lr: t.lr,
            };
            let run = Run {
                resume: t.resume,
                init_from: t.init_from,
                out: t.out,
                steps: t.steps,
                save_every: t.save_every,
                stop_file: t.stop_file,
                hourly_usd: t.hourly_usd,
                memory_mib,
            };
            let dir = train::<B>(settings, &run, &corpus, &device)?;
            println!("{}", dir.display());
        }
        action => {
            let state = State::read(&cli.checkpoint)?;
            let tok = &state.tokenizer;
            let max_context = state.settings.model.context;
            let context = cli.context.unwrap_or(max_context);
            let limit = cli.max_new;
            ensure!(
                context <= max_context && limit > 0 && limit < context,
                "contexte ou limite invalide"
            );
            let gpu = if cli.cuda && matches!(action, Action::Benchmark { .. }) {
                GpuMonitor::start()
            } else {
                None
            };
            let net = load::<B>(&cli.checkpoint, &state, &device, memory_mib, context)?;
            let decoder = Decoder {
                net: &net,
                tok,
                device: &device,
                context,
            };
            let emit = |bytes: &[u8]| -> Result<()> {
                if cli.stream {
                    let mut out = io::stdout().lock();
                    out.write_all(bytes)?;
                    out.flush()?;
                }
                Ok(())
            };
            let finish = |text: &str| {
                if !cli.stream {
                    println!("{text}");
                }
            };
            let respond = |prompt: &[u32]| -> Result<String> {
                let out = decoder.generate_with(prompt, limit, !cli.no_cache, false, emit)?;
                eprintln!(
                    "entrée={} sortie={} fin={}",
                    prompt.len(),
                    out.ids.len(),
                    if out.stopped { "EOS" } else { "limite" }
                );
                Ok(out.text)
            };
            let prefix = |text: &str| {
                let mut ids = vec![BOS];
                ids.extend(tok.encode(text));
                ids
            };
            let constrained = |code: &str, fix: bool| -> Result<()> {
                let (text, tokens, stopped) =
                    decoder.rust_completion_with(code, fix, limit, !cli.no_cache, emit)?;
                eprintln!(
                    "tokens={tokens} fin={}",
                    if stopped { "EOS" } else { "limite" }
                );
                finish(&text);
                Ok(())
            };
            match action {
                Action::Generate { prompt, suffix } if cli.rust_expr => {
                    ensure!(
                        suffix.is_none(),
                        "le mode expression ne prend pas de suffixe"
                    );
                    constrained(&prompt, false)?;
                }
                Action::Fix { code } if cli.rust_expr => constrained(&code, true)?,
                Action::Generate { prompt, suffix } => {
                    let ids = if let Some(s) = suffix {
                        tok.fim(&prompt, &s)
                    } else {
                        prefix(&prompt)
                    };
                    finish(&respond(&ids)?);
                }
                Action::Fix { code } => {
                    finish(&respond(&tok.instruction(&format!("Corrige\n{code}")))?)
                }
                Action::Explain { code, detailed } => {
                    let verb = if detailed {
                        "Explique en détail"
                    } else {
                        "Explique"
                    };
                    finish(&respond(&tok.instruction(&format!("{verb}\n{code}")))?);
                }
                Action::Chat {
                    prompt,
                    constraints,
                    project,
                } => {
                    let rules = if constraints.is_empty() {
                        String::new()
                    } else {
                        format!("{constraints}\n")
                    };
                    let mut turns = Vec::new();
                    let mut chat = |question: String| -> Result<()> {
                        let budget = context
                            .checked_sub(limit + 2 + tok.encode(&question).len())
                            .ok_or_else(|| anyhow::anyhow!("question trop longue"))?;
                        let snippets = if let Some(root) = &project {
                            let available =
                                budget.saturating_sub(tok.encode(&rules).len()).min(512);
                            kitten_context::select(root, &question, available, tok)?
                        } else {
                            String::new()
                        };
                        let history = kitten_context::history(
                            &rules,
                            &turns,
                            budget.saturating_sub(tok.encode(&snippets).len()),
                            tok,
                        )?;
                        let text =
                            respond(&tok.instruction(&format!("{history}{snippets}{question}")))?;
                        finish(&text);
                        turns.push(format!("{question}\n{text}"));
                        Ok(())
                    };
                    if let Some(q) = prompt {
                        chat(q)?;
                    } else {
                        for line in io::stdin().lock().lines() {
                            let q = line?;
                            if q == "/quit" {
                                break;
                            }
                            chat(q)?;
                        }
                    }
                }
                Action::Benchmark {
                    prompt_tokens,
                    repeats,
                } => {
                    ensure!(
                        prompt_tokens > 0 && prompt_tokens <= context - limit && repeats > 0,
                        "budget ou répétitions invalides"
                    );
                    let mut prompt = vec![b'a' as u32; prompt_tokens];
                    prompt[0] = BOS;
                    let mut reference = None;
                    for cached in [false, true] {
                        let warm = decoder.generate(&prompt, limit, cached, true)?;
                        let same = reference.as_ref().is_none_or(|ids| ids == &warm.ids);
                        reference = Some(warm.ids);
                        let (mut first, mut elapsed) = (0., 0.);
                        for _ in 0..repeats {
                            let run = decoder.generate(&prompt, limit, cached, true)?;
                            first += run.first_ms;
                            elapsed += run.elapsed_s;
                        }
                        println!(
                            "{}",
                            json!({"cached":cached,"cuda":cli.cuda,"prompt_tokens":prompt_tokens,"generated":limit,"repeats":repeats,"same_as_reference":same,"ttft_ms":first/repeats as f64,"tokens_s":limit as f64*repeats as f64/elapsed})
                        );
                    }
                    println!(
                        "{}",
                        json!({"peak_rss_bytes":peak_rss_bytes(),"gpu_global_peak_mib":gpu.and_then(GpuMonitor::peak)})
                    );
                }
                Action::Evaluate => {
                    let report = evaluate(|q, instruct| {
                        if cli.rust_expr {
                            return decoder.rust_completion(
                                q.strip_prefix("Corrige\n").unwrap_or(q),
                                instruct,
                                limit,
                                !cli.no_cache,
                            );
                        }
                        let ids = if instruct {
                            tok.instruction(q)
                        } else {
                            prefix(q)
                        };
                        let result = decoder.generate(&ids, limit, !cli.no_cache, false)?;
                        let tokens = ids.len() + result.ids.len() + usize::from(result.stopped);
                        Ok((result.text, tokens))
                    })?;
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}
