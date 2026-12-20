use super::*;
use std::process::Command;

#[derive(Default)]
pub struct Comparison {
    pub open: bool,
    selected: [Option<PathBuf>; 2],
    prompt: String,
    tool: usize,
    second: Option<(Command, Vec<u8>)>,
    answers: [Option<anyhow::Result<Reply>>; 2],
}

impl Comparison {
    fn start(&mut self, root: &std::path::Path, prefs: &Preferences) -> anyhow::Result<Job> {
        anyhow::ensure!(
            !self.prompt.trim().is_empty(),
            "Saisissez une demande commune."
        );
        anyhow::ensure!(
            self.selected[0] != self.selected[1],
            "Choisissez deux sauvegardes distinctes."
        );
        let build = |dir: &Option<PathBuf>| -> anyhow::Result<(Command, Vec<u8>)> {
            let cp = dir
                .as_ref()
                .filter(|d| d.join("model.safetensors").is_file())
                .ok_or_else(|| anyhow::anyhow!("Choisissez deux sauvegardes disponibles."))?;
            let mut cmd = command(root, prefs.cuda)?;
            cmd.arg("--checkpoint")
                .arg(cp)
                .args(["--max-new", &prefs.limit.to_string()]);
            if prefs.grammar && matches!(self.tool, 1 | 2) {
                cmd.arg("--rust-expr");
            }
            let request =
                generation::private_request(&mut cmd, TOOLS[self.tool].0, &self.prompt, "")?;
            Ok((cmd, request))
        };
        let (first, request) = build(&self.selected[0])?;
        self.second = Some(build(&self.selected[1])?);
        let rx = generation::launch(first, generation::Generation::default(), request)?;
        self.answers = [None, None];
        Ok(Job {
            task: Task::Compare { index: 0 },
            rx,
        })
    }
    pub(super) fn complete(
        &mut self,
        index: usize,
        result: anyhow::Result<Reply>,
        job: &mut Option<Job>,
        closing: bool,
    ) {
        self.answers[index] = Some(result);
        if let Some((cmd, request)) = self.second.take()
            && !closing
        {
            match generation::launch(cmd, generation::Generation::default(), request) {
                Ok(rx) => {
                    *job = Some(Job {
                        task: Task::Compare { index: 1 },
                        rx,
                    })
                }
                Err(error) => self.answers[1] = Some(Err(error)),
            }
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "Requires a portable test directory in KITTEN_TEST_PACKAGE"]
fn packaged_models_and_training_smoke() {
    use std::{fs, time::Instant};
    let source = PathBuf::from(
        std::env::var_os("KITTEN_TEST_PACKAGE").expect("Extract the portable package first"),
    );
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    // Test against an isolated copy, never write to the original training sessions.
    for path in [
        "kitten.exe",
        "configs/mini.json",
        "data/demo.jsonl",
        "runs/dialogue-fr/step-004000/state.json",
        "runs/dialogue-fr/step-004000/model.safetensors",
        "runs/documents/step-006000/state.json",
        "runs/documents/step-006000/model.safetensors",
    ] {
        let dest = root.join(path);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(source.join(path), dest).unwrap();
    }
    let ctx = Context::default();
    let mut app = Harness::new(&ctx, root.to_owned());
    let wait = |app: &mut Harness| {
        let start = Instant::now();
        while app.job.is_some() {
            app.poll(&ctx);
            assert!(start.elapsed() < Duration::from_secs(90));
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    app.comparison.selected = [
        Some(app.models[0].dir.clone()),
        Some(app.models[1].dir.clone()),
    ];
    app.comparison.prompt = "salut".into();
    app.job = Some(app.comparison.start(root, &app.prefs).unwrap());
    wait(&mut app);
    for result in &app.comparison.answers {
        assert!(result.as_ref().unwrap().is_ok());
    }
    assert!(app.comparison.answers.iter().any(|r| {
        r.as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .text
            .starts_with("Salut")
    }));
    assert!(app.messages.is_empty());
    app.plan.steps = 8;
    app.plan.every = 4;
    app.check_training(true);
    wait(&mut app);
    assert_eq!(app.run_status, "Terminé", "{:?}", app.notice);
    assert_eq!(app.trace.points.last().unwrap().step, 8);
    assert!(
        app.trace
            .session
            .join("step-000008/model.safetensors")
            .exists()
    );
}

impl Harness {
    pub(super) fn compare_page(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let c = &mut self.comparison;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Comparer deux sauvegardes", 17.));
            if nav_link(ui, tr("Retour"), false).clicked() {
                c.open = false;
            }
        });
        ui.separator();
        ScrollArea::vertical().id_salt("comparison").show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.label(muted("Kitten Mini · Deux calculs locaux successifs, sans historique ni appel API."));
            if self.models.len()<2{
                ui.label(muted("Deux sauvegardes sont nécessaires.").color(p.orange));
                return;
            }
            ui.add_enabled_ui(self.job.is_none(),|ui|{
                ui.set_width(ui.available_width());
                let previous=c.selected.clone();
                ui.columns(2,|cols|{
                    for (i,col) in cols.iter_mut().enumerate(){
                        let pick=&mut c.selected[i];
                        if !self.models.iter().any(|m|Some(&m.dir)==pick.as_ref()){
                            *pick=Some(self.models[i].dir.clone());
                        }
                        col.label(bold(if i==0{"Modèle A"}else{"Modèle B"},13.));
                        let title=self.models.iter().find(|m|Some(&m.dir)==pick.as_ref()).map(Snapshot::title).unwrap_or_default();
                        ComboBox::from_id_salt(("compare",i)).selected_text(title).truncate().width(col.available_width()).show_ui(col,|ui|{
                            for m in &self.models{ui.selectable_value(pick,Some(m.dir.clone()),m.title());}
                        });
                    }
                });
                let old=c.tool;
                ui.horizontal_wrapped(|ui|{
                    for (idx,(_,label)) in TOOLS[..4].iter().enumerate(){
                        if nav_link(ui,tr(label),c.tool==idx).clicked(){c.tool=idx;}
                    }
                });
                let changed=ui.add(TextEdit::multiline(&mut c.prompt).desired_width(f32::INFINITY).desired_rows(3).hint_text("Même demande pour les deux modèles…")).changed();
                if changed||old!=c.tool||previous!=c.selected{c.answers=[None,None];}
                if pill_button(ui,"Lancer la comparaison",true).clicked(){
                    self.notice=None;
                    match c.start(&self.root,&self.prefs){
                        Ok(job)=>self.job=Some(job),
                        Err(e)=>self.notice=Some((e.to_string(),true)),
                    }
                }
            });
            ui.separator();
            ui.columns(2,|cols|{
                for (i,col) in cols.iter_mut().enumerate(){
                    col.label(bold(if i==0{"Réponse A"}else{"Réponse B"},14.).color(p.mint));
                    match &c.answers[i]{
                        Some(Ok(reply))=>{
                            col.add(Label::new(RichText::new(&reply.text).monospace()).wrap().selectable(true));
                            col.label(muted(&reply.detail));
                        }
                        Some(Err(e))=>{col.label(muted(e.to_string()).color(p.orange));}
                        None if matches!(&self.job,Some(Job{task:Task::Compare{index},..}) if *index==i)=>{col.spinner();}
                        None=>{col.label(muted("En attente"));}
                    }
                }
            });
        });
    }
}
