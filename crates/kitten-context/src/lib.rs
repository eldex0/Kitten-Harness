use anyhow::{Result, ensure};
use ignore::WalkBuilder;
use kitten_code_tools::{dependency, snippets};
use kitten_tokenizer::Tokenizer;
use std::{collections::HashSet, fs, path::Path};

pub fn select(root: &Path, query: &str, budget: usize, tok: &Tokenizer) -> Result<String> {
    ensure!(
        root.is_dir() && !query.trim().is_empty(),
        "répertoire ou requête invalide"
    );
    let mut candidates = Vec::new();
    let walk = WalkBuilder::new(root)
        .require_git(false)
        .max_filesize(Some(256 * 1024))
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some("target" | "node_modules" | "vendor" | "dist" | "runs" | ".git")
            )
        })
        .build();
    for entry in walk {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type().is_some_and(|t| t.is_file())
            || !matches!(
                path.extension().and_then(|x| x.to_str()),
                Some(
                    "rs" | "py"
                        | "cpp"
                        | "cc"
                        | "c"
                        | "h"
                        | "hpp"
                        | "js"
                        | "ts"
                        | "tsx"
                        | "jsx"
                        | "asm"
                        | "s"
                        | "S"
                )
            )
        {
            continue;
        }
        let Ok(src) = fs::read_to_string(path) else {
            continue;
        };
        let deps = src
            .lines()
            .filter(|s| dependency(s))
            .take(4)
            .collect::<Vec<_>>()
            .join("\n");
        for (score, line, snip) in snippets(&src, query) {
            candidates.push((
                score,
                path.strip_prefix(root)?.to_owned(),
                line,
                snip,
                deps.clone(),
            ));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut seen = HashSet::new();
    let mut files = HashSet::new();
    let mut out = String::new();
    for (_, path, n, snip, deps) in candidates {
        if !seen.insert(snip.clone()) {
            continue;
        }
        let header = format!("{}:{}\n", path.display(), n);
        for imports in [if files.contains(&path) { "" } else { &deps }, ""] {
            let next = format!("{out}{header}{imports}\n{snip}\n");
            if tok.encode(&next).len() <= budget {
                files.insert(path.clone());
                out = next;
                break;
            }
        }
    }
    Ok(out)
}

/// Pin explicit constraints, then retain recent turns and first lines of older turns.
pub fn history(
    constraints: &str,
    turns: &[String],
    budget: usize,
    tok: &Tokenizer,
) -> Result<String> {
    ensure!(
        tok.encode(constraints).len() <= budget,
        "contraintes trop longues"
    );
    let mut out = String::new();
    for turn in turns.iter().rev() {
        for piece in [turn.as_str(), turn.lines().next().unwrap_or("")] {
            let next = format!("{piece}\n{out}");
            if tok.encode(&format!("{constraints}{next}")).len() <= budget {
                out = next;
                break;
            }
        }
    }
    Ok(format!("{constraints}{out}"))
}
#[test]
fn pins_rules() {
    let tok = Tokenizer::default();
    let s = history("Rust\n", &["old\nmore".into(), "new".into()], 13, &tok).unwrap();
    assert_eq!(s, "Rust\nold\nnew\n");
}
