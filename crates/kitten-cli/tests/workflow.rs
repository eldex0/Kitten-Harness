use std::{fs, path::Path, process::Command};

fn kitten(args: &[&str], ok: bool) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result = Command::new(env!("CARGO_BIN_EXE_kitten"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        result.status.success(),
        ok,
        "{args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8_lossy(&result.stdout).into_owned()
}

#[test]
fn cooperative_stop_writes_a_complete_checkpoint() {
    let tmp = tempfile::tempdir().unwrap();
    let stop = tmp.path().join("STOP");
    fs::write(&stop, []).unwrap();
    kitten(
        &[
            "train",
            "--steps",
            "20",
            "--stop-file",
            stop.to_str().unwrap(),
            "--out",
            tmp.path().to_str().unwrap(),
        ],
        true,
    );
    for name in ["network.bin", "adam.bin", "model.safetensors", "state.json"] {
        assert!(tmp.path().join("step-000001").join(name).is_file());
    }
    assert!(!tmp.path().join("step-000020").exists());
}

#[test]
fn profiles_and_budget() {
    for (name, n) in [
        ("mini", "106816"),
        ("1b", "986793984"),
        ("3b", "2925702144"),
        ("5b", "5097913856"),
    ] {
        let text = kitten(&["inspect", &format!("configs/{name}.json")], true);
        assert!(text.contains(&format!("parameters={n} ")));
    }
    kitten(
        &["train", "--config", "configs/5b.json", "--steps", "1"],
        false,
    );
}

#[test]
fn train_resume_generate_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap();
    let first = format!("{dir}/step-000001");
    let last = format!("{dir}/step-000002");
    let replay = format!("{dir}/replay");
    let opts = [
        "train",
        "--steps",
        "2",
        "--save-every",
        "1",
        "--seq",
        "8",
        "--batch",
        "1",
        "--out",
    ];
    kitten(&[&opts[..], &[dir]].concat(), true);
    kitten(&[&opts[..], &[&replay, "--resume", &first]].concat(), true);
    let src = format!("{last}/model.safetensors");
    // Burn serializes a hash map. The order of JSON metadata fields can vary.
    fn parts(file: &[u8]) -> (serde_json::Value, &[u8]) {
        let end = 8 + u64::from_le_bytes(file[..8].try_into().unwrap()) as usize;
        (serde_json::from_slice(&file[8..end]).unwrap(), &file[end..])
    }
    let original = fs::read(&src).unwrap();
    let resumed = fs::read(format!("{replay}/step-000002/model.safetensors")).unwrap();
    let (a, weights) = parts(&original);
    let (b, reloaded) = parts(&resumed);
    assert_eq!(a, b);
    assert!(weights == reloaded, "weights changed on resume");
    kitten(
        &[
            "train",
            "--init-from",
            &last,
            "--out",
            &format!("{dir}/sft"),
            "--stage",
            "instruct",
            "--documents",
            "--batch",
            "1",
            "--steps",
            "1",
            "--seq",
            "8",
        ],
        true,
    );
    kitten(
        &["generate", "fn", "--checkpoint", &last, "--max-new", "3"],
        true,
    );
    kitten(
        &[
            "generate",
            "fn",
            "--checkpoint",
            &last,
            "--context",
            "2",
            "--max-new",
            "3",
        ],
        false,
    );
    for bits in ["4", "8"] {
        let dest = format!("{dir}/q{bits}");
        fs::create_dir(&dest).unwrap();
        fs::copy(format!("{last}/state.json"), format!("{dest}/state.json")).unwrap();
        let packed = format!("{dest}/packed.safetensors");
        kitten(&["quantize", &src, &packed, "--bits", bits], true);
        assert!(fs::metadata(&packed).unwrap().len() < fs::metadata(&src).unwrap().len());
        kitten(
            &["restore", &packed, &format!("{dest}/model.safetensors")],
            true,
        );
        kitten(
            &[
                "generate",
                "fn",
                "--suffix",
                "}",
                "--checkpoint",
                &dest,
                "--max-new",
                "2",
            ],
            true,
        );
    }
    let text = kitten(
        &[
            "search",
            "ShapeConfig",
            "--root",
            "crates/kitten-model",
            "--checkpoint",
            &last,
            "--budget",
            "200",
        ],
        true,
    );
    assert!(text.contains("ShapeConfig"));
}
