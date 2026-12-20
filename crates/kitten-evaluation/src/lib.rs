use anyhow::{Result, ensure};
use serde::Serialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    thread::{self, JoinHandle},
};

/// Only simple arithmetic can enter the compiler. No generated program is executed.
fn compile(source: &str) -> Result<bool> {
    let mut child = Command::new("rustc")
        .args([
            "--crate-type=lib",
            "--emit=metadata",
            "--edition=2024",
            "-o",
            "-",
            "-",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .stdout(Stdio::null())
        .spawn()?;
    child.stdin.take().unwrap().write_all(source.as_bytes())?;
    Ok(child.wait()?.success())
}

#[derive(Serialize, Default)]
pub struct Evaluation {
    tasks: usize,
    compiled: usize,
    passed: usize,
    fixes: usize,
    correct_fixes: usize,
    tokens: usize,
    tokens_per_success: Option<f64>,
    outputs: Vec<serde_json::Value>,
}
pub fn evaluate(
    mut generate: impl FnMut(&str, bool) -> Result<(String, usize)>,
) -> Result<Evaluation> {
    ensure!(
        compile("const _: () = assert!(1 + 1 == 2);")?,
        "rustc indisponible"
    );
    let mut report = Evaluation::default();
    for (name, args, tests) in [
        (
            "next",
            "n: i32",
            "assert!(next(3)==4 && next(-1)==0 && next(0)==1)",
        ),
        (
            "twice",
            "n: i32",
            "assert!(twice(3)==6 && twice(-1)==-2 && twice(0)==0)",
        ),
        (
            "product",
            "a: i32, b: i32",
            "assert!(product(2,3)==6 && product(3,-1)==-3 && product(0,5)==0)",
        ),
    ] {
        let prefix = format!("fn {name}({args}) -> i32 {{");
        let (output, tokens) = generate(&prefix, false)?;
        report.tokens += tokens;
        report.tasks += 1;
        let mut compiled = false;
        let mut passed = false;
        if let Some(expr) = output.trim().strip_suffix('}')
            && expr.len() <= 96
            && expr
                .chars()
                .all(|c| "abnx0123456789 +-*/%&|^\n\t".contains(c))
            && !expr.contains("//")
            && !expr.contains("/*")
        {
            let source = format!("const {prefix}{expr}}}");
            compiled = compile(&source)?;
            if compiled {
                passed = compile(&format!("{source}\nconst _: () = {tests};"))?;
            }
        }
        report.compiled += usize::from(compiled);
        report.passed += usize::from(passed);
        report.outputs.push(serde_json::json!({"name":name,"output":output,"compiled":compiled,"passed":passed,"tokens":tokens}));
    }
    for (name, op) in [("sub", "-"), ("mul", "*")] {
        let q = format!("Corrige\nfn {name}(a: i32, b: i32) -> i32 {{ a + b }}");
        let (output, tokens) = generate(&q, true)?;
        let ok = output.trim() == format!("- a + b\n+ a {op} b");
        report.correct_fixes += usize::from(ok);
        report.fixes += 1;
        report.tokens += tokens;
        report
            .outputs
            .push(serde_json::json!({"fix":name,"output":output,"exact":ok,"tokens":tokens}));
    }
    let successes = report.passed + report.correct_fixes;
    if successes > 0 {
        report.tokens_per_success = Some(report.tokens as f64 / successes as f64);
    }
    Ok(report)
}

pub fn cost(tokens: u64, measured_tps: f64, hourly_usd: f64) -> Result<serde_json::Value> {
    ensure!(
        tokens > 0
            && measured_tps.is_finite()
            && measured_tps > 0.
            && hourly_usd.is_finite()
            && hourly_usd >= 0.,
        "valeurs invalides"
    );
    let hours = tokens as f64 / measured_tps / 3600.;
    Ok(serde_json::json!({"compute_hours":hours,"compute_usd":hours*hourly_usd}))
}

/// Global memory on the first NVIDIA device, not process attribution.
pub struct GpuMonitor(Child, Option<JoinHandle<Option<u32>>>);
impl GpuMonitor {
    pub fn start() -> Option<Self> {
        let mut child = Command::new("nvidia-smi")
            .args([
                "-i",
                "0",
                "--query-gpu=memory.used",
                "--format=csv,noheader,nounits",
                "-lms",
                "100",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        let worker = thread::spawn(move || {
            BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
                .filter_map(|line| line.trim().parse::<u32>().ok())
                .max()
        });
        Some(Self(child, Some(worker)))
    }
    pub fn peak(mut self) -> Option<u32> {
        let _ = self.0.kill();
        let _ = self.0.wait();
        self.1.take()?.join().ok()?
    }
}
impl Drop for GpuMonitor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
pub fn peak_rss_bytes() -> Option<usize> {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    // SAFETY: pseudo-handle for this process, output buffer lives through the call.
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
    };
    (ok != 0).then_some(counters.PeakWorkingSetSize)
}
#[cfg(not(windows))]
pub fn peak_rss_bytes() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    Some(line.split_whitespace().nth(1)?.parse::<usize>().ok()? * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic() {
        assert_eq!(cost(36000, 10., 2.).unwrap()["compute_usd"], 2.);
        assert!(cost(1, 0., 1.).is_err());
    }
    #[test]
    fn compiler_and_assertions() {
        let r = evaluate(|q, _| {
            Ok((
                if q.starts_with("fn next") {
                    " n + 1 }"
                } else if q.starts_with("fn twice") {
                    " n }"
                } else {
                    "invalid!"
                }
                .to_string(),
                5,
            ))
        })
        .unwrap();
        assert_eq!((r.compiled, r.passed, r.correct_fixes), (2, 1, 0));
    }
}
