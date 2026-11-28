# Engineering log

> This was the README of [VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX),
> kept with every measurement and change since, up to the rename to VIctory-9070XT
> (2026-11-28). The front page is [README.md](../README.md).

## VIctory on an RX 7900 XTX, then an RX 9070 XT

A fork of [VIctory](https://github.com/Marvisak/VIctory), a compatibility layer
that runs an Xbox Series title natively on Windows from files the user supplies.

## The goal

**A stable 30 fps or more without ray tracing, then as high a frame rate and as
low frame times as the PC allows**, on an AMD RX 7900 XTX first and on PCs with
32 GB (later 16 GB) of RAM.

The way there is **porting, not emulating**: patching the title's renderer so it
behaves the way a PC renderer does, rather than having the layer watch and copy
the console's shared memory every frame. Shaders are translated ahead of time
into a versioned store that is kept between builds. Ray tracing stays optional
and off by default. The picture comes after the frame rate: texture pop-in and
lighting that is too bright or too dark when walking indoors are next in line.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's developer
or publisher.

## Where it stands (2026-11-26)

Tested on one machine only: Windows 11, Intel i9-12900K, 64 GB RAM, Radeon
RX 7900 XTX, ray tracing off.

| | |
|---|---|
| City street, Series S profile, renderer patches 1, 2, 5, 6 and 7 on | about 45 ms a frame (about 22 fps, 44.9 ms in run merge-5) |
| Same, patches 1, 2, 5 and 6 | 45.6 ms, p95 47 ms |
| Same, patches 1, 2 and 5 | 47.3 ms (about 21 fps), p95 49 ms |
| Series X profile, patches 1+2 | about 53 ms (about 19 fps) |
| Same scene before the patches | 57-75 ms (13-17 fps) |
| Shaders the title uses that translate | all of them (25,790 of 25,985; the rest are unused geometry shaders) |
| Memory | about 30 GB of private memory, 10.5 GB of VRAM: **64 GB of RAM recommended** for now |

It started at 280 ms a frame in the same scenes three days earlier. What sets
the frame now is the one thread that submits the title's work to the card
(about 40 ms); the card itself needs about 36 ms and now waits about 7 ms a frame with nothing queued.

### Renderer patches (off by default while they are tested)

| Switch | What it does |
|---|---|
| `VICTORY_PORT_CONSTANTS=1` | The title's 174 MB constants heap is read by the card where the title writes it: no uploads, no fills |
| `VICTORY_PORT_DESCRIPTORS=1` | The title's descriptor-table stores are patched (byte-checked) to report the slots they write, instead of a scan of ~600,000 slots a frame |
| `VICTORY_PORT_CBV=1` | Translated shaders read constant buffers in place as raw bytes (~22,000 fills a frame to none; -4.7 ms) |
| `VICTORY_PORT_GUARD=1` | The write guards' lock is shared by faults and refreshes, with a claim per 64 KiB block; the submission's planning runs beside it (title threads' waits 29 ms to ~2 ms a frame; -2 ms) |
| `VICTORY_PORT_JOURNAL=1` | The heaps' records are asked for at the title's submit, and the journal's notes are split into 64 parts with locks of their own (the submit thread's waits ~5 ms + 1 ms to ~0.3 ms; -1 to -3 ms) |

### Other switches

| Switch | What it does |
|---|---|
| `--console series-s` | The Series S profile: 1080p output, about 5 ms faster, a softer picture |
| `VICTORY_OUTPUT=1920x1080` | The title renders to that output size itself (Series X profile; about 16 ms less card time) |
| `VICTORY_FRAME_INTERVAL_MS=16.667` | Lets the title go above 30 fps (menus and videos reach 60; the game's clock stays right) |
| `VICTORY_AMBIENT_SETTLE` | How fast light settles after walking indoors (on by default, `250,3`; `0` turns it off) |
| `VICTORY_TEXTURE_STORE=<folder>` | Converted textures kept between runs in that folder (the value is the path: `=1` makes a folder named `1`) (about 8 ms a frame for now: off) |

What is known to be wrong:

- Trees, signs and far objects flicker in the distance in some places.
- Lighting is too bright or too dark after walking indoors, until the title has
  run for a while; rooms with little direct light are too dark without `-RayTracing`.
- Textures of what just came into view appear late while the title streams.
- The first run of a new build stutters while the driver makes pipelines
  (`victory warm` makes them ahead).
- Recording a frame in the world makes the title's own watchdog end it.
- **RX 9070 / 9070 XT (RDNA4)**: AMD's shader compiler (`amdxc64.dll`, driver
  32.0.32029.2010) crashes the process (a null read at `amdxc64.dll+0x861b9f`)
  on 145 of the title's compute shaders: the tree animation for the ray-traced
  scene, tree-attached particles, and the ped ray-tracing resolves. Translator
  settings (wave size, RDNA float mode) do not change it. Those shaders are listed in
  `<cache_dir>\pipelines\crashed-pipelines.txt` and skipped; a crash on one
  not yet listed adds it, and `scripts\play.ps1` starts the title again.
  Delete the file after a driver update to try them again.
  `victory translate --pipelines` with `VICTORY_TRACE_PIPELINES=2`,
  `VICTORY_ONLY_PIPELINES` and `VICTORY_SKIP_PIPELINES` finds such shaders offline.

### On a Ryzen 9 5950X, 64 GB DDR4-3600, RX 9070 XT (2026-11-26)

Opening cutscene, heavy frames between 150 and 290 s, median:

| Setup | ms a frame |
|---|---|
| `play.ps1` as it is | 94.7 (10.6 fps) |
| renderer patches 1-5 | 67.8-72 |
| and `-Console series-s` | 60-64 |
| and the title's lighter settings (`lodScale` 0.6, `grassLod` 0.4, `smallCullThreshold` 3, motion blur and SSR off) | 59-60 (17 fps) |

What did not change it here: more threads for landing, refreshes, lists or
views (one thread already takes the whole memory bus: 19 GB/s with
`rep movsb`); `VICTORY_ONE_CCD=1|2` (our threads on one core complex);
`VICTORY_BULK_COPY`. `VICTORY_OUTPUT` below 1920x1080 ends the title
(its FSR4 tables are for 1080p only). The submitting thread is about 83 %
busy and is still the wall.

### Taken from VIctory-Belobug-AMD (2026-11-26), tuned for this PC

- Texture uploads are decided at submission, after the texture's memory is
  refreshed, so a changed texture is never a frame late (Bink videos on
  loading screens and TVs no longer jump back and forth; 4.4 MB of changed
  textures a frame went up instead of 1.0).
- A compile the driver crashes in on a pipeline worker is caught: the worker
  is parked and replaced, the title goes on, the pipeline goes into
  `warm-bad.txt` (and `crashed-pipelines.txt`, from the handler of
  `pipeline::library`). `play.ps1` now starts the title again only after a
  run that ended in a crash.
- Dynamic descriptor slots are given back when a submission's lists are done;
  views are clamped to a texture's own levels (arrays too); VRAM is let go
  earlier (85 % of the budget); indirect batch buffers are shared; magenta
  light probes from memory never written are dropped.
- `VICTORY_TEXTURE_MAX`: for a 16 GB card no cap below 85 % of the VRAM
  budget, then 2048, 1024 and 512 (the fork capped at 1024 always).
  10.9 GB of VRAM in use where 11.9 were before.
- PC FSR 4.1.2 for Series X 4K (`-Fsr4K`, see below) and the F3 panel.

Frame time in the cutscene: 62-68 ms after, 59-64 before (the texture
uploads that used to be skipped cost some). A release build
(`-Build release`) measured 65 ms: no faster than `diag`. More pipeline
workers (28, normal priority) did not load the early pipelines sooner: the
title hands them over at its own pace while it loads.

### Series X on the 5950X + 9070 XT (2026-11-26, after the port)

Cutscene window as above, the five renderer patches on:

| Setup | median ms | mean ms |
|---|---|---|
| Series X, the title's lighter settings | 61.8 | 76.6 |
| and `VICTORY_LANE_CORE=1` / `ASK_SPREAD`+`UP_QUEUE` / `LAND_SKIP` | 63.2 / 68.7 / 68.5 | |
| and `VICTORY_OUTPUT=1920x1080` | 64.0 | |
| and `VICTORY_TEXTURE_STAGE_MB=64`, `_MS=8` | 61.3 | 69.2 |
| same, the title's own (high) settings | 66.3 | 73.4 |

The texture pass picked by index (`State::heap_textures`) runs on a list
thread and was on the frame's chain for 10.5 ms a frame (single passes up to
63 ms): with a 13 GB budget it may stage 256 MB a frame (768 MB catching
up), at a 5950X's 19 GB/s. The smaller budget mostly takes the spikes off.
`Run VIctory 9070XT (Fast).bat` uses it with the Series X profile.

