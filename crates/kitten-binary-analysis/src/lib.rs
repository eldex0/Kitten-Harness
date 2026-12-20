use anyhow::{Result, ensure};
use object::{Object, ObjectSection, ObjectSymbol};
use std::{fmt::Write, fs, path::Path};

/// Read metadata only. Never load, decompress sections, or execute the file.
pub fn inspect(path: &Path) -> Result<String> {
    ensure!(fs::metadata(path)?.len() <= 256 << 20, "limite de 256 Mio");
    let bytes = fs::read(path)?;
    let file = object::File::parse(&*bytes)?;
    let mut out = format!(
        "{:?} {:?} {:?} {} bytes\n",
        file.format(),
        file.architecture(),
        file.kind(),
        bytes.len()
    );
    for s in file.sections().take(64) {
        writeln!(
            out,
            "{:?} {:?} {} bytes",
            s.name().unwrap_or("?"),
            s.kind(),
            s.size()
        )?;
    }
    for sym in file
        .symbols()
        .filter(|s| s.is_definition() && s.kind() == object::SymbolKind::Text)
        .take(16)
    {
        writeln!(out, "fn {:?}", sym.name().unwrap_or("?"))?;
    }
    Ok(out)
}
#[test]
fn own_binary() {
    let info = inspect(&std::env::current_exe().unwrap()).unwrap();
    assert!(info.contains("bytes"));
}
