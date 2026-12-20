# Kitten Harness

[**Download the Windows x64 installer**](https://github.com/eldex0/Kitten-Harness/releases/download/v1.0.0/Kitten-Harness-1.0.0-Setup-x64.exe) · [Release notes](https://github.com/eldex0/Kitten-Harness/releases/tag/v1.0.0) · [Source archive](https://github.com/eldex0/Kitten-Harness/releases/download/v1.0.0/Kitten-Harness-1.0.0-source.zip) · [Installer checksum](https://github.com/eldex0/Kitten-Harness/releases/download/v1.0.0/SHA256SUMS.txt)

Kitten Harness is a Windows desktop app for running, training, and connecting AI models. It is built in Rust and includes two Kitten Mini demos that run offline.

- Chat, generate, fix, and explain code.
- Connect to local models through Ollama or LM Studio, import a GGUF file through Ollama, or connect to a Chat Completions-compatible API.
- Train and evaluate Kitten Mini locally. The included demos are intended to show the workflow and can give incorrect or repetitive answers.

## Install on Windows

Run `Kitten-Harness-1.0.0-Setup-x64.exe`, choose one of the 20 interface languages, and select **Install**. Open **Kitten Harness 1.0.0** from the Start menu. The installer runs for your Windows account and is unsigned. You can compare the output of `Get-FileHash .\Kitten-Harness-1.0.0-Setup-x64.exe` with `SHA256SUMS.txt`.

## Build from source

On Windows x64, install the Rust MSVC toolchain and the C++ build tools. From the repository root, build the desktop app and CPU engine:

```powershell
cargo build --release --locked -p kitten-cli -p kitten-harness
cargo test --workspace --locked
```

From the same directory, run `.\target\release\kitten-harness.exe`. To run the included demo models immediately, use the Windows installer. A source build can train a new Mini checkpoint or connect to a model server.

[App guide (French)](docs/harness.md) · [Installer and packaging guide (French)](docs/installation-personnalisee.md) · [Demo data (French)](data/README.md)
