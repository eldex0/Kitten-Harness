//! Optional OpenAI-compatible endpoints. Never serialize the editor or HTTP headers.
use super::{Message, engine::Reply, generation::Generation, history};
use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{Url, blocking::Client, header, redirect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    sync::mpsc::{self, Receiver},
    time::Duration,
};
use zeroize::Zeroizing;

pub const OLLAMA_BASE: &str = "http://127.0.0.1:11434/v1";
const OPENAI_BASE: &str = "https://api.openai.com/v1";

pub struct Preset {
    pub name: &'static str,
    pub base: &'static str,
    pub requires_key: bool,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Ollama",
        base: OLLAMA_BASE,
        requires_key: false,
    },
    Preset {
        name: "LM Studio",
        base: "http://127.0.0.1:1234/v1",
        requires_key: false,
    },
    Preset {
        name: "GPT · OpenAI",
        base: OPENAI_BASE,
        requires_key: true,
    },
    Preset {
        name: "GLM · Z.ai",
        base: "https://api.z.ai/api/paas/v4",
        requires_key: true,
    },
    Preset {
        name: "DeepSeek",
        base: "https://api.deepseek.com",
        requires_key: true,
    },
    Preset {
        name: "Gemini",
        base: "https://generativelanguage.googleapis.com/v1beta/openai",
        requires_key: true,
    },
    Preset {
        name: "OpenRouter",
        base: "https://openrouter.ai/api/v1",
        requires_key: true,
    },
    Preset {
        name: "Personnalisé",
        base: "",
        requires_key: false,
    },
];

#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub struct Profile {
    id: String,
    pub name: String,
    pub base: String,
    pub model: String,
    pub auth: bool,
    #[serde(default = "stream_enabled")]
    pub stream: bool,
}

fn stream_enabled() -> bool {
    true
}

fn loopback(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "[::1]"))
        || url
            .host_str()
            .and_then(|h| h.parse::<std::net::Ipv4Addr>().ok())
            .is_some_and(|ip| ip.is_loopback())
}
fn normalize(input: &str) -> Result<String> {
    let raw = input.trim();
    ensure!(
        raw.len() <= 512
            && !raw.contains(['@', '\\', '?', '#'])
            && !raw.contains(char::is_whitespace)
            && !raw.contains(char::is_control)
            && (raw.starts_with("https://") || raw.starts_with("http://")),
        "Indiquez une URL de base sans identifiants, paramètres ni fragment."
    );
    let mut url = Url::parse(raw).map_err(|_| anyhow!("URL de base incorrecte."))?;
    ensure!(
        url.host().is_some() && url.username().is_empty() && url.password().is_none(),
        "Adresse du serveur incorrecte."
    );
    ensure!(
        url.scheme() == "https" || loopback(&url),
        "HTTPS est obligatoire hors de ce PC."
    );
    if url.host_str() == Some("localhost") && url.scheme() == "http" {
        url.set_host(Some("127.0.0.1"))
            .map_err(|_| anyhow!("Hôte local incorrect."))?;
    }
    let base = url.as_str().trim_end_matches('/');
    ensure!(
        !base.ends_with("/chat/completions") && !base.ends_with("/models"),
        "Saisissez la base de l’API sans /chat/completions ni /models."
    );
    Ok(base.to_owned())
}

fn valid_model(model: &str) -> bool {
    !model.is_empty() && model.len() <= 256 && !model.contains(char::is_control)
}
impl Profile {
    pub fn local(&self) -> bool {
        Url::parse(&self.base).is_ok_and(|url| loopback(&url))
    }
    pub fn route(&self) -> String {
        format!(
            "{:x}",
            Sha256::digest(format!("{}\n{}\n{}", self.id, self.base, self.model))
        )
    }
    fn validate(&self, discovery: bool) -> Result<()> {
        ensure!(
            uuid::Uuid::parse_str(&self.id).is_ok() && normalize(&self.base)? == self.base,
            "Profil de connexion invalide."
        );
        ensure!(
            !self.name.is_empty()
                && self.name.chars().count() <= 48
                && !self.name.contains(char::is_control),
            "Donnez un nom au profil (48 caractères maximum)."
        );
        ensure!(
            discovery || valid_model(&self.model),
            "Choisissez ou saisissez l’identifiant du modèle."
        );
        ensure!(
            self.auth
                || !PRESETS
                    .iter()
                    .any(|preset| preset.base == self.base && preset.requires_key),
            "Ce service nécessite une clé API."
        );
        Ok(())
    }

