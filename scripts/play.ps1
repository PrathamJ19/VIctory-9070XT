# Starts the title with the settings this fork is played with (README.md, "How to run it").
#   scripts\play.ps1 [-Exe <path of your own copy's executable>]
# Without -Exe: the title in victory.toml's game_dir (Setup.bat writes it).
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -SkipRt       with ray tracing off, leaves out the shaders that then only cost time
#               (<cache_dir>\pipelines\skip-rt.txt; Setup.bat copies it in)
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -More         other settings: -More @{VICTORY_PANEL='1'}
# -Console      series-x (default) or series-s: the title's Series S profile (1080p, less to move each frame)
# -Fsr          PC FidelityFX upscaling to 3840x2160, or to VICTORY_OUTPUT's size when
#               -More sets it (quality, balanced or performance; Series X only)
# -FsrVersion   provider version: 3.1.6 (default) or 4.1.2; legacy -Fsr4K defaults to 4.1.2
# -Precache     first compiles the host pipelines of every pipeline the title ever created
#               (VICTORY_PIPELINE_BOOK writes them down) into the driver's shader cache, with
#               this run's settings: all of them once (minutes), then only new ones (seconds)
# -PrecacheOnly the same, and the title is not started
# -WarmArgs     more arguments for the precache: -WarmArgs '--jobs','8','--again'
# -Retries      starts again this often (default 25) when the driver's compiler crashed on a pipeline
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
param(
    [string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [switch]$SkipRt,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{},
    [int]$Retries = 25,
    [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x',
    [ValidateSet('quality', 'balanced', 'performance')][string]$Fsr,
    [ValidateSet('quality', 'balanced', 'performance')][string]$Fsr4K,
    [ValidateSet('3.1.6', '4.1.2')][string]$FsrVersion,
    [switch]$Precache,
    [switch]$PrecacheOnly,
    [string[]]$WarmArgs = @()
)
# victory reads victory.toml from the folder it starts in: this repository's.
# (An -Exe given relative to where this was started is made whole first.)
if ($Exe -and (Test-Path $Exe)) { $Exe = (Resolve-Path $Exe).Path }
$root = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
if (-not $Exe) {
    $config = Join-Path $root 'victory.toml'
    $gameLine = $null
    if (Test-Path $config) {
        $gameLine = Select-String -Path $config -Pattern "^\s*game_dir\s*=\s*['""](.+)['""]" | Select-Object -First 1
    }
    if (-not $gameLine) { Write-Host 'No game folder set. Run Setup.bat first, or pass -Exe.'; exit 1 }
    $Exe = Join-Path $gameLine.Matches[0].Groups[1].Value 'game_scarlett_master.exe'
}
$settings = @{
    VICTORY_TEXTURE_NO_WAIT = '1'; VICTORY_RELAY = '0'; VICTORY_WIDE_BACK = '1'; VICTORY_CARD_REHASH_RUNS = '1'
    VICTORY_JOIN_COPIES = '1'; VICTORY_INDIRECT_WINDOW = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_CARD_STEPS = '2'
    VICTORY_INDIRECT_BATCH = '2'; VICTORY_MAP_THREADS = '8'; VICTORY_MAP_SPILL_THREADS = '2'; VICTORY_CARD_AWAKE = '1'
    VICTORY_SHOW_AFTER = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_D3D12_DRED = 'light'
}
if ($Safe) {
    $settings.VICTORY_UNDER_WIDE = '0'; $settings.VICTORY_LAND_ECHO = '0'
} else {
    $settings.VICTORY_THIN = '1'; $settings.VICTORY_JOIN_PARTS = '8'; $settings.VICTORY_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.VICTORY_BVH_BUILDER = '1' }
if ($Fsr -and $Fsr4K) { throw 'Use -Fsr or the legacy -Fsr4K option, not both.' }
if (-not $FsrVersion) {
    if ($Fsr4K) { $FsrVersion = '4.1.2' }
    else { $FsrVersion = '3.1.6' }
}
if ($Fsr4K) { $Fsr = $Fsr4K }
if ($Fsr) {
    $settings.VICTORY_FSR_4K = $Fsr.ToLowerInvariant()
    $settings.VICTORY_FSR_VERSION = $FsrVersion
}
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }
# -SkipRt: the shaders that only cost time with ray tracing off are left out
# (<cache_dir>\pipelines\skip-rt.txt, which Setup.bat copies in).
if ($SkipRt -and -not $RayTracing -and -not $settings.ContainsKey('VICTORY_SKIP_PIPELINES')) {
    $cfg = Join-Path $root 'victory.toml'
    $cacheLine = $null
    if (Test-Path $cfg) {
        $cacheLine = Select-String -Path $cfg -Pattern "^\s*cache_dir\s*=\s*['""](.+)['""]" | Select-Object -First 1
    }
    if ($cacheLine) {
        $skipList = Join-Path $cacheLine.Matches[0].Groups[1].Value 'pipelines\skip-rt.txt'
        if (Test-Path $skipList) { $settings.VICTORY_SKIP_PIPELINES = "@$skipList" }
        else { Write-Host "No $skipList (run Setup.bat); ray-tracing shaders are not skipped." }
    }
}

$victory = Join-Path $PSScriptRoot "..\target\$Build\victory.exe"
if (-not (Test-Path $victory)) { Write-Host "No $victory. Build it first (README.md)."; exit 1 }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; exit 1 }
# (Other settings left over in this window go; where your files are stays.)
$paths = 'VICTORY_CONFIG', 'VICTORY_GAME_DIR', 'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR', 'VICTORY_FIDELITYFX_DIR'
$inherited = @(Get-ChildItem Env:VICTORY_* | Where-Object { $_.Name -notin $paths })
foreach ($entry in $inherited) { Remove-Item "Env:$($entry.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$discarded = $inherited | Where-Object {
    $_.Name -notin $More.Keys -and -not $_.Value.Equals([Environment]::GetEnvironmentVariable($_.Name))
} | Sort-Object Name
if ($discarded) {
    Write-Host "Discarded inherited values for $($discarded.Name -join ', '). Use -More to pass them explicitly."
}
$Exe = (Resolve-Path $Exe).Path
# A pipeline the driver's shader compiler crashed on is written to
# crashed-pipelines.txt in the cache's pipelines folder; later runs skip it.
# A run that ended in such a crash is started again, up to -Retries times.
$crashedFile = $null
$toml = Join-Path $PSScriptRoot '..\victory.toml'
if (Test-Path $toml) {
    $line = Select-String -Path $toml -Pattern "^\s*cache_dir\s*=\s*['""](.+)['""]" | Select-Object -First 1
    if ($line) { $crashedFile = Join-Path $line.Matches[0].Groups[1].Value 'pipelines\crashed-pipelines.txt' }
}
# Each run's log also goes to a file (VICTORY_LOG_FILE), beside the title's data:
# <data_dir>\logs\session-<date>-<time>.log, unless -More names one.
if (Test-Path $toml) {
    $dataLine = Select-String -Path $toml -Pattern "^\s*data_dir\s*=\s*['""](.+)['""]" | Select-Object -First 1
    if ($dataLine -and -not $More.ContainsKey('VICTORY_LOG_FILE')) {
        $logs = Join-Path $dataLine.Matches[0].Groups[1].Value 'logs'
        New-Item -ItemType Directory -Force $logs | Out-Null
        $env:VICTORY_LOG_FILE = Join-Path $logs ("session-{0}.log" -f (Get-Date -Format 'yyyyMMdd-HHmmss'))
        Write-Host "This run's log: $env:VICTORY_LOG_FILE"
    }
}
function Get-CrashedCount { if ($crashedFile -and (Test-Path $crashedFile)) { @(Get-Content $crashedFile).Count } else { 0 } }
Push-Location (Join-Path $PSScriptRoot '..')   # victory.toml is looked for here
try {
    if ($Precache -or $PrecacheOnly) {
        # The same settings as the run below: they are part of what the
        # driver's cache keys a pipeline by (the translations, the roots).
        Write-Host 'Precaching shaders: pipelines not yet in the driver''s cache are compiled now.'
        # (Not into the run's log: its workers would each make the file anew.)
        $runLog = $env:VICTORY_LOG_FILE
        Remove-Item Env:VICTORY_LOG_FILE -ErrorAction SilentlyContinue
        & $victory warm @WarmArgs
        if ($runLog) { $env:VICTORY_LOG_FILE = $runLog }
        if ($PrecacheOnly) { return }
    }
    for ($try = 0; ; $try++) {
        $before = Get-CrashedCount
        & $victory run $Exe --execute --console $Console
        $code = $LASTEXITCODE
        $after = Get-CrashedCount
        # Only a run that ended in a crash is started again: a compile the
        # driver crashed in on a pipeline worker is caught (the worker is
        # replaced) and the title goes on, but the pipeline is listed too.
        if ($code -eq 0 -or $after -le $before -or $try -ge $Retries) { break }
        Write-Host "The driver's compiler crashed on $($after - $before) pipeline(s); they are skipped from now on. Starting again ($($try + 1) of $Retries)."
    }
} finally { Pop-Location }
