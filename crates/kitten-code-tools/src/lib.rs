//! Lexical heuristics; no assumption that the project compiles.
pub fn dependency(line: &str) -> bool {
    [
        "use ",
        "pub use ",
        "extern crate ",
        "import ",
        "from ",
        "#include ",
        "mod ",
        "require(",
    ]
    .iter()
    .any(|x| line.trim_start().starts_with(x))
}
pub fn declaration(line: &str) -> bool {
    let l = line.trim_start();
    [
        "fn ",
        "def ",
        "function ",
        "struct ",
        "enum ",
        "class ",
        "trait ",
        "impl ",
        "interface ",
        "type ",
    ]
    .iter()
    .any(|k| l.starts_with(k) || l.contains(&format!(" {k}")))
        || (l.contains('(') && (l.ends_with('{') || l.contains(") {")) && !l.starts_with("if "))
        || (l.ends_with(':') && !l.contains(' '))
}
pub fn snippets(source: &str, query: &str) -> Vec<(usize, usize, String)> {
    let terms: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| s.len() > 1)
        .map(str::to_lowercase)
        .collect();
    let lines: Vec<_> = source.lines().collect();
    let mut out = Vec::new();
    let mut last = None;
    for (i, line) in lines.iter().enumerate() {
        let decl = declaration(line);
        if decl {
            last = Some(i);
        }
        let lower = line.to_lowercase();
        let hits = terms.iter().filter(|s| lower.contains(s.as_str())).count();
        if hits == 0 {
            continue;
        }
        let mut snippet = String::new();
        if let Some(j) = last
            && j + 2 < i
        {
            snippet.push_str(lines[j]);
            snippet.push('\n');
        }
        let start = if decl { i } else { i.saturating_sub(1) };
        snippet.push_str(&lines[start..lines.len().min(i + 3)].join("\n"));
        out.push((hits * 4 + usize::from(decl) * 3, start + 1, snippet));
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.0));
    out.truncate(4);
    out
}
#[test]
fn prefers_declaration() {
    assert_eq!(snippets("run();\npub fn run() {}", "run")[0].1, 2);
}