    // A changed origin, port or path must never inherit an old key.
    #[cfg(windows)]
    fn credential(&self) -> Result<keyring::Entry> {
        let target = format!(
            "{:x}",
            Sha256::digest(format!("{}\n{}", self.id, self.base))
        );
        keyring::Entry::new("KittenHarness", &target)
            .map_err(|_| anyhow!("Gestionnaire d’identifiants indisponible."))
    }
    fn key(&self) -> Result<Zeroizing<String>> {
        if !self.auth {
            return Ok(Zeroizing::new(String::new()));
        }
        #[cfg(windows)]
        if let Ok(value) = self.credential()?.get_password() {
            ensure!(!value.is_empty(), "Clé API vide.");
            return Ok(Zeroizing::new(value));
        }
        bail!("Clé indisponible. Modifiez le profil et saisissez de nouveau la clé sous Windows.")
    }
    fn save_key(&self, secret: &str) -> Result<()> {
        #[cfg(windows)]
        return self
            .credential()?
            .set_password(secret)
            .map_err(|_| anyhow!("Impossible d’enregistrer la clé dans Windows."));
        #[cfg(not(windows))]
        {
            let _ = secret;
            bail!("Le stockage des clés nécessite Windows.")
        }
    }
    fn forget(&self) -> Result<()> {
        if !self.auth {
            return Ok(());
        }
        #[cfg(windows)]
        match self.credential()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => bail!("Impossible de supprimer la clé dans Windows."),
        }
        #[cfg(not(windows))]
        bail!("Supprimez la clé depuis Windows.")
    }

    pub fn send(
        &self,
        tool: &str,
        history: &[Message],
        prompt: &str,
        limit: usize,
        generation: Generation,
    ) -> Result<Receiver<Result<Reply>>> {
        self.validate(false)?;
        let payload = self.payload(tool, history, prompt, limit)?;
        let profile = self.clone();
        spawn(move || {
            let key = profile.key()?;
            let response = response(&profile, &key, Some(payload))?;
            let event_stream = response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.starts_with("text/event-stream"));
            if event_stream {
                return stream_reply(response, &key, &generation, profile.local());
            }
            let result = json_response(response, &key)?;
            let text = result
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    anyhow!("Aucune réponse texte. Vérifiez le modèle et la limite de tokens.")
                })?;
            let detail = if result
                .pointer("/choices/0/finish_reason")
                .and_then(Value::as_str)
                == Some("length")
            {
                "Réponse limitée en tokens"
            } else if profile.local() {
                "Serveur local"
            } else {
                "API distante"
            };
            Ok(Reply {
                text: text.to_owned(),
                detail: detail.into(),
            })
        })
    }

    fn payload(
        &self,
        tool: &str,
        history: &[Message],
        prompt: &str,
        limit: usize,
    ) -> Result<Value> {
        ensure!(!prompt.trim().is_empty(), "Saisissez une demande.");
        let instruction = match tool {
            "chat" => "",
            "generate" => "Complète le code suivant. Renvoie uniquement le code.\n",
            "fix" => "Corrige le code suivant. Explique brièvement la correction en français.\n",
            "explain" => "Explique le code suivant en français.\n",
            _ => bail!("L’évaluation est réservée à Kitten Mini."),
        };
        let mut messages = vec![];
        if tool == "chat" {
            for m in history.iter().rev().take(6).rev() {
                let role = if m.label == "Vous" {
                    "user"
                } else {
                    "assistant"
                };
                messages.push(json!({"role":role,"content":m.text}));
            }
        }
        messages.push(json!({"role":"user","content":format!("{instruction}{prompt}")}));
        let mut body = json!({"model":self.model,"messages":messages,"stream":self.stream});
        let field = if self.base == OPENAI_BASE {
            "max_completion_tokens"
        } else {
            "max_tokens"
        };
        body[field] = json!(limit.clamp(1, 32768));
        Ok(body)
    }
}