### More title memory in place (2026-11-27)

Same window, Series X, high settings, patches and the texture budget on:

| Added | median ms | mean ms |
|---|---|---|
| nothing | 66.3 | 73.4 |
| `VICTORY_PORT_WIDE=1` (port 1 above 4 GiB too) | 55.4 | 60.7 |
| and `VICTORY_INPLACE=1` | 56.2 | 58.8 |
| and `VICTORY_INPLACE=2` (title buffers in private memory too) | **46.1** (21.7 fps) | 53.8 |

With both, 3,620 title buffers and 86 windows (about 1.9 GB) have no host
copy: the submitting thread's preparing went from about 50 ms to 29, landing
from 30 to 14. `VICTORY_INPLACE=2` is documented as unsafe with late waits,
which the relay implies: CPU steps of ours that read such memory (about 38
buffer copies a frame) may read it before a flight has written it. No crash
in the runs; glitches are what to look for. `VICTORY_RELAY=0` with it (and
`VICTORY_KEEP_SNAPSHOTS=1`) ends in the title's own assert at
image+0x19f4f58. Unlocking 60 fps (`VICTORY_FRAME_INTERVAL_MS=16.667`) cost
6 ms a frame at 66 ms: worth trying again near 33.

### The shaders AMD's RDNA4 compiler crashes on (2026-11-27)

