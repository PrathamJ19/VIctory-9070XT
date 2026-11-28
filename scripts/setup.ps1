# Sets VIctory up for this PC (Setup.bat starts it): asks where your copy
# of the title is, where VIctory keeps its cache and the title's data, and,
# optionally, where AMD's FidelityFX upscaler DLL is. Then it writes victory.toml in
# the repository's folder, where victory and scripts\play.ps1 read it.
# Run it again any time to change a folder; the old file is kept as victory.toml.bak.
#
# Without questions (all optional): -GameDir, -CacheDir, -DataDir, -FidelityFxDir
# (none for none) and -Config (another file to write, for a test).
param(
    [string]$GameDir,
    [string]$CacheDir,
    [string]$DataDir,
    [string]$FidelityFxDir,
    [string]$Config
)
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot -Parent
$parent = Split-Path $root -Parent
if (-not $Config) { $Config = Join-Path $root 'victory.toml' }
$exeName = 'game_scarlett_master.exe'
$dllName = 'amd_fidelityfx_upscaler_dx12.dll'
$asked = -not ($PSBoundParameters.ContainsKey('GameDir'))

# A value already in the config file, to offer again.
function Get-Current([string]$key) {
    if (-not (Test-Path -LiteralPath $Config)) { return $null }
    $m = Select-String -LiteralPath $Config -Pattern "^\s*$key\s*=\s*['""](.+)['""]" | Select-Object -First 1
    if ($m) { return $m.Matches[0].Groups[1].Value }
    return $null
}

# victory refuses folders inside the repository (nothing of the game goes in it).
function Test-Outside([string]$path) {
    $full = [IO.Path]::GetFullPath($path).TrimEnd('\') + '\'
    $repo = [IO.Path]::GetFullPath($root).TrimEnd('\') + '\'
    return -not $full.StartsWith($repo, [StringComparison]::OrdinalIgnoreCase)
}

# A folder picked in a window; typed instead if no window can open.
function Select-Folder([string]$title, [string]$start) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $owner = New-Object System.Windows.Forms.Form -Property @{ TopMost = $true }
        $dialog = New-Object System.Windows.Forms.FolderBrowserDialog
        $dialog.Description = $title
        $dialog.ShowNewFolderButton = $true
        if ($start -and (Test-Path -LiteralPath $start)) { $dialog.SelectedPath = $start }
        $result = $dialog.ShowDialog($owner)
        $owner.Dispose()
        if ($result -eq [System.Windows.Forms.DialogResult]::OK) { return $dialog.SelectedPath }
        return $null
    } catch {
        $typed = Read-Host "   $title (type the folder's path)"
        if ($typed) { return $typed.Trim().Trim('"') }
        return $null
    }
}

# Asks for a folder: Enter picks it in a window (or keeps $default if there is
# one), K keeps the current one, or a typed path.
function Read-Folder([string]$question, [string]$default, [switch]$Window) {
    Write-Host ''
    Write-Host $question
    while ($true) {
        if ($Window) {
            $hint = '   Press Enter to pick it in a window'
            if ($default) { $hint += ", K to keep $default" }
            $answer = (Read-Host "$hint, or type its path").Trim().Trim('"')
            if (-not $answer) { $picked = Select-Folder $question $default }
            elseif ($default -and $answer -ieq 'K') { $picked = $default }
            else { $picked = $answer }
        } else {
            $answer = (Read-Host "   Press Enter for $default, or type another path").Trim().Trim('"')
            if ($answer) { $picked = $answer } else { $picked = $default }
        }
        if (-not $picked) { Write-Host '   Nothing picked. Try again.'; continue }
        if (-not (Test-Outside $picked)) { Write-Host "   It must be outside $root. Try again."; continue }
        return $picked
    }
}

