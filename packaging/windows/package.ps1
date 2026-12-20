# Run from the repository root with PowerShell 7 and Rust MSVC x64.
param([switch]$SkipBuild, [string]$DemoRoot = '.')
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$base=(Get-Location).Path
$work=New-Item -ItemType Directory -Force -Path 'target/alpha-tools'
. "$PSScriptRoot/release.ps1"
[void](New-Item -ItemType Directory -Force -Path $dist)
$stage=New-Item -ItemType Directory -Path (Join-Path $work ([guid]::NewGuid().ToString()))
$target='x86_64-pc-windows-msvc'
$wix=Join-Path $work 'wix'
if (!(Test-Path "$wix/candle.exe")) {
    $url='https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip'
    Invoke-WebRequest -Uri $url -OutFile "$work/wix.zip"
    if ((Get-FileHash "$work/wix.zip").Hash -ne '6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31') { throw 'WiX checksum mismatch' }
    Expand-Archive -LiteralPath "$work/wix.zip" -DestinationPath $wix
}
$env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$env:USERPROFILE=/build","-Ctarget-feature=+crt-static","-Clink-arg=/PDBALTPATH:%_PDB%") -join [char]31
$env:CARGO_TARGET_DIR=Join-Path $base 'target/alpha-build'
$bin="$env:CARGO_TARGET_DIR/$target/release"
if (!$SkipBuild) {
    cargo build --target $target -j 5 --release --locked -p kitten-cli --features cuda -p kitten-harness
}
if ((Get-Item "$bin/kitten-harness.exe").VersionInfo.ProductVersion -ne $version) {throw 'Version du Harness incorrecte'}
if ((Get-Content 'packaging/windows/Lisez-moi.txt' -First 1) -notlike "*$version") {throw 'Version du guide incorrecte'}
$src='crates/kitten-harness/assets'
$files=[ordered]@{
    'Kitten Harness.exe'="$bin/kitten-harness.exe"
    'kitten.exe'="$bin/kitten.exe"
    'Lisez-moi.txt'='packaging/windows/Lisez-moi.txt'
    'configs/mini.json'='configs/mini.json'
    'data/demo.jsonl'='data/demo.jsonl'
    'data/arithmetic.jsonl'='data/arithmetic.jsonl'
    'data/dialogue-fr.jsonl'='data/dialogue-fr.jsonl'
    'data/README.md'='data/README.md'
}
$folders=@{''='INSTALLFOLDER';'configs'='Configs';'data'='Data';'runs/dialogue-fr/step-004000'='French';'runs/documents/step-006000'='Code'}
foreach($session in @('runs/dialogue-fr/step-004000','runs/documents/step-006000')){
    $demo=Join-Path $DemoRoot $session
    $corpus=if ($session -like '*dialogue*') {'data/dialogue-fr.jsonl'} else {'data/arithmetic.jsonl'}
    $state=Get-Content -LiteralPath (Join-Path $demo 'state.json') -Raw | ConvertFrom-Json
    if($state.corpus_hash -ne (Get-FileHash $corpus).Hash){throw "Wrong demo corpus: $session"}
    foreach($name in 'model.safetensors','state.json','adam.bin','network.bin'){ $files["$session/$name"]=Join-Path $demo $name }
}
# Record licenses from the exact Cargo dependency graph for these two binaries.
$notices=[Text.StringBuilder]::new()
[void]$notices.AppendLine("Kitten Harness $version — Geist")
[void]$notices.AppendLine((Get-Content "$src/fonts/OFL.txt" -Raw))
$registry=Get-ChildItem "$env:USERPROFILE/.cargo/registry/src" -Directory -Filter 'index.crates.io-*' | Select-Object -First 1
$deps=cargo tree --locked --target $target -e normal -p kitten-cli -p kitten-harness --features cuda --prefix none --format '{p} {l}'
$seen=@{}
foreach($line in $deps){
    if($line -notmatch '^([a-zA-Z0-9_-]+) v(\S+) (.*)$' -or $line.StartsWith('kitten-')){continue}
    $name=$Matches[1]+'-'+$Matches[2]
    $license=$Matches[3].Replace(' (*)','')
    if($seen.ContainsKey($name)){continue}
    $seen[$name]=$true
    [void]$notices.AppendLine("`n===== $name / $license =====")
    $pkg=Join-Path $registry.FullName $name
    $licenses=Get-ChildItem -LiteralPath $pkg -File | Where-Object Name -Match '^(license|licence|notice|copyright|copying|unlicense)'
    if($name -like 'epaint_default_fonts-*'){$licenses+=@(Get-ChildItem -LiteralPath $pkg -File -Recurse -Filter '*.txt')}
    foreach($file in $licenses){[void]$notices.AppendLine([IO.File]::ReadAllText($file.FullName))}
}
if($seen.Count -lt 100){throw "Dependency notices incomplete"}
[IO.File]::WriteAllText("$work/Notices.txt",$notices.ToString())
$files['Notices.txt']="$work/Notices.txt"
$payload=[Text.StringBuilder]::new()
[void]$payload.AppendLine('<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi"><Fragment><ComponentGroup Id="Payload">')
foreach ($rel in $files.Keys) {
    $dest=Join-Path $stage $rel
    [void](New-Item -ItemType Directory -Force -Path (Split-Path $dest))
    Copy-Item -LiteralPath $files[$rel] -Destination $dest
    $bytes=[IO.File]::ReadAllBytes($dest)
    foreach($text in @([Text.Encoding]::Latin1.GetString($bytes),[Text.Encoding]::Unicode.GetString($bytes))) {
        if($text.Contains($env:USERPROFILE,[StringComparison]::OrdinalIgnoreCase) -or $text.Contains($env:USERNAME+'\',[StringComparison]::OrdinalIgnoreCase)){throw "Local path in $rel"}
    }
    $dir=$folders[([IO.Path]::GetDirectoryName($rel).Replace('\','/'))]
    if(!$dir){throw "Unknown folder $rel"}
    $hash=[Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes("KittenHarness/v1/$rel"))
    $guid=[guid]::new([byte[]]$hash[0..15])
    $id='C'+$guid.ToString('N')
    [void]$payload.AppendLine(('<Component Id="{0}" Guid="{1}" Directory="{2}" Win64="yes"><File Id="F{0}" Source="$(var.Stage)\{3}" KeyPath="yes"/></Component>' -f $id,$guid,$dir,$rel.Replace('/','\')))
}
[void]$payload.AppendLine('</ComponentGroup></Fragment></Wix>')
[IO.File]::WriteAllText("$work/Payload.wxs",$payload.ToString())
& "$wix/candle.exe" -nologo -arch x64 "-dStage=$stage" -out "$work\Payload.wixobj" "$work\Payload.wxs"
& "$wix/candle.exe" -nologo -arch x64 "-dVersion=$version" -out "$work\Harness.wixobj" 'packaging/windows/Harness.wxs'
& "$wix/light.exe" -nologo -sval -spdb -out "$dist\$product.msi" "$work\Harness.wixobj" "$work\Payload.wixobj"
Compress-Archive -Path "$stage/*" -DestinationPath "$dist/$product-portable.zip" -Force
$artifacts=Get-Item "$dist/$product.msi","$dist/$product-portable.zip"
$artifacts | ForEach-Object { (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant()+'  '+$_.Name } | Set-Content "$dist/SHA256SUMS.txt" -Encoding ascii
$artifacts | Select-Object Name,Length