Of the title's 83,730 pipelines, 70 ended a `victory warm` process (one pipeline
a process, every pass on): 66 ped `CS_RaytracingResolve` compute shaders and 4
tree shaders (`bvh_skinning` tree animation, tree-attached particles). Bisected
with `VICTORY_WARM_ONLY`: the clean-up pass REUSE (4) makes the 66 crash it; with
every other default pass (`59`) they compile. `translation-overrides.txt` in the
shader cache's folder gives them that (`shader_cache::override_for`, keyed apart).
The 4 tree shaders crash with no passes at all and with every other translator
switch, so they stay on the skip lists.

### Play-session numbers and the texture changes (2026-11-27)

A 37-minute session (Series X, 1080p output, in place): median 72 ms a frame,
505,734 host copies of textures let go and 169,939 made again under the
Belobug eviction rule. `vram_keep` now keeps everything under 90 % of the budget;
the texture cap starts at 90 %. `VICTORY_RENDER_SCALE=1.0` with
`VICTORY_OUTPUT=2560x1440` renders the Series X profile at a full 1440p (it
renders at 2/3 of the output and upscales otherwise: 1280x720 at 1080p).
`VICTORY_LOW_HOLD_MB` (320) keeps address space below 4 GiB for the title's
185 MB graphics heap, which was refused in some starts (the title's assert at
image+0x19f4f58).

### Taken from Victory-Grimkaaah (2026-11-27)

Same base, newer fixes ([Grimkaaah/Victory-Grimkaaah](https://github.com/Grimkaaah/Victory-Grimkaaah)):

- `VICTORY_PORT_CONSTANTS_ORDER` (on with port 1; `=0` off): an indirect
  execution whose arguments the card reads in the title's memory is clamped
  alone, right before it runs. In a batch it read the records before the
  title's culling passes wrote them: trees and palms missing for frames.
- `VICTORY_REAPER=1`: landed host lists reset, and retired objects dropped, on
  a thread of their own (`victory-reaper`).
- `VICTORY_TEXBACK_FREE=1`: texture read-backs without the global mapping lock.
- `VICTORY_COPY_AHEAD=1`: a title buffer's host copy is made when the title
  declares it (`victory-ahead`), not at the first draw that names it.
- `VICTORY_FILL_FORWARD=1`: a fill behind a copy at its place takes that copy's
  bytes instead of waiting for flights.

All off by default but the first. The 9070 XT launchers set them, with the
fork's `UP_QUEUE`, `SUBMIT_FRAMES=2`, `SUBMIT_DEPTH=128` and `PLACED_ORDER`.
`Run VIctory 9070XT (No RT, old settings).bat` is No RT without them;
`(No RT, Grimkaaah settings)` is the fork's own set (no port 2, nothing above
4 GiB in place). Not ported: the fork's vsync switch (this tree has
`VICTORY_PRESENT_TEARING`), the fill and cost traces.

### Borderless fullscreen for AMD frame generation (2026-11-28)

