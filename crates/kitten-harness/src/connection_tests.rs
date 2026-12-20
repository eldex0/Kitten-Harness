use super::connections::{Connections, Editor, PRESETS};
use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;
use tempfile::tempdir;

// A loopback-only fake service. No real credentials or paid requests.
fn server(status: &'static str, reply: Value) -> (String, thread::JoinHandle<String>) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/v1", socket.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let (mut client, _) = socket.accept().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&client);
        let mut req = String::new();
        let mut len = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if let Some(size) = line.to_lowercase().strip_prefix("content-length:") {
                len = size.trim().parse::<usize>().unwrap();
            }
            req.push_str(&line);
            if line == "\r\n" {
                break;
            }
        }
        let mut body = vec![0; len];
        reader.read_exact(&mut body).unwrap();
        req.push_str(std::str::from_utf8(&body).unwrap());
        let reply = reply.to_string();
        write!(client,"HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).unwrap();
        req
    });
    (endpoint, handle)
}
fn editor(url: String) -> Editor {
    let mut e = Editor::new(PRESETS.len() - 1);
    e.draft.base = url;
    e.draft.model = "test-mini".into();
    e
}
fn probe(e: &mut Editor) -> anyhow::Result<Vec<String>> {
    e.test()?;
    e.pending
        .take()
        .unwrap()
        .recv_timeout(Duration::from_secs(15))
        .unwrap()
}

#[test]
fn discovery_uses_only_the_chosen_server_and_deduplicates_models() {
    let (url, server) = server("200 OK", json!({"data":[{"id":"z"},{"id":"a"},{"id":"z"}]}));
    let mut e = editor(url);
    e.secret.push_str("fictional-test-token");
    assert_eq!(probe(&mut e).unwrap(), ["a", "z"]);
    let req = server.join().unwrap();
    assert!(req.starts_with("GET /v1/models HTTP/1.1"));
    assert!(
        req.to_lowercase()
            .contains("authorization: bearer fictional-test-token\r\n")
    );
    assert!(!req.contains("messages"));
}

#[test]
fn rejects_insecure_addresses_missing_keys_and_ambiguous_urls() {
    for base in [
        "http://outside.invalid/v1",
        "http://localhost.example.com/v1",
        "https://user:pass@example.com",
        "https://example.com/v1?key=value",
        "file:///tmp",
        "https://example.com/v1/chat/completions",
    ] {
        assert!(editor(base.into()).test().is_err());
    }
    for (index, preset) in PRESETS.iter().enumerate() {
        if preset.requires_key {
            assert!(
                Editor::new(index)
                    .test()
                    .unwrap_err()
                    .to_string()
                    .contains("clé API")
            );
        }
    }
    let root = tempdir().unwrap();
    let mut profiles = Connections {
        editor: editor("http://localhost:9000/v1/".into()),
        ..Default::default()
    };
    profiles.save(root.path()).unwrap();
    assert_eq!(profiles.profiles[0].base, "http://127.0.0.1:9000/v1");
}

#[test]
fn errors_never_echo_keys_and_redirects_are_refused() {
    for code in [
        "401 Unauthorized",
        "302 Found\r\nLocation: http://127.0.0.1:1/v1",
        "200 OK",
    ] {
        let (url, server) = server(code, json!({"data":[{"id":"fake-test-secret"}]}));
        let mut e = editor(url);
        e.secret.push_str("fake-test-secret");
        let err = probe(&mut e).unwrap_err().to_string();
        assert!(!err.contains("fake-test-secret"));
        if !code.starts_with("200") {
            assert!(err.contains(&code[..3]));
        }
        server.join().unwrap();
    }
}

#[test]
fn connected_chat_persists_with_correct_roles_then_becomes_read_only_on_removal() {
    let (url, server) = server(
        "200 OK",
        json!({"choices":[{"message":{"content":"Réponse test"}}]}),
    );
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut app = Harness::new(&ctx, dir.path().to_owned());
    app.connections.editor = editor(url);
    app.connections.active = Some(app.connections.save(dir.path()).unwrap());
    for i in 0..8 {
        app.messages.push(Message {
            label: if i % 2 == 0 { "Vous" } else { "Bot" }.into(),
            text: format!("tour{i}"),
            detail: "privé".into(),
        });
    }
    app.prompt = "Question été".into();
    app.send().unwrap();
    for _ in 0..500 {
        app.poll(&ctx);
        if app.job.is_none() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(app.job.is_none());
    assert_eq!(app.messages.last().unwrap().text, "Réponse test");
    let request = server.join().unwrap();
    assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
    assert!(!request.to_lowercase().contains("authorization:"));
    assert!(!request.contains("privé"));
    let data: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(data["messages"].as_array().unwrap().len(), 7);
    assert_eq!(
        data["messages"][0],
        json!({"role":"user","content":"tour2"})
    );
    assert_eq!(data["messages"][5]["role"], "assistant");
    assert_eq!(data["messages"][6]["content"], "Question été");
    assert_eq!(data["model"], "test-mini");
    let id = std::fs::read_dir(dir.path().join("runs/history"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    let mut reopened = Harness::new(&ctx, dir.path().to_owned());
    assert!(reopened.connections.active.is_none());
    reopened.open_chat(id).unwrap();
    assert!(reopened.can_chat());
    reopened.connections.remove(dir.path(), 0).unwrap();
    reopened.open_chat(id).unwrap();
    assert!(!reopened.can_chat());
    assert_eq!(reopened.messages.len(), 10);
    assert!(reopened.send().is_err());
}

#[cfg(windows)]
#[test]
#[ignore = "Uses a disposable Windows credential with a randomly generated ID"]
fn disposable_windows_credential_survives_restart_and_is_removed() {
    let root = tempdir().unwrap();
    let (url, server) = server("200 OK", json!({"data":[{"id":"test-mini"}]}));
    let mut profiles = Connections {
        editor: editor(url),
        ..Default::default()
    };
    profiles
        .editor
        .secret
        .push_str("temporary-integration-test-value");
    profiles.save(root.path()).unwrap();
    let mut restored = Connections::load(root.path()).unwrap();
    let mut draft = Editor::edit(restored.profiles[0].clone());
    let result = probe(&mut draft);
    let mut changed = Editor::edit(restored.profiles[0].clone());
    changed.draft.base = "http://127.0.0.1:1/v1".to_string();
    let redirected = probe(&mut changed);
    restored.remove(root.path(), 0).unwrap();
    assert_eq!(result.unwrap(), ["test-mini"]);
    assert!(
        server
            .join()
            .unwrap()
            .contains("Bearer temporary-integration-test-value")
    );
    assert!(
        redirected
            .unwrap_err()
            .to_string()
            .contains("Clé indisponible")
    );
    assert!(
        probe(&mut draft)
            .unwrap_err()
            .to_string()
            .contains("Clé indisponible")
    );
    assert!(
        !serde_json::to_string(&profiles.profiles)
            .unwrap()
            .contains("temporary-integration-test-value")
    );
}
