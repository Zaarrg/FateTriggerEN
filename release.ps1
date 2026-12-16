# Builds the release exe and packs it with base.json and the license into dist\FateTriggerEN-v<version>.zip.
# The version comes from Cargo.toml. Usage: .\release.ps1
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

$name = "FateTriggerEN-v$version"
$stage = Join-Path 'dist' $name
$zip = Join-Path 'dist' "$name.zip"
Remove-Item $stage, $zip -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $stage | Out-Null
Copy-Item 'target\release\fate-trigger-en.exe' (Join-Path $stage 'FateTriggerEN.exe')
Copy-Item 'base.json', 'LICENSE.md' $stage
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Remove-Item $stage -Recurse -Force
Write-Host "Created $zip"