- `VICTORY_BORDERLESS=1`: the title's main window is made borderless over the
  whole primary screen, instead of fitted with its frame inside the taskbar's
  work area. The driver then takes the game for a borderless-fullscreen one,
  which AMD Fluid Motion Frames (Adrenalin's driver frame generation) needs.
  Off by default; `Run VIctory 9070XT (No RT, frame gen).bat` is No RT with it.
  The title's own FSR frame generation stays refused (only the upscaler runs).
- `-Fsr4K` (PC FSR 4.1.2) now keeps `VICTORY_OUTPUT`: with 2560x1440 FSR
  upscales to 1440p (quality from 1706x960, balanced 1505x847, performance
  1280x720) instead of to 4K shown shrunk. `VICTORY_RENDER_SCALE`,
  `VICTORY_FFX_SCALE` and `VICTORY_UPSCALER` are left out with it (FSR's
  preset sets the scale, in the same places). `Run VIctory 9070XT (No RT,
  FSR 4).bat` is No RT with `-Fsr4K quality`.
- No RT draws at render scale 0.85: at 1.0 every run went over the card's
  budget (14.0 GB in use of 13.3; textures waited 1,815 times in one run);
  at 0.85 one run stayed at 11.7 GB of 12.8.

### The ordering's cost, port 2's copies, copies for DDR4 (2026-11-27 evening)

- **Measured in the user's sessions (RX 9070 XT, Series X, No RT, 1440p at
  0.85):** 57 ms a frame before the in-place ordering, 130 ms with it
  (`VICTORY_PORT_CONSTANTS_ORDER`, on by default): with port 1 wide, 4,500 to
  6,000 indirect executions a frame were each clamped alone, every one a wait
  for every earlier shader write, a pass and another wait. The submitting
  thread worked 120-145 ms a frame instead of 42.
- `VICTORY_PORT_CONSTANTS_ORDER_RUNS=1` (`draw.rs`, `in_place_runs`): such
  executions that follow each other with nothing between them but draws
  whose shaders store to no buffer are clamped in one pass right before the
  first. A run ends at every barrier and pipeline sync of the title, a
  dispatch, a copy, a storing draw, a cut list and a new host list (stricter
  than `ORDER_ALONE=0`, which flickered upstream). The frame line counts
  executions clamped alone, runs, and executions in runs.
- `VICTORY_PORT_COPIES=1` (upstream 4da7c0b, 8eaf2dc, 4aeb6d0): the title's
  own table copies into its view heap mark their slots, so fewer slots show
  an older view until port 2's fallback finds them. The launchers also set
  `VICTORY_PORT_DESCRIPTORS_CHECK=1024` with `EVERY=1`: every written heap
  page once a frame, at the frame's first sync. (`all`, every page at every
  sync, was tried for the sky and car lights that flicker: run a3429f7 found
  815 missed records a frame where once a frame found 338, the frame went
  from 67.7 to 77.9 ms, and the flicker stayed.) The title rewrites a
  ring of view records each frame, and a record found frames late is no use
  to the draws of the frames between: `VICTORY_PORT_DESCRIPTORS_CHECK_MS=<ms>`
  caps the fallback's time a frame (as many pages as fit, by what a page took
  lately), but at 4 ms (48 of ~240 pages a frame, 321 waiting) textures close
  to the player showed black and popped in at every distance, so the
  launchers leave it unset. Changed records that are no views are counted by
  each job and told once (one counter for six threads was 45,000 contended
  adds a frame).
- `VICTORY_GUARD_HOT=100` (launchers): with renderer port 6, a block the
  title writes again soon after each guarding rests unguarded up to 100 ms
  instead of 3 ms, so it costs a look at its bytes at refreshes, not a fault
  and two protection changes every frame (708 faults and 1,755 blocks made
  read-only a frame in run f048390).
- **Room kept on the card, let go when nothing comes:** the texture queue
  kept up to 3 GB for render targets and 1 GB for card copies of title
  buffers still to be made, for the whole run. Run 0fdf401 (the card's
  budget down to 12.6 GB from 13.5 by other programs) kept 638 MB and 531
  MB so while textures were refused for room 1,130 times (their slots show
  the flat stand-in meanwhile: the "play dough" look), 116,965 let go and
  23,864 made again. Each is now kept only until a minute passes with no
  target, or no copy, made.