function Format-TomlString([string]$value) {
    if ($value.Contains("'")) { return '"' + $value.Replace('\', '\\').Replace('"', '\"') + '"' }
    return "'" + $value + "'"
}

Write-Host 'VIctory setup for RX 6800: where your files are on this PC.'
Write-Host "It writes $Config."

# 1. The title.
$game = $GameDir
while ($true) {
    if (-not $game) {
        $game = Read-Folder "1. Your copy of the title: the folder that holds $exeName." (Get-Current 'game_dir') -Window
    }
    if ($game -match '\.exe$') { $game = Split-Path $game -Parent }
    if (Test-Path -LiteralPath (Join-Path $game $exeName)) { break }
    Write-Host "   $exeName is not in $game."
    if (-not $asked) { exit 1 }
    $game = $null
}
$game = [IO.Path]::GetFullPath($game).TrimEnd('\')

# 2 and 3. Our cache and the title's data (made if missing).
function Resolve-Made([string]$path, [string]$what) {
    $full = [IO.Path]::GetFullPath($path).TrimEnd('\')
    if (-not (Test-Outside $full)) { Write-Host "   The $what folder must be outside $root."; exit 1 }
    New-Item -ItemType Directory -Force -Path $full | Out-Null
    return $full
}
$cache = $CacheDir
if (-not $cache) {
    $default = Get-Current 'cache_dir'
    if (-not $default -or (Split-Path $default -Leaf) -ieq 'victory-9070xt-cache') {
        $default = Join-Path $parent 'victory-rx6800-cache'
    }
    if ($asked) { $cache = Read-Folder '2. Where VIctory keeps translated shaders and pipelines (it grows large: a fast drive is best).' $default }
    else { $cache = $default }
}
$cache = Resolve-Made $cache 'cache'
# The starter lists (defaults\cache: translation fixes and the No RT skip list)
# go into the cache, unless the cache already has its own. The RDNA 4 crash list
# is deliberately excluded: it is specific to the RX 9070 XT's driver and could
# incorrectly skip valid pipelines on the RX 6800.
$starters = Join-Path $root 'defaults\cache'
$copied = 0
if (Test-Path -LiteralPath $starters) {
    foreach ($file in Get-ChildItem -LiteralPath $starters -Recurse -File) {
        $rel = $file.FullName.Substring($starters.Length).TrimStart('\')
        if ($rel -ieq 'pipelines\crashed-pipelines.txt') { continue }
        $to = Join-Path $cache $rel
        if (-not (Test-Path -LiteralPath $to)) {
            New-Item -ItemType Directory -Force -Path (Split-Path $to -Parent) | Out-Null
            Copy-Item -LiteralPath $file.FullName -Destination $to
            $copied++
        }
    }
}
$data = $DataDir
if (-not $data) {
    $default = Get-Current 'data_dir'
    if (-not $default) { $default = Join-Path $parent 'victory-rx6800-data' }
    if ($asked) { $data = Read-Folder "3. Where the title's saves and settings, and the logs, are kept." $default }
    else { $data = $default }
}
$data = Resolve-Made $data 'data'

# 4. Optional: AMD FidelityFX upscaler provider.
$ffx = $FidelityFxDir
if (-not $PSBoundParameters.ContainsKey('FidelityFxDir')) {
    $current = Get-Current 'fidelityfx_dir'
    if ($asked) {
        Write-Host ''
        Write-Host "4. Optional, for FSR upscaling (-Fsr): the folder that holds $dllName,"
        Write-Host '   from an AMD FidelityFX SDK build that provides FSR 3.1.6 or 4.1.2.'
        $hint = '   Press Enter to skip'
        if ($current) { $hint += ", K to keep $current" }
        $answer = (Read-Host "$hint, or type its path").Trim().Trim('"')
        if ($current -and $answer -ieq 'K') { $ffx = $current } else { $ffx = $answer }
    } else {
        $ffx = $current
    }
}
if ($ffx -eq 'none') { $ffx = $null }
if ($ffx) {
    if ($ffx -match '\.dll$') { $ffx = Split-Path $ffx -Parent }
    if (Test-Path -LiteralPath (Join-Path $ffx $dllName)) {
        $ffx = [IO.Path]::GetFullPath($ffx).TrimEnd('\')
    } else {
        Write-Host "   $dllName is not in $ffx; FSR upscaling is left out."
        $ffx = $null
    }
}

# Other titles for tests, as they were (one line only).
$tests = 'test_titles = []'
if (Test-Path -LiteralPath $Config) {
    $line = Select-String -LiteralPath $Config -Pattern '^\s*test_titles\s*=.*\]' | Select-Object -First 1
    if ($line) { $tests = $line.Line.Trim() }
}

$lines = @(
    '# Configuration for VIctory on RX 6800, written by Setup.bat (run it again to change it).',
    '# Every path must be OUTSIDE the repository; the tools refuse otherwise.',
    '# Environment variables (VICTORY_GAME_DIR and the like) take precedence over this file.',
    '',
    '[paths]',
    "game_dir = $(Format-TomlString $game)",
    "cache_dir = $(Format-TomlString $cache)",
    "data_dir = $(Format-TomlString $data)"
)
if ($ffx) {
    $lines += '# AMD FidelityFX upscaler provider directory, for -Fsr.'
    $lines += "fidelityfx_dir = $(Format-TomlString $ffx)"
}
$lines += $tests
if (Test-Path -LiteralPath $Config) { Copy-Item -LiteralPath $Config -Destination "$Config.bak" -Force }
[IO.File]::WriteAllText($Config, ($lines -join "`r`n") + "`r`n", (New-Object System.Text.UTF8Encoding $false))

Write-Host ''
Write-Host "Saved $Config"
Write-Host "   the title:  $game"
Write-Host "   cache:      $cache ($copied starter lists copied in)"
Write-Host "   data, logs: $data"
if ($ffx) { Write-Host "   FSR provider: $ffx" } else { Write-Host '   FSR provider: not set' }
Write-Host ''
if (-not (Test-Path -LiteralPath (Join-Path $root 'target\diag\victory.exe'))) {
    Write-Host 'Next: build it once (README.md, "Build"):'
    Write-Host '   cargo build --locked --profile diag -p victory --features diagnostics'
    Write-Host 'Then start Play.bat.'
} else {
    Write-Host 'Next: start Play.bat.'
}
