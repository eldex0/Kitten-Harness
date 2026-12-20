use super::*;
use anyhow::{Context as _, Result, ensure};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

#[derive(Clone, Default)]
pub struct Generation {
    stopped: Arc<AtomicBool>,
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl Generation {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    pub fn append(&self, bytes: &[u8]) {
        if let Ok(mut buffer) = self.bytes.lock() {
            buffer.extend_from_slice(bytes);
        }
    }

    pub fn text(&self) -> String {
        let Ok(bytes) = self.bytes.lock() else {
            return String::new();
        };
        match std::str::from_utf8(&bytes) {
            Ok(text) => text.to_owned(),
            Err(error) if error.error_len().is_none() => {
                String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned()
            }
            Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

pub fn private_request(
    command: &mut Command,
    tool: &str,
    prompt: &str,
    context: &str,
) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(&serde_json::json!({"prompt":prompt,"context":context}))?;
    ensure!(bytes.len() <= 1024 * 1024, "Requête trop volumineuse.");
    command.args(["--stdin-request", tool, "--", "-"]);
    Ok(bytes)
}

pub fn launch(
    mut command: Command,
    generation: Generation,
    request: Vec<u8>,
) -> Result<Receiver<Result<Reply>>> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Démarrage du moteur")?;
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let (tx, rx) = mpsc::channel();

    std::thread::spawn(move || {
        let input = std::thread::spawn(move || stdin.write_all(&request));
        let reader = generation.clone();
        let output = std::thread::spawn(move || -> std::io::Result<()> {
            let mut buffer = [0; 4096];
            loop {
                let size = stdout.read(&mut buffer)?;
                if size == 0 {
                    return Ok(());
                }
                reader.append(&buffer[..size]);
            }
        });
        let errors = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).map(|_| bytes)
        });
        let result = (|| {
            let status = loop {
                if generation.stopped() {
                    let _ = child.kill();
                    break child.wait()?;
                }
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                std::thread::sleep(Duration::from_millis(20));
            };
            output
                .join()
                .map_err(|_| anyhow::anyhow!("Lecture interrompue."))??;
            let bytes = errors
                .join()
                .map_err(|_| anyhow::anyhow!("Lecture interrompue."))??;
            let detail = String::from_utf8_lossy(&bytes).trim().to_owned();
            ensure!(
                generation.stopped() || status.success(),
                "Kitten · {}",
                detail.chars().take(500).collect::<String>()
            );
            if !generation.stopped() {
                input
                    .join()
                    .map_err(|_| anyhow::anyhow!("Écriture interrompue."))??;
            }
            Ok(Reply {
                text: generation.text().trim_end_matches(['\r', '\n']).to_owned(),
                detail,
            })
        })();
        let _ = tx.send(result);
    });
    Ok(rx)
}

pub fn context_start(
    messages: &[Message],
    budget: Option<(&kitten_tokenizer::Tokenizer, usize)>,
) -> usize {
    let mut used = String::new();
    let mut start = messages.len();
    for message in messages.iter().rev().take(6) {
        let candidate = format!("{}\n{used}", message.text);
        if let Some((tokenizer, tokens)) = budget
            && (candidate.chars().count() > 750 || tokenizer.encode(&candidate).len() > tokens)
        {
            break;
        }
        used = candidate;
        start -= 1;
    }
    start
}

#[test]
fn context_excludes_older_messages_and_live_text_waits_for_utf8() {
    let messages: Vec<_> = (0..8)
        .map(|_| Message {
            label: "Vous".into(),
            text: "été".into(),
            detail: String::new(),
        })
        .collect();
    assert_eq!(context_start(&messages, None), 2);
    let tokenizer = kitten_tokenizer::Tokenizer::default();
    assert_eq!(context_start(&messages, Some((&tokenizer, 6))), 7);
    let generation = Generation::default();
    generation.append(b"d\xc3");
    assert_eq!(generation.text(), "d");
    generation.append(b"\xa9");
    assert_eq!(generation.text(), "dé");
}

#[test]
fn private_request_does_not_add_prompt_or_context_to_process_arguments() {
    let mut command = Command::new("kitten");
    let request =
        private_request(&mut command, "chat", "Demande privée", "Historique privé").unwrap();
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["--stdin-request", "chat", "--", "-"]
    );
    let json: serde_json::Value = serde_json::from_slice(&request).unwrap();
    assert_eq!(json["prompt"], "Demande privée");
    assert_eq!(json["context"], "Historique privé");
}