- **One line for texture room** (`VICTORY_TEXTURE_ROOM_PERCENT`, now 96 %
  of the budget the system gives the process, was 90): new textures are
  made below it, and idle ones are let go only above it (20 s idle up to 2 %
  over, 5 s beyond). At 90 % with the letting go starting at 88 %, run
  0fdf401 (budget 12.6 GB) refused textures 1,130 times and let 116,965 go
  with 1.3 GB of the budget never used.
- **The title's small buffer copies stop cutting up submissions** (run
  02:21: the submitting thread 47.7 ms a frame, 13 of it in refreshes over
  ~40 flushes; some 1,000 copies of ~350 bytes a frame done on the CPU):
  `VICTORY_TARGETED_FLUSH` (on; `0` off) flushes before such a copy only the
  pending refreshes over the memory it writes, and keeps what was brought
  up to date ahead elsewhere; `VICTORY_JOIN_COPIES_CPU` (on; `0` off) lets a
  part with such copies be prepared together with the parts before it
  (`VICTORY_JOIN_PARTS`) when nothing they write is memory those parts give
  their shaders (ranges they refresh or write, memory in place) and nothing
  those parts write meets them, where 23 of 38 parts a frame were prepared
  alone, each asking the write watch, waiting for the heaps' records and
  sending on its own. Since run a72e89b (car lights gone): what such a copy
  writes includes the same pages where the title shows them at other
  addresses (all memory where a page is shown in more views than are
  followed), and a copy joins only when neither end is memory in place or
  pages shown elsewhere, and its destination is nothing the parts before
  refresh, write with shaders or upload as a texture. Textures likewise:
  before such a copy only those over what it writes are brought up to date
  or made due again (it made every texture of the submission due again,
  rechecked by the next list that samples it, ~1,000 times a frame).
- **Write-watch askings, measured** (`watch::reset_bench`, run by name, no
  game): the kernel's reset (the default) costs less than asking without it
  and resetting the pages found after (`VICTORY_ASK_NORESET=1`): 18.6 against
  78.9 us for 4 MB with 64 pages written and 12 threads busy, 218 against 370
  us for 90 MB. An asking's cost grows with the range (some 75 us for 90 MB
  with nothing written), so it stays off. A list's prelude (its state
  changes and texture uploads, a list of its own before it) costs 2.6 us to
  record on the RX 9070 XT's driver (`host::prelude_bench`: allocator reset
  0.1, list reset 1.2, eight transitions 1.0, close 0.2), some 0.5 ms a
  frame for ~200 of them: not where the submitting thread's time goes.
- **Water read-backs wait for no change of mapping** (run 05:51: the
  title's page mappings hold the lock on changes of mapping 5-10 ms a call,
  `CopyPageMappings` up to 170 ms in groups; ~13 ocean read-backs a frame
  waited for it twice each, list threads up to 131 ms in one call and the
  landing thread, which then tells the title its submissions are done, 102
  of 107 ms of its read-backs in one stretch). A read-back's ticket is made
  from our records without the lock while a change holds it, and a landing
  that finds the lock taken lands through the kernel under the tickets'
  lock (as `VICTORY_TEXBACK_FREE=1` does, which stays off); with the lock
  free, both as before.
- **Streamed textures show sooner**: a texture only some of whose pages are
  mapped was read again at most every 30 frames (two seconds at 14 fps:
  water and road textures popping in); with a write or a mapping of it told
  to the guard since, after 4.
