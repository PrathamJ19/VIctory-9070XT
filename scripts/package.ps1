# Packs a ready-to-run VIctory-9070XT for a GitHub release: the built
# target\diag\victory.exe with Setup.bat, Play.bat, the scripts, the starter
# lists, the README and the licence, in one zip, so a user only unzips it, runs
# Setup.bat (their game folder, optionally an FSR provider) and then Play.bat.
# Nothing of the game, the cache or AMD's DLL goes in.
#   scripts\package.ps1 -Version 0.1.0 [-Out <folder outside the repository>]
param(
    [Parameter(Mandatory)][string]$Version,
    [string]$Out
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (-not $Out) { $Out = Join-Path (Split-Path $root -Parent) 'victory-9070xt-release' }
$exe = Join-Path $root 'target\diag\victory.exe'
if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host 'No target\diag\victory.exe. Build it first:'
    Write-Host '   cargo build --locked --profile diag -p victory --features diagnostics'
    exit 1
}

$name = "VIctory-9070XT-$Version"
$stage = Join-Path $Out $name
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null

# What goes in, as it sits in the repository (the zip's folder is laid out the same way).
$files = @(
    'Setup.bat', 'Play.bat', 'README.md', 'LICENSE', 'victory.example.toml',
    'scripts\play.ps1', 'scripts\setup.ps1'
)
foreach ($rel in $files) {
    $to = Join-Path $stage $rel
    New-Item -ItemType Directory -Force -Path (Split-Path $to -Parent) | Out-Null
    Copy-Item -LiteralPath (Join-Path $root $rel) -Destination $to
}
Copy-Item -LiteralPath (Join-Path $root 'defaults') -Destination (Join-Path $stage 'defaults') -Recurse
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'target\diag') | Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $stage 'target\diag\victory.exe')

$commit = (git -C $root rev-parse --short HEAD 2>$null)
$note = @(
    "VIctory-9070XT $Version (commit $commit), built $(Get-Date -Format 'yyyy-MM-dd').",
    'Source: https://github.com/gta6enjoyerfrfr/VIctory-9070XT (GPL-3.0-or-later, see LICENSE).',
    '',
    '1. Run Setup.bat: pick the folder with your copy of the title, and optionally an AMD FidelityFX upscaler DLL.',
    '2. Run Play.bat.',
    '',
    'No game files are included. You need your own copy of the game.'
)
[IO.File]::WriteAllText((Join-Path $stage 'START HERE.txt'), ($note -join "`r`n") + "`r`n", (New-Object System.Text.UTF8Encoding $false))

$zip = Join-Path $Out "$name.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Compress-Archive -Path $stage -DestinationPath $zip
Remove-Item -LiteralPath $stage -Recurse -Force
$size = [math]::Round((Get-Item -LiteralPath $zip).Length / 1MB, 1)
Write-Host "Packed $zip ($size MB)"
