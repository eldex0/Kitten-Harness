# Windows x64, PowerShell 7. Uses only newly created test folders.
param([switch]$Install, [switch]$Upgrade)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
. "$PSScriptRoot/release.ps1"
$work=(New-Item -ItemType Directory -Path "target/alpha-tools/check-$([guid]::NewGuid())").FullName
$msi=(Resolve-Path "$dist/$product.msi").Path
$zip=(Resolve-Path "$dist/$product-portable.zip").Path
$sums=Get-Content "$dist/SHA256SUMS.txt"
if($sums.Count -ne 2){throw 'Deux empreintes attendues'}
foreach ($line in $sums) {
    $sha,$name=$line -split '  '
    if((Get-FileHash -LiteralPath "$dist/$name").Hash -ne $sha){throw "Empreinte invalide $name"}
}
function Test-HarnessPayload([string]$folder) {
    if(!(Test-Path -LiteralPath "$folder/Kitten Harness.exe")){throw 'Interface manquante'}
    if((Get-Item -LiteralPath "$folder/Kitten Harness.exe").VersionInfo.ProductVersion -ne $version){throw 'Version incorrecte'}
    $previousPath=$env:PATH
    $previousCuda=$env:CUDA_PATH
    Push-Location -LiteralPath $folder
    try {
        $env:PATH="$env:SystemRoot\System32;$env:SystemRoot"
        $env:CUDA_PATH=$null
        $result=& './kitten.exe' --checkpoint runs/dialogue-fr/step-004000 --max-new 48 chat salut
        if($result -notlike 'Salut !*'){throw "Dialogue inattendu $result"}
        Write-Output $result
        $result=& './kitten.exe' --checkpoint runs/documents/step-006000 --max-new 48 generate 'fn add(a: i32, b: i32) -> i32 {'
        if(!$result){throw 'Aucune réponse de code'}
        Write-Output $result
    } finally {
        $env:PATH=$previousPath
        $env:CUDA_PATH=$previousCuda
        Pop-Location
    }
}
function Invoke-HarnessMsi([string]$arguments,[string]$log){
    $process=Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -WindowStyle Hidden -ArgumentList "$arguments /qn /norestart /l*v ""$work\$log.log""" -PassThru -Wait
    if($process.ExitCode -ne 0){throw "MSI $log $($process.ExitCode) $work"}
}
function Get-HarnessVersions {
    # Query the MSI registration, including non-managed per-user installations.
    $installer=New-Object -ComObject WindowsInstaller.Installer
    $type=$installer.GetType()
    $codes=$type.InvokeMember('RelatedProducts','GetProperty',$null,$installer,@('{F4486466-8D5B-407D-B78A-FDE96BE5C679}'))
    foreach($code in $codes) {
        $type.InvokeMember('ProductInfo','GetProperty',$null,$installer,@($code,'VersionString'))
    }
}
Write-Output $work
$portable="$work\Kitten portable été"
Expand-Archive -LiteralPath $zip -DestinationPath $portable
Test-HarnessPayload $portable
if($Install -or $Upgrade) {
    $installed=Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Get-ItemProperty | Where-Object DisplayName -Like 'Kitten Harness*'
    if($installed -or (Get-HarnessVersions) -or (Test-Path "$env:LOCALAPPDATA\Programs\Kitten Harness")) { throw 'Kitten Harness déjà installé. Test MSI annulé.' }
}
if($Install) {
    $dest="$work\Application essai"
    Invoke-HarnessMsi "/i ""$msi"" INSTALLFOLDER=""$dest"" NOSHORTCUT=1" 'install'
    try {
        foreach ($file in (Get-ChildItem -LiteralPath $portable -Recurse -File)) {
            $rel=[IO.Path]::GetRelativePath($portable,$file.FullName)
            if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $dest $rel)).Hash){throw "Différence MSI et ZIP $rel"}
        }
        Test-HarnessPayload $dest
        [IO.File]::WriteAllText("$dest\runs\preferences.json",'{}')
    } finally {
        Invoke-HarnessMsi "/x ""$msi""" 'uninstall'
    }
    if ((Test-Path -LiteralPath "$dest\kitten.exe") -or (Test-Path -LiteralPath "$dest\Kitten Harness.exe") -or !(Test-Path -LiteralPath "$dest\runs\preferences.json")){throw 'Échec de la désinstallation'}
    Write-Output 'Installation, intégrité, CPU, désinstallation et conservation des préférences validées.'
}
function Test-HarnessUpgrade([string]$from, [string]$pathMsi, [string]$hash) {
    $previous=(Resolve-Path -LiteralPath $pathMsi).Path
    if((Get-FileHash -LiteralPath $previous).Hash -ne $hash){throw "MSI $from inattendu"}
    $dest="$work\Mise à niveau $from"
    $argsMsi="INSTALLFOLDER=""$dest"" NOSHORTCUT=1"
    Invoke-HarnessMsi "/i ""$previous"" $argsMsi" "install-$from"
    $remove=$previous
    try {
        if((Get-Item -LiteralPath "$dest/Kitten Harness.exe").VersionInfo.ProductVersion -ne $from){throw "Version $from attendue"}
        $personal=@{
            'preferences.json'='{"remember":true,"limit":77,"start":"Chat","compact":true}'
            'harness-theme.txt'='light'
            'history/100.json'='{"model":["dialogue-fr",4000],"tool":0,"messages":[{"label":"Vous","text":"Essai de migration","detail":"Discussion"}]}'
            'studio-123/metrics.jsonl'='{"step":1,"loss":0.3,"tokens_per_s":10,"elapsed_s":0.1}'
        }
        foreach($file in $personal.Keys) {
            $path=Join-Path "$dest/runs" $file
            [void][IO.Directory]::CreateDirectory((Split-Path $path))
            [IO.File]::WriteAllText($path,$personal[$file])
        }
        Invoke-HarnessMsi "/i ""$msi"" $argsMsi" "upgrade-$from"
        $remove=$msi
        Test-HarnessPayload $dest
        $versions=@(Get-HarnessVersions)
        if($versions.Count -ne 1 -or $versions[0] -ne $version){throw "Versions MSI après mise à jour : $versions"}
        foreach($file in $personal.Keys) {
            if([IO.File]::ReadAllText((Join-Path "$dest/runs" $file)) -cne $personal[$file]){throw "Données modifiées après mise à jour $file"}
        }
    } finally {
        Invoke-HarnessMsi "/x ""$remove""" "uninstall-upgrade-$from"
    }
    foreach($file in $personal.Keys) {
        if([IO.File]::ReadAllText((Join-Path "$dest/runs" $file)) -cne $personal[$file]){throw "Données modifiées après retrait $file"}
    }
    if(Get-HarnessVersions){ throw 'Installation de test encore enregistrée' }
    Write-Output "Migration $from vers $version validée, données préservées."
}
if($Upgrade) {
    Test-HarnessUpgrade '1.4.0' 'dist/1.4.0/Kitten-Harness-1.4.0-x64.msi' '031a15dc89d0fea306ee29b406e042ead25819683f31695ac06549c8175250a2'
    Test-HarnessUpgrade '1.3.0' 'dist/1.3.0/Kitten-Harness-1.3.0-x64.msi' '612bb7d0b830ef7818cb7627d57133ddacff63626adeb1bbe7dc91137f7dd68c'
    Test-HarnessUpgrade '1.2.0' 'dist/1.2.0/Kitten-Harness-1.2.0-x64.msi' 'a46d2d0eb66fe08b5d43d21da812b54a5adafff549552f4d58c99876b7aa5ace'
    Test-HarnessUpgrade '1.1.0' 'dist/1.1.0/Kitten-Harness-1.1.0-x64.msi' '2d51e6c4322e216b14c845c9179ba62b25f35384f49afe0499c2ae49e0e1bf5b'
    Test-HarnessUpgrade '1.0.1' 'dist/1.0.1/Kitten-Harness-1.0.1-x64.msi' '97d40dc0d53824edd3ec1cf084db7470646bf12b3d6ad90f87e46cb2197949f9'
    Test-HarnessUpgrade '1.0.0' 'dist/1.0.0/Kitten-Harness-1.0.0-x64.msi' 'a2a6f12a8bef8a86deeb570bddb46ab4eb81d4177a1bd63bc5882ec049d95949'
    Test-HarnessUpgrade '0.1.0' 'dist/Kitten-Harness-0.1.0-alpha-x64.msi' '10ff67d5b30840c2f9ceeb6c64af7f8909a6d3be546540be71070ea920f0c9e3'
}