- **Textures shown at two addresses follow writes at either**
  (`VICTORY_ALIAS_TEXTURES=0`: not): our own writes into title memory (the
  title's GPU copies done on the CPU, file reads) told the pass over the
  textures picked by index of the written range alone. A texture whose
  pages the title also shows at another address changed unseen there and
  was found only by a later look, 12-40 frames late (run 10:18: 196 of 200
  such finds; the flickering props and lights). The same pages at their
  other addresses are told too.
- **Unwritten textures are hashed every 32nd frame** (was 8th;
  `VICTORY_TEXTURE_HASH_EVERY=8` as before): with every view of a guarded
  page guarded together, those turns found no change the guard missed in a
  whole run, while hashing ~30 MB of unchanged textures a frame on the list
  and submitting threads.
- **Page mappings on 8 threads** (`scripts/play.ps1` sets
  `VICTORY_MAP_THREADS=8`; the views pool stays at 4). With 8 (run 11:50)
  the title's `CopyPageMappings` calls took at most 42 ms in the timelines
  against 90-133 on one thread; that run's slower frames came with the
  views pool at 8 as well. A group mapped side by side tells the GPU side
  of its pages once per run of adjacent ones, not page by page.
- **The pass over the heap's views waits less**: a texture slot whose
  upload is on its way on the copy queue, and which shows its new view
  only after an upload, waits for the next frame instead of holding the
  recording thread until that upload has run (up to a second in 50 ms
  waits; `VICTORY_AHEAD_WAIT=1` waits as before). The buffer views picked
  by index stay on 4 threads (`VICTORY_VIEW_THREADS`): on 8 the pass beside
  the recording took 37 ms at nine tenths against 23, and up to 92 ms once.
  Their host copies are found once a pass for each range their views ask
  about, not once per slot behind the copies' locks
  (`VICTORY_HEAP_FIND_ONCE=0`: per slot). The texture side's read-only
  looks (fingerprints, mapped bytes, whether a host copy holds the
  memory's bytes) are made 64 slots ahead at a time on 4 threads of their
  own (`VICTORY_LOOK_THREADS`; `VICTORY_TEXTURE_LOOKS_AHEAD=0`: on the
  recording thread); what is recorded into the list (states, uploads)
  stays on the recording thread.
- **At most 256 pages a frame mapped side by side**
  (`VICTORY_MAP_WIDE_PAGES`; 0: no cap; 1024 in run 16:07 made mapping 3x cheaper but frames
  slower, 74 ms at the median against 56): arriving in a new part of the
  city, 8 threads mapping thousands of pages at once held the process's
  address space, and frames took 200-515 ms (run 13:05). Past the cap the
  frame's pages are mapped on 2 threads (`VICTORY_MAP_SPILL_THREADS`, which
  `scripts/play.ps1` sets to 2; 8 maps them as wide as below the cap; 1: the calling
  thread alone, which put 249,342 pages of run 14:23 one after the other
  on the thread the title streams models and textures on). A
  line every five seconds says what the title's mapping calls took
  ("the title's page mappings per second": calls, pages, ms, us a page,
  the longest call).
- **Pipelines handed over in pieces stay refused**
  (`DeserializeGraphicsPipelineStateX` 0x1c8 and
  `DeserializeComputePipelineStateX` 0x218; the GDK's `d3d12_xs.h`): the
  title then makes them from their shader containers. Answering 0x218
  from the pieces (run 13:54) had it take those in place of 1,100 of its
  usual compute pipelines, most of which did not translate: the world
  stayed black. Placed texture views of no memory (address 0) are null
  descriptors and no longer warned about.
- **The submitting thread's own workers** (`VICTORY_SUBMIT_THREADS=<n>`, 4
  by default; 0 shares the others): its refreshes went into the one queue
  of kept threads behind the list threads' texture refreshes and other
  spread work (some 20 ms a frame of it waiting, run c5a9b0d) while a third
  of the 5950X's cores stood idle; they now go to threads of its own.
- **Windows of a stretch** (`VICTORY_WINDOW_RUNS=1`, with renderer port 1;
  off by default since run afca6c3: such stretches lie in the page pool the
  title remaps as it streams, and a window in place keeps showing the old
  pages until it and the slots that show it are made again, where a copy's
  refresh reads the new ones; that run had black roads and props while
  driving and trees in one flat colour, and gained no frame time): 5,502
  windows a run were refused in place because
  their 4 MiB cell was not one stretch of a section (pages unmapped, or
  shown from elsewhere) and were copied whole. An ask with a length that
  lies in one stretch of such a cell now gets a window of that stretch, cut
  to the cell and placed in the title's memory like a cell that is one
  stretch, if the cut is 1 MiB or more. (With every stretch taken, run
  d454811 placed 7,641 windows of some 200 KB in 6,173 heaps of their own,
  let 5,558 go again as the title remapped its page pool, which it shows
  64 KiB at a time, and was slower: 92.5 ms a frame against 72.9.) Asks without a length, asks over more than one stretch, and
  windows made already stay as they were. Port 1's line counts the
  refusals by layout and the windows of a stretch placed or copied. With
  port 1 on, the in-place census (which copies could be in place, and how;
  for cells with holes or scattered pages, their stretches) is logged 120
  and 300 seconds into the run without `VICTORY_INPLACE_PROBE`.
- **One buffer over scattered pages is not possible**: the test
  `inplace::reserved_probe` (run by name, no game) maps tiles of a reserved
  buffer onto a heap opened from a view of a section, or from the section
  whole. The D3D12 runtime refuses both and removes the device
  (`DXGI_ERROR_INVALID_CALL`), on every card; onto a heap of ours the same
  calls pass.
- **Copies on DDR4** (`safecopy.rs`): on the 5950X with DDR4-3600, from
  4 KiB to 512 KiB pieces the library's copy and `rep movsb` both ran at
  12-13 GB/s (each destination line is read before it is stored into), and
  32-byte non-temporal stores at 19-22 GB/s. `bulk()` (snapshots, host
  copies) and the safe copy of title memory now use them from 4 KiB:
  13.2 to 21.8 GB/s in 64 KiB pieces. `VICTORY_BULK_COPY=1`: `rep movsb` as
  before; `=0`: the library's copy.
- **Threads on the memory bus** (`VICTORY_BUS_THREADS`, 3): one or two threads
  fill DDR4-3600 (copies 21.4 GB/s on one thread, 22.1 on two, 18.3 on six;
  compares 19.3, 22.1, 19.4). Big copies and snapshot compares are cut into at
  most three pieces of work instead of spreading over six threads.
- **Clamp barriers** (`indirect.rs`, `indirect/batch.rs`, `host/rec.rs`): a
  clamp's pass no longer ends with a second wait for every shader write (only
  the next pass reads the budget, and every pass begins with that wait). The
  leading wait goes through the list's barrier joiner, which keeps one such
  wait per joined call; the launchers set `VICTORY_JOIN_BARRIERS=1`. The
  leading wait stays global: the title writes the arguments through other
  resources over the same memory.
