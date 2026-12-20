//! Keep the window event loop running while Windows displays a file dialog.
use super::*;
use std::path::Path;

pub(super) enum Dialog {
    Dataset,
    Gguf,
    Excerpt,
    Export(String),
    Waiting(Receiver<Option<Selection>>),
}

pub(super) enum Selection {
    Dataset(PathBuf),
    Gguf(PathBuf),
    Excerpt(PathBuf),
    Export(Result<String, String>),
}

fn export(file: &Path, text: &str) -> Result<String, String> {
    if !file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
    {
        return Err("Choisissez un fichier .txt pour l’export.".into());
    }
    std::fs::write(file, text).map_err(|error| format!("Export impossible. {error}"))?;
    Ok(format!("Discussion exportée dans {}.", file.display()))
}

impl Harness {
    pub(super) fn update_dialog(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let Some(request) = self.dialog.take() else {
            return;
        };
        if let Dialog::Waiting(rx) = request {
            match rx.try_recv() {
                Ok(Some(Selection::Dataset(file))) => self.plan.data = file,
                Ok(Some(Selection::Gguf(file))) => {
                    if let Err(error) = self.connections.import.start(file) {
                        self.connections.editor.status = Some((error.to_string(), true));
                    }
                }
                Ok(Some(Selection::Excerpt(file))) => {
                    if let Err(error) = self.writing.attach(&file) {
                        self.notice = Some((format!("Lecture impossible. {error}"), true));
                    }
                }
                Ok(Some(Selection::Export(result))) => {
                    self.notice = Some(match result {
                        Ok(message) => (message, false),
                        Err(error) => (error, true),
                    });
                }
                Ok(None) => {}
                Err(TryRecvError::Disconnected) => {
                    self.notice = Some(("Sélection de fichier interrompue.".into(), true));
                }
                Err(TryRecvError::Empty) => {
                    self.dialog = Some(Dialog::Waiting(rx));
                    ctx.request_repaint_after(Duration::from_millis(200));
                    return;
                }
            }
            ctx.request_repaint();
            return;
        }
        // Capture the owner on its UI thread. Windows disables it while the
        // dialog is open, but it can still paint its custom title bar.
        let picker = rfd::FileDialog::new().set_parent(frame);
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        let worker = std::thread::Builder::new()
            .name("file-dialog".into())
            .spawn(move || {
                let result = match request {
                    Dialog::Dataset => picker
                        .add_filter("Données Kitten", &["jsonl"])
                        .pick_file()
                        .map(Selection::Dataset),
                    Dialog::Gguf => picker
                        .set_title("Importer un modèle GGUF dans Ollama")
                        .add_filter("Modèles GGUF", &["gguf"])
                        .pick_file()
                        .map(Selection::Gguf),
                    Dialog::Excerpt => picker
                        .set_title("Choisir un fichier texte")
                        .pick_file()
                        .map(Selection::Excerpt),
                    Dialog::Export(text) => picker
                        .set_title("Exporter la discussion")
                        .add_filter("Fichier texte", &["txt"])
                        .set_file_name("Discussion Kitten.txt")
                        .save_file()
                        .map(|file| Selection::Export(export(&file, &text))),
                    Dialog::Waiting(_) => unreachable!(),
                };
                let _ = tx.send(result);
                repaint.request_repaint();
            });
        match worker {
            Ok(_) => self.dialog = Some(Dialog::Waiting(rx)),
            Err(error) => self.notice = Some((format!("Ouverture impossible. {error}"), true)),
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_preserves_text_and_rejects_other_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let text = "Vous\n\nÇa va ?\n\n";
        let file = dir.path().join("Discussion.TXT");
        export(&file, text).unwrap();
        assert_eq!(std::fs::read_to_string(file).unwrap(), text);
        let other = dir.path().join("data.jsonl");
        std::fs::write(&other, "{}").unwrap();
        assert!(export(&other, text).is_err());
        assert_eq!(std::fs::read_to_string(other).unwrap(), "{}");
    }
}
