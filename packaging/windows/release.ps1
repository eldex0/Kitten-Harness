# Keep the application, MSI and portable archive on the same release number.
$metadata = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'kitten-harness').version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Version MSI invalide' }
$product = "Kitten-Harness-$version-x64"
$dist = Join-Path (Get-Location) "dist/$version"