fn spawn<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<Receiver<Result<T>>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("kitten-api".into())
        .spawn(move || {
            let _ = tx.send(work());
        })?;
    Ok(rx)
}

fn network_error(error: reqwest::Error) -> anyhow::Error {
    if error.is_timeout() {
        anyhow!("Délai dépassé. Vérifiez le serveur et le chargement du modèle.")
    } else {
        anyhow!(
            "Connexion impossible. Vérifiez l’adresse, le certificat et le démarrage du serveur."
        )
    }
}
fn response(
    profile: &Profile,
    key: &str,
    payload: Option<Value>,
) -> Result<reqwest::blocking::Response> {
    let discovery = payload.is_none();
    profile.validate(discovery)?;
    ensure!(!profile.auth || !key.is_empty(), "Clé manquante.");
    let client = Client::builder()
        .no_proxy()
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(if discovery { 15 } else { 180 }))
        .build()
        .map_err(network_error)?;
    let mut req = if let Some(body) = payload {
        client
            .post(format!("{}/chat/completions", profile.base))
            .json(&body)
    } else {
        client.get(format!("{}/models", profile.base))
    };
    if !key.is_empty() {
        let authorization = Zeroizing::new(format!("Bearer {key}"));
        let mut value = header::HeaderValue::from_str(&authorization)
            .map_err(|_| anyhow!("Format de clé incorrect."))?;
        value.set_sensitive(true);
        req = req.header(header::AUTHORIZATION, value);
    }
    let response = req.send().map_err(network_error)?;
    let status = response.status();
    if !status.is_success() {
        let hint = match status.as_u16() {
            300..=399 => "Redirection bloquée. Vérifiez l’adresse de base.",
            401 | 403 => "Vérifiez la clé API et les droits du compte.",
            404 => "Vérifiez l’adresse et le modèle. La liste automatique peut être indisponible.",
            429 => "Limite de requêtes ou quota atteint.",
            400 | 422 => "Vérifiez que le modèle accepte les discussions et la limite de tokens.",
            _ => "Le serveur a refusé la requête.",
        };
        bail!("HTTP {} · {hint}", status.as_u16());
    }
    Ok(response)
}

const MAX: u64 = 4 * 1024 * 1024;

fn request(profile: &Profile, key: &str, payload: Option<Value>) -> Result<Value> {
    json_response(response(profile, key, payload)?, key)
}

fn json_response(response: reqwest::blocking::Response, key: &str) -> Result<Value> {
    let mut bytes = Vec::new();
    response
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| anyhow!("Réponse interrompue."))?;
    ensure!(bytes.len() <= MAX as usize, "Réponse trop volumineuse.");
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow!("La réponse du serveur n’est pas un JSON valide."))?;
    // Never echo a credential through a diagnostic, model list or conversation.
    ensure!(
        key.is_empty() || !contains_secret(&value, key),
        "Réponse masquée car le serveur a renvoyé la clé."
    );
    Ok(value)
}

fn stream_reply(
    response: impl Read,
    key: &str,
    generation: &Generation,
    local: bool,
) -> Result<Reply> {
    let mut reader = BufReader::new(response.take(MAX + 1));
    let mut line = String::new();
    let mut pending = String::new();
    let mut received = 0u64;
    let mut finish = None;
    while !generation.stopped() {
        line.clear();
        let size = reader
            .read_line(&mut line)
            .map_err(|_| anyhow!("Flux interrompu."))?;
        if size == 0 {
            break;
        }
        received += size as u64;
        ensure!(received <= MAX, "Réponse trop volumineuse.");
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if data == "[DONE]" {
            break;
        }
        let value: Value =
            serde_json::from_str(data).map_err(|_| anyhow!("Flux JSON invalide."))?;
        ensure!(
            value.get("error").is_none(),
            "Le serveur a interrompu la génération."
        );
        if let Some(reason) = value
            .pointer("/choices/0/finish_reason")
            .and_then(Value::as_str)
        {
            finish = Some(reason == "length");
        }
        if let Some(text) = value
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
        {
            pending.push_str(text);
            ensure!(
                key.is_empty() || !pending.contains(key),
                "Réponse masquée car le serveur a renvoyé la clé."
            );
            // Hold back enough bytes to catch a credential split over two events.
            let mut end = pending.len().saturating_sub(key.len().saturating_sub(1));
            while !pending.is_char_boundary(end) {
                end -= 1;
            }
            generation.append(&pending.as_bytes()[..end]);
            pending.drain(..end);
        }
    }
    if !generation.stopped() {
        ensure!(
            finish.is_some() || line.trim() == "data: [DONE]",
            "Le flux s’est terminé avant la réponse complète."
        );
        generation.append(pending.as_bytes());
    }
    let text = generation.text();
    ensure!(
        generation.stopped() || !text.trim().is_empty(),
        "Aucune réponse texte."
    );
    let detail = match finish {
        Some(true) => "Réponse limitée en tokens",
        _ if local => "Serveur local",
        _ => "API distante",
    };
    Ok(Reply {
        text,
        detail: detail.into(),
    })
}