- **Port 2's missed records:** the three title instructions most often named
  as a missed record's block writer (+0x18849c, +0x4e9b4e2, +0x49478d) write
  the frame allocator's bookkeeping (list nodes, block footers, a 0x40-byte
  object), not view records: they are the block's first write after it was
  guarded. Not hooked; the log says so beside them, and writers outside the
  title are named `<module>+<offset>`. So is +0x2a6a94f, a loop that puts
  24-byte vertices (two floats, 1.0, 0x1a or 0xff, a zero qword) into a
  frame allocation; its blocks' missed records lie 255 slots (8,160 bytes)
  apart, the allocator's 8 KiB pieces less their 32-byte footer. The
  warning per missed record is said for the run's first 20 and then at
  powers of two (it began again at every frame line: 43,000 in 30
  minutes), and the frame line names the ten busiest writers.
- **Port 2's catcher** (`VICTORY_PORT_DESCRIPTORS_CATCH=1`, with port 2;
  off by default since run c5a9b0d, where it saw nothing in 308 blocks): since a block's first write never names a missed
  record's writer, the block of a missed record is caught for two frames,
  one block every eight frames, two at a time: each store of the title's
  into it faults, is done beside the guard (`titlewrite::store_caught`; the
  block stays read-only and is told as written) and is noted by its
  instruction, record by record, up to 2,048 stores a block. The fallback's
  next look at the block names the store that wrote each missed record
  ("the store that wrote a missed view record, caught"), and a line of its
  own gives the instructions by count: the ones to hook. It notes the store
  that wrote each record's first word (its tag) and, for a copy routine, the
  two frames that called it. Run afca6c3 caught 23 missed records, 21 of
  them stored by the runtime's `memcpy` (the head store at its end); the
  title's own `memcpy` and `memmove` are ours and mark view records, so the
  layer's own writes into the heap (read-backs of what the card wrote, the
  title's buffer copies done on the CPU, landings, the kernel's writes) now
  mark the slots they touch (`port_descriptors::ours_wrote`).
- **Copies made aside** (`VICTORY_MAKE_ASIDE=1`, `shadow.rs`): timelines of a
  session showed the list threads waiting 20-40 ms at a time for the copy
  map's lock while one thread made a copy or opened title memory in place
  under it. Copies and windows are now made with the map let go, one maker
  at a time; a window made while the title's mappings changed is made again
  under the lock.
- **Texture looks** (`VICTORY_TEXTURE_LOOK_MS=500`, set by the launchers): a
  texture slot whose memory was not there was looked at again only every
  16-256 frames (13-18 s at 15 fps); 165,452 textures waited a mean of 11.8 s.
