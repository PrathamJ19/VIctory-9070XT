# VIctory-9070XT

A fork of [VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX), itself
built on [VIctory](https://github.com/Marvisak/VIctory). VIctory is a compatibility
layer that runs an Xbox Series X title natively on Windows, from files you supply.
This setup targets an **AMD Radeon RX 6800** (RDNA 2). It has not yet been
validated on that GPU; the original performance measurements below are from an
RX 9070 XT and do not predict RX 6800 performance.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's developer
or publisher, Microsoft or AMD.

## How it works

- The title's own x86-64 code runs natively inside the `victory` process.
- The Xbox system services it imports are reimplemented on Windows.
- Its Direct3D 12.X command lists are translated onto PC Direct3D 12.
- Its shaders are translated ahead of time and kept in a cache between runs.

Written in Rust. More in [docs/architecture.md](docs/architecture.md).

## Status (2026-11-28)

Experimental. Tested on one PC only:

| | |
|---|---|
| CPU | AMD Ryzen 9 5950X (16 cores) |
| RAM | 64 GB DDR4-3600 |
| GPU used for measurements | AMD Radeon RX 9070 XT, 16 GB |
| OS | Windows 11 |
| Frame rate | about 18 to 27 fps at 2560x1440, ray tracing off, depending on the scene |
| Memory used | about 36 GB of RAM and 13 to 14 GB of VRAM (render scale 1.0) |

The main limit is one thread of ours that prepares each frame's work for the
card (about 40 ms of work a frame). The 16 GB card's memory is the next one.

### Known issues

- Vehicle headlights and light bulbs don't show. Being investigated.
- Textures can stay black when the card's memory is full. Render scale 0.85
  and closing other apps that use the GPU help.
- Low-detail models and late textures when moving fast: the title's streaming
  waits on page mapping.
- Some flicker of lights and distant objects.
- The first run after a new build or driver is slow while pipelines compile
  (`-Precache` does it before the title starts).
- Some RX 9070 XT driver versions crash while compiling particular shaders.
  The RX 6800 setup does not pre-load that RDNA 4-specific skip list; shader
  compiler crashes are still recorded at runtime.
- The `release` build hangs at start. Use the `diag` build.

## What you need

- Windows 11 x64 and a CPU with AVX2
- An RX 6800-class Direct3D 12 GPU with shader model 6.6 and mesh shader support
- 64 GB of RAM
- Rust (the toolchain is pinned by `rust-toolchain.toml`) and the MSVC build tools
- Your own dump of the title
- Optional FSR upscaling: `amd_fidelityfx_upscaler_dx12.dll` from AMD's
  [FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK).
  Choose provider version 3.1.6 for the RX 6800; the SDK also includes FSR 4.1.2,
  which is not the target for this GPU. The selected provider must be available
  for the adapter.
  The DLL is not included in this repository; obtain it from AMD's SDK.

## Folder layout

Keep everything in one folder if you like. Any drive works; the paths go in
`victory.toml`.

```
A:\gta666\
  victory-9070xt\          this repository
  victory-rx6800-cache\    translated shaders and pipelines
  victory-rx6800-data\     the title's saves and settings, and the logs
  fidelityfx-sdk\          amd_fidelityfx_upscaler_dx12.dll (optional)
  gta6\                    your copy of the title
```

## Download (no build needed)

1. Download `VIctory-9070XT-<version>.zip` from
   [Releases](https://github.com/gta6enjoyerfrfr/VIctory-9070XT/releases) and unzip it.
2. Run **`Setup.bat`** and pick the folder with your copy of the title and
   the folder with AMD's FidelityFX upscaler DLL (needed by the default
   `Play.bat` profile).
3. Run **`Play.bat`**.

The zip holds the built `victory.exe` with the files below; nothing of the game.

## Build

To build it yourself instead:

```powershell
git clone https://github.com/gta6enjoyerfrfr/VIctory-9070XT victory-9070xt
cd victory-9070xt
cargo build --locked --profile diag -p victory --features diagnostics
```

## Set your folders

Double-click **`Setup.bat`**. It asks for:

1. your copy of the title (the folder with `game_scarlett_master.exe`),
2. where VIctory keeps its cache (default: `victory-rx6800-cache` next to this folder),
3. where the title's saves, settings and the logs go (default: `victory-rx6800-data`),
4. the folder containing `amd_fidelityfx_upscaler_dx12.dll` (needed for the
   default `Play.bat` profile; skip it only if using a custom launch without FSR).

It writes them to `victory.toml` in this folder. The default cache and data
folders are `victory-rx6800-cache` and `victory-rx6800-data` next to this
repository. Run setup again any time to change a folder. You can also edit
`victory.toml` yourself (see `victory.example.toml`).

It also copies the compatible starter lists from `defaults\cache` into your
cache folder (it never replaces ones already there). It excludes the known
crashes list measured on RDNA 4; if reusing an RX 9070 XT cache, use a fresh
cache folder or remove its RDNA 4-only entries from
`<cache_dir>\pipelines\crashed-pipelines.txt`.

- translation fixes for shaders;
- the ray-tracing shaders that only cost time with ray tracing off
  (`Play.bat` skips them with `-SkipRt`).

They hold shader hashes and our own labels only.

## How to run it

Double-click **`Play.bat`**. It starts the title with the RX 6800 launch profile
(below), using FSR 3.1.6 Performance at 1080p. This requires the FidelityFX
provider folder to be configured during setup. Open it in Notepad to change
`VICTORY_OUTPUT` to your screen: `1920x1080`, `2560x1440` or `3840x2160`.

Or start it from PowerShell, with your own options:

```powershell
scripts\play.ps1 -Console series-x -Precache
```

Without `-Exe`, `play.ps1` takes the title from `victory.toml`.
To select FSR 3.1 upscaling, configure the SDK folder in `Setup.bat`, then run:

```powershell
scripts\play.ps1 -Fsr quality -FsrVersion 3.1.6
```

The SDK DLL must expose the 3.1.6 provider for the active adapter. This adds
upscaling only; FSR 3 frame generation is not implemented. The FSR 3.1 game
profile has not yet been validated on an RX 6800.

| Option | What it does |
|---|---|
| `-Precache` | Compiles every pipeline the title used before into the driver's cache first: minutes the first time, seconds after |
| `-Fsr quality` | Optional FSR upscaling (also `balanced`, `performance`) |
| `-FsrVersion 3.1.6` | Select the SDK provider; defaults to `3.1.6` for RX 6800; use `4.1.2` where supported |
| `-Fsr4K quality` | Legacy FSR 4 option (defaults to provider `4.1.2`) |
| `-RayTracing` | The title's ray-traced indirect light: lit interiors, about a third slower |
| `-SkipRt` | With ray tracing off, leaves out the ray-tracing shaders that then only cost time |
| `-Safe` | Leaves out the newest, faster ways; try it first when something is wrong |
| `-More @{...}` | Any other setting, for example `-More @{VICTORY_BORDERLESS='1'}` |

Settings worth knowing (pass them with `-More`):

| Setting | What it does |
|---|---|
| `VICTORY_OUTPUT='2560x1440'` | The output size the title renders for |
| `VICTORY_RENDER_SCALE='0.85'` | The title's own upscaler renders at that share of the output (0.5 to 1.0) |
| `VICTORY_FRAME_INTERVAL_MS='16.667'` | Lets the title run up to 60 fps instead of 30 |
| `VICTORY_BORDERLESS='1'` | Borderless fullscreen, which AMD Fluid Motion Frames needs |
| `VICTORY_PRESENT_TEARING='1'` | Frames go out when ready, for a FreeSync display |
| `VICTORY_TITLE_PRIORITIES='0'` | Keep the title's idle/lowest thread priorities unchanged; by default VIctory maps those to below-normal to avoid starvation |

The RX 6800 launch profile (ray tracing off, renderer patches on, 1080p output), as
`Play.bat` passes them:

```powershell
scripts\play.ps1 -Console series-x -SkipRt -Precache -Fsr performance -FsrVersion 3.1.6 -More @{
  VICTORY_PORT_CONSTANTS='1'; VICTORY_PORT_DESCRIPTORS='1'; VICTORY_PORT_CBV='1'
  VICTORY_PORT_GUARD='1'; VICTORY_PORT_JOURNAL='1'; VICTORY_PORT_WIDE='1'; VICTORY_INPLACE='2'
  VICTORY_PIPELINE_BOOK='1'; VICTORY_PORT_CONSTANTS_ORDER_RUNS='1'; VICTORY_PORT_COPIES='1'
  VICTORY_PORT_DESCRIPTORS_CHECK='1024'; VICTORY_PORT_DESCRIPTORS_EVERY='1'; VICTORY_GUARD_HOT='100'
  VICTORY_REAPER='1'; VICTORY_JOIN_BARRIERS='1'; VICTORY_MAKE_ASIDE='1'; VICTORY_TEXTURE_LOOK_MS='500'
  VICTORY_OUTPUT='1920x1080'; VICTORY_RENDER_SCALE='0.85' }
```

Every `VICTORY_...` setting is described in a comment where the code reads it.
Each run writes a log to `<data_dir>\logs`.

## What this fork adds

On top of VIctory-7900XTX:

- **AMD compiler crash handling**: compiler crashes are caught and recorded,
  and the title can be started again without the failing pipeline.
- **Optional FSR 3.1 / FSR 4 upscaling**: `-Fsr` selects a quality mode and
  `-FsrVersion` chooses the available SDK provider. Frame generation is not
  included.
- **Borderless fullscreen** (`VICTORY_BORDERLESS`) for AMD Fluid Motion Frames.
- **Parallel page mapping**: the title's page mappings run on several threads,
  with a cap per frame.
- **A cheaper texture pass**: buffer lookups made once a pass, texture checks
  ahead of time on threads of their own.
- Work taken from the Grimkaaah and Belobug-AMD forks, tuned for this PC.

Every change, with its measurements, is in the
[engineering log](docs/engineering-log.md). What was learned on the RX 7900 XTX
is in [docs/findings.md](docs/findings.md).

## Credits

This is a tree of other people's work with more on top. The history is kept, and
commits taken from elsewhere name the commit and its author.

- **[VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX)** by
  avatarmanz: the fork this one is built on.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**, and the
  people whose pull requests it carries.
- **[DexNom/VIctory](https://github.com/DexNom/VIctory)**: ray tracing fixes,
  cube gradients, sparse textures.
- **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**:
  the ambient light idea, pipeline workers, and work by romainhedouin.
- **[FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY)**.
- **[myokex/victory-amd](https://github.com/myokex/victory-amd)**: the guard over
  every view of a page (with Spexivus, joroyt and tightfall), and Joshua Odom's
  reads into title memory.
- **Geckomacabre** and **cxy0072019-sketch**: the texture read-back.
- **[Grimkaaah/Victory-Grimkaaah](https://github.com/Grimkaaah/Victory-Grimkaaah)**:
  the in-place indirect order, the reaper (after mgrein a2cf68bb), free texture
  read-backs, copies made ahead, forwarded fills.
- **[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same
  title behaves under another layer; no code of it is here.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE); the one file that is not
covered is named in [docs/asset-policy.md](docs/asset-policy.md).