#[test]
fn stream_reports_limit_and_masks_split_keys() {
    let response = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Dé\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"but\"},\"finish_reason\":\"length\"}]}\n\n",
        "data: [DONE]\n"
    );
    let generation = Generation::default();
    let result = stream_reply(response.as_bytes(), "", &generation, false).unwrap();
    assert_eq!(result.text, "Début");
    assert_eq!(result.detail, "Réponse limitée en tokens");
    let response = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"fragment-private-\"}}]}\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"key\"}}]}\n"
    );
    let generation = Generation::default();
    assert!(stream_reply(response.as_bytes(), "private-key", &generation, true).is_err());
    assert!(!generation.text().contains("private-"));
}
fn contains_secret(value: &Value, key: &str) -> bool {
    match value {
        Value::String(s) => s.contains(key),
        Value::Array(a) => a.iter().any(|v| contains_secret(v, key)),
        Value::Object(o) => o.values().any(|v| contains_secret(v, key)),
        _ => false,
    }
}

pub struct Editor {
    pub secret_widget: uuid::Uuid,
    pub draft: Profile,
    pub secret: Zeroizing<String>,
    pub preset: usize,
    pub editing: bool,
    pub available: Vec<String>,
    pub filter: String,
    pub pending: Option<Receiver<Result<Vec<String>>>>,
    pub status: Option<(String, bool)>,
}
impl Editor {
    pub fn new(preset: usize) -> Self {
        let choice = &PRESETS[preset];
        Self {
            secret_widget: uuid::Uuid::new_v4(),
            draft: Profile {
                id: uuid::Uuid::new_v4().to_string(),
                name: choice.name.into(),
                base: choice.base.into(),
                model: String::new(),
                auth: false,
                stream: true,
            },
            preset,
            editing: false,
            secret: Zeroizing::new(String::new()),
            available: vec![],
            filter: String::new(),
            pending: None,
            status: None,
        }
    }
    pub fn edit(profile: Profile) -> Self {
        let preset = PRESETS
            .iter()
            .position(|p| p.base == profile.base)
            .unwrap_or(PRESETS.len() - 1);
        Self {
            draft: profile,
            editing: true,
            ..Self::new(preset)
        }
    }
    fn prepared(&self, discovery: bool) -> Result<Profile> {
        let mut p = self.draft.clone();
        p.name = p.name.trim().to_owned();
        p.model = p.model.trim().to_owned();
        p.base = normalize(&p.base)?;
        let secret = self.secret.trim();
        ensure!(
            secret.is_empty()
                || (!p.name.contains(secret)
                    && !p.model.contains(secret)
                    && !p.base.contains(secret)),
            "La clé doit figurer uniquement dans le champ Clé API."
        );
        ensure!(
            secret.bytes().all(|c| c.is_ascii_graphic()),
            "Clé invalide. Vérifiez les espaces."
        );
        p.auth |= !secret.is_empty();
        p.validate(discovery)?;
        Ok(p)
    }
    pub fn test(&mut self) -> Result<()> {
        self.available.clear();
        self.filter.clear();
        self.status = None;
        let p = self.prepared(true)?;
        let secret = Zeroizing::new(self.secret.trim().to_owned());
        self.pending = Some(spawn(move || {
            let key = if secret.is_empty() { p.key()? } else { secret };
            let response = request(&p, &key, None)?;
            let list = response["data"].as_array().ok_or_else(|| {
                anyhow!("Liste non compatible. Saisissez l’identifiant du modèle manuellement.")
            })?;
            let mut ids = list
                .iter()
                .filter_map(|v| v["id"].as_str())
                .filter(|s| valid_model(s))
                .map(str::to_owned)
                .collect::<Vec<_>>();
            ids.sort();
            ids.dedup();
            ensure!(
                !ids.is_empty(),
                "Serveur joignable, aucun modèle publié. Chargez un modèle puis réessayez."
            );
            Ok(ids)
        })?);
        Ok(())
    }
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow!("Test interrompu.")),
            Ok(r) => r,
        };
        self.pending = None;
        self.status = Some(match result {
            Ok(ids) => {
                self.available = ids;
                if self.available.len() == 1 && self.draft.model.is_empty() {
                    self.draft.model.clone_from(&self.available[0]);
                }
                (
                    format!(
                        "Connexion réussie · {} modèle(s) proposé(s)",
                        self.available.len()
                    ),
                    false,
                )
            }
            Err(e) => (e.to_string(), true),
        })
    }
}

