# VIctory-9070XT

A fork of [VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX), itself
built on [VIctory](https://github.com/Marvisak/VIctory). VIctory is a compatibility
layer that runs an Xbox Series X title natively on Windows, from files you supply.
This fork is tuned for an **AMD Radeon RX 9070 XT** (RDNA 4) on a Ryzen 9 5950X.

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
| GPU | AMD Radeon RX 9070 XT, 16 GB |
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
- AMD's RDNA 4 shader compiler crashes on 145 of the title's compute shaders.
  They are listed in `<cache_dir>\pipelines\crashed-pipelines.txt` and skipped;
  delete the file after a driver update to try them again.
- The `release` build hangs at start. Use the `diag` build.

## What you need

- Windows 11 x64 and a CPU with AVX2
- An RX 9070 XT, or another Direct3D 12 GPU with shader model 6.6 and mesh shaders
- 64 GB of RAM
- Rust (the toolchain is pinned by `rust-toolchain.toml`) and the MSVC build tools
- Your own dump of the title
- Optional, for FSR 4: `amd_fidelityfx_upscaler_dx12.dll` (FSR 4.1.2) from AMD's
  [FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK).
  It is not in this repository: it is AMD's own file, under AMD's license, and
  about 58 MB.

## Folder layout

The test PC keeps everything in one folder. Any drive works; the paths go in
`victory.toml`.

```
A:\gta666\
  victory-9070xt\          this repository
  victory-9070xt-cache\    translated shaders and pipelines
  victory-9070xt-data\     the title's saves and settings, and the logs
  fidelityfx-4.1.2\        amd_fidelityfx_upscaler_dx12.dll (optional)
  gta6\                    your copy of the title
```

## Download (no build needed)

1. Download `VIctory-9070XT-<version>.zip` from
   [Releases](https://github.com/gta6enjoyerfrfr/VIctory-9070XT/releases) and unzip it.
2. Run **`Setup.bat`** and pick the folder with your copy of the title (and,
   optionally, the folder with AMD's FSR 4 DLL).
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
2. where VIctory keeps its cache (default: `victory-9070xt-cache` next to this folder),
3. where the title's saves, settings and the logs go (default: `victory-9070xt-data`),
4. optionally, the folder with AMD's FSR 4 DLL.

It writes them to `victory.toml` in this folder. Run it again any time to change
one. You can also edit `victory.toml` yourself (see `victory.example.toml`).

It also copies the starter lists from `defaults\cache` into your cache folder
(it never replaces ones already there):

- the shaders AMD's RDNA 4 compiler crashes on (driver 32.0.32029.2010), which
  are skipped, and the translation fix that lets most of them compile;
- the ray-tracing shaders that only cost time with ray tracing off
  (`Play.bat` skips them with `-SkipRt`).

They hold shader hashes and our own labels only.

## How to run it

Double-click **`Play.bat`**. It starts the title with the settings the test PC
plays with (below). Open it in Notepad to change `VICTORY_OUTPUT` to your
screen: `1920x1080`, `2560x1440` or `3840x2160`.

Or start it from PowerShell, with your own options:

```powershell
scripts\play.ps1 -Console series-x -Precache
```

Without `-Exe`, `play.ps1` takes the title from `victory.toml`.

| Option | What it does |
|---|---|
| `-Precache` | Compiles every pipeline the title used before into the driver's cache first: minutes the first time, seconds after |
| `-Fsr4K quality` | AMD FSR 4.1.2 upscaling (also `balanced`, `performance`). With `VICTORY_OUTPUT=2560x1440` it upscales to 1440p from 1706x960 |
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

The settings the test PC plays with (ray tracing off, renderer patches on), as
`Play.bat` passes them:

```powershell
scripts\play.ps1 -Console series-x -SkipRt -Precache -More @{
  VICTORY_PORT_CONSTANTS='1'; VICTORY_PORT_DESCRIPTORS='1'; VICTORY_PORT_CBV='1'
  VICTORY_PORT_GUARD='1'; VICTORY_PORT_JOURNAL='1'; VICTORY_PORT_WIDE='1'; VICTORY_INPLACE='2'
  VICTORY_PIPELINE_BOOK='1'; VICTORY_PORT_CONSTANTS_ORDER_RUNS='1'; VICTORY_PORT_COPIES='1'
  VICTORY_PORT_DESCRIPTORS_CHECK='1024'; VICTORY_PORT_DESCRIPTORS_EVERY='1'; VICTORY_GUARD_HOT='100'
  VICTORY_REAPER='1'; VICTORY_JOIN_BARRIERS='1'; VICTORY_MAKE_ASIDE='1'; VICTORY_TEXTURE_LOOK_MS='500'
  VICTORY_OUTPUT='2560x1440'; VICTORY_RENDER_SCALE='0.85' }
```

Every `VICTORY_...` setting is described in a comment where the code reads it.
Each run writes a log to `<data_dir>\logs`.

## What this fork adds

On top of VIctory-7900XTX:

- **RDNA 4 support**: shaders AMD's compiler crashes on are caught, listed and
  skipped, and the title is started again.
- **FSR 4 at your screen's size**: `-Fsr4K` upscales to `VICTORY_OUTPUT`'s size
  with AMD's PC FidelityFX DLL, not only to 4K.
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