- **Crashes while driving** (2026-11-27 17:31, 17:39): the title's block
  allocator found a freed block's list node overwritten (title+0x4dac783).
  Gone with `SUBMIT_FRAMES=2`, `FILL_FORWARD`, `PLACED_ORDER`, `COPY_AHEAD`,
  `UP_QUEUE` and `TEXBACK_FREE` off in the launchers (a 5-minute drive
  without a crash).

Launchers: `Run VIctory 9070XT (No RT).bat` (the one to play), `(No RT,
strict order)` (ordering alone, to compare the picture), `(No RT, 1080p)`,
`(Ray Tracing)`; the earlier ones are in `A:\gta666\More launchers`.

## How to run it

You need Windows 10/11 x64, a CPU with AVX2, a Direct3D 12 GPU with shader
model 6.6 and mesh shaders, Rust (the toolchain is pinned), the MSVC build
tools, and your own dump of the title.

```powershell
git clone https://github.com/gta6enjoyerfrfr/VIctory-9070XT victory-9070xt
cd victory-9070xt
copy victory.example.toml victory.toml      # then set your paths, outside this folder
cargo build --locked --profile diag -p victory --features diagnostics
scripts\play.ps1 -Exe <path of your copy's executable>
```

`scripts\play.ps1 -Safe` leaves out the newest, faster ways; try it first when
something is wrong. `-RayTracing` turns the title's ray-traced indirect light on.

On a hybrid-graphics PC, the runtime and offline pipeline checks prefer a
high-performance adapter with Shader Model 6.6. The runtime logs its adapter
name, PCI vendor and device IDs, and dedicated VRAM. Set
`VICTORY_D3D12_ADAPTER` to a zero-based DXGI index or part of the adapter's
name to select it explicitly. With the launcher, pass
`-More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`.

Before the first run, ahead of time (both can be stopped and go on later):

```powershell
target\diag\victory.exe shaders <the shader archives>   # every shader translated, minutes
target\diag\victory.exe warm --used                     # pipelines earlier runs drew with, for a new driver or build
```

Commands, debugging switches and upstream's own description:
[README-fxceless.md](README-fxceless.md). Every `VICTORY_...` switch is
described in a comment where it is read.

## What is different here

In short; the reasons and the measurements are in [findings.md](findings.md).

- **List calls are written down, not carried out, on the title's threads**
  (`VICTORY_THIN`): eight threads of ours translate them.
- **Submissions are prepared by a thread of ours and joined**
  (`VICTORY_ASYNC_SUBMIT`, `VICTORY_JOIN_PARTS`), with what can be spread over
  threads spread: refreshes, compares (AVX2), descriptor records, landings.
- **What shaders wrote comes back beside the write guards**, by the dwords that
  changed, on a thread of its own (`VICTORY_RELAY`, `VICTORY_LAND`).
- **Buffer fills that need bytes still on the card are done on the card**
  (`VICTORY_CARD_STEPS`) instead of waiting for it.
- **The title's writes are caught more cheaply**: one view opened at a fault,
  blocks that rest, places in the title's code that look before they write.
- **Textures go up on a copy queue of their own** and a slot shows one only after
  its upload ran, which also ended a device loss that came every 15 minutes or so.
- **Boats float**: textures that shaders write and the title's CPU reads go back
  to title memory (from fxceless and Geckomacabre, on by default here).
- **Frame record and replay** with per-pass times and shader variants compared
  turn by turn ([replay.md](replay.md)).

## Credits

This is a tree of other people's work with more on top. The history is kept, and
commits taken from elsewhere name the commit and its author.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**: the fork
  this one started from, and the people whose pull requests it carries.
- **[DexNom/VIctory](https://github.com/DexNom/VIctory)**: ray tracing fixes,
  cube gradients, sparse textures.
- **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**:
  the ambient light idea, pipeline workers, and work by romainhedouin.
- **[FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY)**.
- **[myokex/victory-amd](https://github.com/myokex/victory-amd)**: the guard over
  every view of a page (with Spexivus, joroyt and tightfall), and Joshua Odom's
  reads into title memory.
- **Geckomacabre** and **cxy0072019-sketch**: the texture read-back.
- **[Grimkaaah/Victory-Grimkaaah](https://github.com/Grimkaaah/Victory-Grimkaaah)**: the in-place
  indirect order, the reaper (after mgrein a2cf68bb), free texture read-backs, copies made ahead,
  forwarded fills.
- **[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same
  title behaves under another layer; no code of it is here.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](../LICENSE); the one file that is not
covered is named in [asset-policy.md](asset-policy.md).
