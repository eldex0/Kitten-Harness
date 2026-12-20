# Build the standalone Rust installer. Run from the repository root.
param([switch]$SkipAppBuild)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$target='x86_64-pc-windows-msvc'
$env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$env:USERPROFILE=/build","-Ctarget-feature=+crt-static","-Clink-arg=/PDBALTPATH:%_PDB%") -join [char]31
$env:CARGO_TARGET_DIR=Join-Path (Get-Location) 'target/alpha-build'
$env:CARGO_NET_OFFLINE='true'
$bin="$env:CARGO_TARGET_DIR/$target/release"
$base=(Resolve-Path -LiteralPath 'dist/1.5.0/Kitten-Harness-1.5.0-x64-portable.zip').Path
$expected='37dda93434e3e25431f9755b42969a152ba6af104e8efa30386389e454da8f01'
if((Get-FileHash -LiteralPath $base).Hash -ne $expected){throw 'Archive de référence inattendue'}
$stage=(New-Item -ItemType Directory -Force -Path "target/custom-setup/stage-$([guid]::NewGuid())").FullName
Expand-Archive -LiteralPath $base -DestinationPath $stage
if(!$SkipAppBuild){
    cargo build --target $target --release --locked -j 5 -p kitten-cli --features cuda -p kitten-harness
}
if((Get-Item -LiteralPath "$bin/kitten-harness.exe").VersionInfo.ProductVersion -ne '1.0.0'){
    throw 'La version de Kitten Harness doit être 1.0.0'
}
Copy-Item -LiteralPath "$bin/kitten-harness.exe" -Destination "$stage/Kitten Harness.exe" -Force
Copy-Item -LiteralPath "$bin/kitten.exe" -Destination "$stage/kitten.exe" -Force
Copy-Item -LiteralPath 'packaging/windows/Lisez-moi-custom.txt' -Destination "$stage/Lisez-moi.txt" -Force

$registry=Get-ChildItem "$env:USERPROFILE/.cargo/registry/src" -Directory -Filter 'index.crates.io-*' | Select-Object -First 1
$notices=[Text.StringBuilder]::new()
[void]$notices.Append([IO.File]::ReadAllText("$stage/Notices.txt").Replace('Kitten Harness 1.5.0 — Geist','Kitten Harness 1.0.0 — Geist'))
$dependencies=cargo tree --locked --target $target -p kitten-setup -e normal --prefix none --format '{p} {l}'
$seen=[Collections.Generic.HashSet[string]]::new()
foreach($line in $dependencies){
    if($line -notmatch '^([a-zA-Z0-9_-]+) v(\S+) (.*)$' -or $line.StartsWith('kitten-')){continue}
    $name=$Matches[1]+'-'+$Matches[2]
    if(!$seen.Add($name) -or $notices.ToString().Contains("===== $name /")){continue}
    [void]$notices.AppendLine("`n===== $name / $($Matches[3].Replace(' (*)','')) =====")
    $directory=Join-Path $registry.FullName $name
    foreach($license in (Get-ChildItem -LiteralPath $directory -File | Where-Object Name -Match '^(license|licence|notice|copyright|copying|unlicense)')){
        [void]$notices.AppendLine([IO.File]::ReadAllText($license.FullName))
    }
}
[IO.File]::WriteAllText("$stage/Notices.txt",$notices.ToString())

$env:KITTEN_SETUP_PAYLOAD=$stage
cargo build --target $target --release --locked -j 5 -p kitten-setup
if((Get-Item -LiteralPath "$bin/kitten-setup.exe").VersionInfo.ProductVersion -ne '1.0.0'){
    throw "La version de l’installateur doit être 1.0.0"
}
$dist=(New-Item -ItemType Directory -Force -Path 'dist/1.0.0-custom').FullName
$name='Kitten-Harness-1.0.0-Setup-x64.exe'
Copy-Item -LiteralPath "$bin/kitten-setup.exe" -Destination "$dist/$name" -Force
$file=Get-Item -LiteralPath "$dist/$name"
$hash=(Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
"$hash  $name" | Set-Content -LiteralPath "$dist/SHA256SUMS.txt" -Encoding ascii
Set-Content -LiteralPath 'target/custom-setup/stage.txt' -Value $stage
$file | Select-Object FullName,Length