pub struct Connections {
    pub profiles: Vec<Profile>,
    pub active: Option<String>,
    pub editor: Editor,
    pub confirm: Option<usize>,
    pub limit: usize,
    #[cfg(windows)]
    pub import: crate::gguf::Import,
}
impl Connections {
    pub fn load(root: &Path) -> Result<Self> {
        let file = root.join("runs/connections.json");
        let profiles: Vec<Profile> = if file.try_exists()? {
            serde_json::from_slice(&super::storage::read_bounded(&file, 2 * 1024 * 1024)?)?
        } else {
            vec![]
        };
        let mut ids = std::collections::HashSet::new();
        for p in &profiles {
            p.validate(false)?;
            ensure!(ids.insert(&p.id), "Profil en double.");
        }
        Ok(Self {
            profiles,
            ..Self::default()
        })
    }
    pub fn current(&self) -> Option<&Profile> {
        let active = self.active.as_ref()?;
        self.profiles.iter().find(|p| p.route() == *active)
    }
    pub fn save(&mut self, root: &Path) -> Result<String> {
        // Do not overwrite an unreadable file or edits from another window.
        ensure!(
            Self::load(root)?.profiles == self.profiles,
            "Les profils ont changé. Rouvrez l’application avant de les modifier."
        );
        let p = self.editor.prepared(false)?;
        let id = p.route();
        let mut profiles = self.profiles.clone();
        let previous = profiles.iter().position(|v| v.id == p.id);
        if let Some(i) = previous {
            ensure!(
                profiles[i].base == p.base,
                "Créez un nouveau profil pour changer de serveur."
            );
            profiles[i] = p.clone();
        } else {
            profiles.push(p.clone())
        }
        let secret = self.editor.secret.trim();
        if !secret.is_empty() {
            p.save_key(secret)?;
        }
        if let Err(e) = history::store(&root.join("runs/connections.json"), &profiles) {
            if !secret.is_empty() && previous.is_none_or(|i| !self.profiles[i].auth) {
                p.forget()?;
            }
            return Err(e);
        }
        self.profiles = profiles;
        self.confirm = None;
        self.editor = Editor::new(0);
        Ok(id)
    }
    pub fn remove(&mut self, root: &Path, index: usize) -> Result<()> {
        ensure!(
            Self::load(root)?.profiles == self.profiles,
            "Les profils ont changé. Rouvrez l’application avant de les modifier."
        );
        let mut profiles = self.profiles.clone();
        let p = profiles.remove(index);
        p.forget()?;
        history::store(&root.join("runs/connections.json"), &profiles)?;
        if p.id == self.editor.draft.id {
            self.editor = Editor::new(0);
        }
        self.profiles = profiles;
        self.confirm = None;
        Ok(())
    }
}
impl Default for Connections {
    fn default() -> Self {
        Self {
            profiles: vec![],
            active: None,
            editor: Editor::new(0),
            confirm: None,
            limit: 2048,
            #[cfg(windows)]
            import: Default::default(),
        }
    }
}
