//! Renderer port #2: the title's writes of descriptor records into its
//! shader-visible heap say which slots they wrote, and the per-frame look at
//! every changed heap page goes (`VICTORY_PORT_DESCRIPTORS=1`, off by
//! default; read in [`on`]).
//!
//! What the title does (game_scarlett_master.exe; `victory-loader`'s
//! `descriptor_sites` has the code): its placed shader-visible view heap is
//! the memory of its frame allocator (image +0x4d9f400), which hands out the
//! draws' and dispatches' descriptor tables and much else (constants, list
//! nodes). The tables are filled one 32-byte record at a time by six stores
//! in two functions (+0x4d9efd0, +0x4eec8e0); views made by our calls
//! (`Create*View`, `CopyDescriptors*`) are mirrored where they are made
//! (`descriptor::mirror`). What the layer did before: the write watch's
//! changed 64 KiB pages of the heap, every slot on them read and compared
//! with the one last seen (~290 pages, ~600,000 slots, 15-16 ms a frame of
//! the heap-sync thread, 5-7 of it asking the watch, run port1-3).
//!
//! What is done here: the six stores are patched (`descriptor_sites`) to set
//! a byte per slot and per 128 slots in maps of ours ([`MARKS`]), and our own
//! mirroring marks too; `descriptor::sync_heaps` takes the marked slots
//! ([`take`]) in place of the changed pages, and compares and makes only
//! those, as before.
//!
//! Correctness first, the fallback: once a frame a few of the pages the
//! write watch says were written ([`check_budget`], every
//! [`check_every`] frames asked; `VICTORY_PORT_DESCRIPTORS_CHECK=all
//! VICTORY_PORT_DESCRIPTORS_EVERY=1`: all of them at every sync, see
//! [`budget_of`]) are looked at whole, as before; a slot found
//! with a new view record that no mark told of is made (so it is right from
//! then on) and counted, with the place in the title's code that last
//! faulted on its 64 KiB block when the guards saw one ([`faulted`]): a writer
//! the patches miss shows in the log. Records that are not views (the
//! allocator's other data) are made as before and counted apart.
//!
//! Assumption: a slot whose view record the title overwrote with other data
//! (not a view) and no mark told of keeps showing its old view on the host
//! until the fallback looks at its page; nothing reads such a slot as a
//! descriptor (the title wrote no descriptor there).

use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::{AcqRel, Acquire, Relaxed, Release}};

/// Whether renderer port #2 is on.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // Read once, here: the switch of renderer port #2.
    *ON.get_or_init(|| std::env::var("VICTORY_PORT_DESCRIPTORS").is_ok_and(|v| v.trim() == "1"))
}

/// What the patched stores read (`victory_loader::descriptor_sites`,
/// `MARKS_LEN` bytes): the heap's first byte, its length (0: none), the map
/// of slots, the map of chunks of [`CHUNK`] slots.
#[repr(C)]
pub struct Marks {
    start: AtomicU64,
    len: AtomicU64,
    slots: AtomicPtr<AtomicU8>,
    chunks: AtomicPtr<AtomicU8>,
}

const _: () = assert!(size_of::<Marks>() == 32);

pub static MARKS: Marks = Marks {
    start: AtomicU64::new(0),
    len: AtomicU64::new(0),
    slots: AtomicPtr::new(std::ptr::null_mut()),
    chunks: AtomicPtr::new(std::ptr::null_mut()),
};

/// Slots a byte of the map of chunks stands for (4 KiB of records).
const CHUNK: usize = 128;

/// Where the stores' cells are, for `descriptor_sites::apply`.
pub fn marks_address() -> usize {
    std::ptr::from_ref(&MARKS) as usize
}

/// The title's image (base, size) and how many of its stores were patched.
static IMAGE: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// Told by the launcher: `patched` of the title's record stores in the image
/// at `base` (`size` bytes) mark their slots.
pub fn hooked(base: usize, size: usize, patched: usize) {
    IMAGE[0].store(base, Relaxed);
    IMAGE[1].store(size, Relaxed);
    IMAGE[2].store(patched, Relaxed);
}

/// Whether [`take`] stands for the heap's changed pages: the switch is on and
/// the stores were patched.
fn working() -> bool {
    on() && IMAGE[2].load(Relaxed) > 0
}

/// The heap whose slots are marked: its slots, and the places in the title's
/// code that last faulted on each of its 64 KiB blocks.
struct Adopted {
    start: u64,
    count: usize,
    slots: &'static [AtomicU8],
    chunks: &'static [AtomicU8],
    writers: &'static [AtomicUsize],
}

static ADOPTED: std::sync::RwLock<Option<Adopted>> = std::sync::RwLock::new(None);

/// A placed shader-visible view heap of `count` records at `start`: the
/// first such is the one whose slots are marked. Whether it is.
pub(crate) fn adopt(start: u64, count: u32) -> bool {
    working() && adopt_now(start, count)
}

fn adopt_now(start: u64, count: u32) -> bool {
    let mut adopted = ADOPTED.write().unwrap_or_else(|e| e.into_inner());
    if adopted.is_some() {
        tracing::info!(start = format_args!("{start:#x}"), count, "renderer port 2: another placed view heap, looked at by its pages as before");
        return false;
    }
    let count = count as usize;
    let leak = |n: usize| -> &'static [AtomicU8] { Box::leak((0..n).map(|_| AtomicU8::new(0)).collect()) };
    // (Never freed: a store of the title's may be marking while the heap
    // goes; a few MB at most.)
    let slots = leak(count);
    let chunks = leak(count.div_ceil(CHUNK));
    let writers: &'static [AtomicUsize] = Box::leak((0..(count * 32).div_ceil(1 << 16)).map(|_| AtomicUsize::new(0)).collect());
    MARKS.slots.store(slots.as_ptr().cast_mut(), Release);
    MARKS.chunks.store(chunks.as_ptr().cast_mut(), Release);
    MARKS.start.store(start, Release);
    // Last: a store that sees a length sees the rest.
    MARKS.len.store(count as u64 * 32, Release);
    *adopted = Some(Adopted { start, count, slots, chunks, writers });
    tracing::info!(
        start = format_args!("{start:#x}"),
        count,
        stores = IMAGE[2].load(Relaxed),
        "renderer port 2: the title's view heap's slots are told by its record stores and our calls, not looked for on its pages (VICTORY_PORT_DESCRIPTORS)"
    );
    true
}

/// The heap at `start` goes: nothing more is marked for it.
pub(crate) fn let_go(start: u64) {
    let mut adopted = ADOPTED.write().unwrap_or_else(|e| e.into_inner());
    if adopted.as_ref().is_some_and(|a| a.start == start) {
        MARKS.len.store(0, Release);
        *adopted = None;
        tracing::info!(start = format_args!("{start:#x}"), "renderer port 2: the marked view heap went");
    }
}

/// Whether the heap at `start` is the one whose slots are marked.
pub(crate) fn adopted(start: u64) -> bool {
    ADOPTED.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|a| a.start == start)
}

/// Marks the slot at `handle` (a record our own calls wrote), if it is in the
/// marked heap.
#[inline]
pub(crate) fn mark(handle: u64) {
    let len = MARKS.len.load(Acquire);
    if len == 0 {
        return;
    }
    let at = handle.wrapping_sub(MARKS.start.load(Relaxed));
    if at >= len {
        return;
    }
    let slot = (at / 32) as usize;
    // SAFETY: the maps are leaked, as long as the length says.
    unsafe {
        (*MARKS.slots.load(Relaxed).add(slot)).store(1, Release);
        (*MARKS.chunks.load(Relaxed).add(slot / CHUNK)).store(1, Release);
    }
    MARKED_BY_US.fetch_add(1, Relaxed);
}

/// Whether slot `index`'s mark is set (told, not yet taken).
fn marked(a: &Adopted, index: u32) -> bool {
    a.slots.get(index as usize).is_some_and(|s| s.load(Acquire) != 0)
}

/// The marked slots of the heap at `start`, each mark cleared, as runs of
/// slots `(first, count)`; `None` if it is not the marked heap.
pub(crate) fn take(start: u64) -> Option<Vec<(u32, u32)>> {
    let began = std::time::Instant::now();
    let adopted = ADOPTED.read().unwrap_or_else(|e| e.into_inner());
    let a = adopted.as_ref().filter(|a| a.start == start)?;
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut n = 0u64;
    for (c, chunk) in a.chunks.iter().enumerate() {
        if chunk.load(Relaxed) == 0 {
            continue;
        }
        // Cleared before its slots are read: a mark set meanwhile sets it again.
        chunk.swap(0, AcqRel);
        let first = c * CHUNK;
        for (i, slot) in a.slots[first..(first + CHUNK).min(a.count)].iter().enumerate() {
            if slot.load(Relaxed) == 0 || slot.swap(0, AcqRel) == 0 {
                continue;
            }
            let index = (first + i) as u32;
            n += 1;
            match runs.last_mut() {
                Some((at, len)) if *at + *len == index => *len += 1,
                _ => runs.push((index, 1)),
            }
        }
    }
    TAKEN[0].fetch_add(n, Relaxed);
    TAKEN[1].fetch_add(1, Relaxed);
    TAKEN[2].fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    Some(runs)
}

/// A write fault of the title's at `at` (from its instruction at `rip`),
/// if in the marked heap: who wrote its block last, for [`missed`].
pub(crate) fn faulted(at: usize, rip: usize) {
    if MARKS.len.load(Relaxed) == 0 {
        return;
    }
    let Ok(adopted) = ADOPTED.try_read() else { return };
    if let Some(a) = adopted.as_ref() {
        let off = (at as u64).wrapping_sub(a.start);
        if let Some(w) = a.writers.get((off >> 16) as usize) {
            w.store(rip, Relaxed);
        }
    }
}

/// Frames between askings of the write watch for the fallback
/// (`VICTORY_PORT_DESCRIPTORS_EVERY=<frames>`, 8 if not given).
fn check_every() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| every_of(std::env::var("VICTORY_PORT_DESCRIPTORS_EVERY").ok().as_deref()))
}

/// Pages the fallback looks at a frame (`VICTORY_PORT_DESCRIPTORS_CHECK=<pages>`,
/// 16 if not given; `all`: every written page at every sync; 0: none).
fn check_budget() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| budget_of(std::env::var("VICTORY_PORT_DESCRIPTORS_CHECK").ok().as_deref()))
}

/// What `VICTORY_PORT_DESCRIPTORS_CHECK` says: 16 pages a frame unless told
/// otherwise; `all` (with `VICTORY_PORT_DESCRIPTORS_EVERY=1`): every page the
/// write watch says was written, at every sync, as the layer looked before the
/// port. With 16 pages, 110-250 view records a frame on them had no mark
/// (run pop-1; 70-175 with `VICTORY_PORT_COPIES=1`, pop-4), so slots of
/// textures picked by index can show an older view until the fallback comes
/// round. Looking at every page made them right but cost 15-25 ms a frame
/// in the boat scenes, and the trees and palms that come and go flickered
/// just the same (runs pop-5, pop-6: POPIN.md), so it is not the default.
fn budget_of(spec: Option<&str>) -> usize {
    match spec.map(str::trim) {
        None => 16,
        Some("all") => usize::MAX,
        Some(v) => v.parse().unwrap_or(16),
    }
}

/// What `VICTORY_PORT_DESCRIPTORS_EVERY` says (unset: 8).
fn every_of(spec: Option<&str>) -> u64 {
    spec.and_then(|v| v.trim().parse().ok()).unwrap_or(8u64).max(1)
}

/// Milliseconds of our threads' time the fallback may take a frame
/// (`VICTORY_PORT_DESCRIPTORS_CHECK_MS=<ms>`; unset or 0: no cap, the page
/// budget alone). The pages a frame follow from the time a page took lately
/// ([`pages_for`]), never more than [`check_budget`]. Every written page at
/// once was 13-19 ms a frame of the records' threads (run f048390), which
/// the pass over the heap's buffer views waits for on the same threads, and
/// the submitting thread after it.
fn check_ms() -> f64 {
    static MS: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *MS.get_or_init(|| {
        std::env::var("VICTORY_PORT_DESCRIPTORS_CHECK_MS")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|ms| ms.is_finite() && *ms > 0.0)
            .unwrap_or(0.0)
    })
}

/// The pages a frame that fit in `cap_ns` at `ns_a_page` (0: not known yet),
/// at least [`FEWEST`], at most `budget`.
fn pages_for(cap_ns: f64, ns_a_page: f64, budget: usize) -> usize {
    if cap_ns <= 0.0 || ns_a_page <= 0.0 {
        return budget;
    }
    ((cap_ns / ns_a_page) as usize).max(FEWEST).min(budget)
}

/// The fewest pages a frame under the cap: the fallback goes on round the heap.
const FEWEST: usize = 8;

/// Since the start: nanoseconds of the fallback's pages ([`checked`]).
static CHECK_NS_ALL: AtomicU64 = AtomicU64::new(0);

/// A page of the fallback was looked at in `ns`.
pub(crate) fn checked(ns: u64) {
    CHECKED[4].fetch_add(ns, Relaxed);
    CHECK_NS_ALL.fetch_add(ns, Relaxed);
}

/// The pages a frame [`to_check`] gave last (for the frame line).
static BUDGET: AtomicU64 = AtomicU64::new(0);

/// The fallback's pages: those the watch said were written, not looked at yet;
/// the frame it last asked in, and the frame it last looked in.
struct Fallback {
    pages: std::collections::BTreeSet<usize>,
    asked: u64,
    looked: u64,
    /// The page it goes on from (round the heap).
    next: usize,
    /// The pages its last look gave, and [`CHECK_NS_ALL`] then.
    gave: usize,
    ns_then: u64,
    /// Nanoseconds a page lately (a mean that follows the last looks).
    ns_a_page: f64,
}

static FALLBACK: std::sync::Mutex<Fallback> =
    std::sync::Mutex::new(Fallback { pages: std::collections::BTreeSet::new(), asked: 0, looked: 0, next: 0, gave: 0, ns_then: 0, ns_a_page: 0.0 });

/// Whether the fallback is whole: every written page, at every sync of the
/// heaps (several a frame), as the layer looked before the port.
fn whole() -> bool {
    check_budget() == usize::MAX && check_every() == 1
}

/// Whether to ask the write watch of the marked heap now (whole: at every
/// sync; else once in [`check_every`] frames).
pub(crate) fn ask_due(frame: u64) -> bool {
    if whole() {
        return true;
    }
    let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    if check_budget() == 0 || f.asked != 0 && frame < f.asked + check_every() {
        return false;
    }
    f.asked = frame.max(1);
    true
}

/// What the watch said was written (byte ranges), for later.
pub(crate) fn asked(ranges: &[(usize, usize)]) {
    let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    for &(from, to) in ranges {
        let mut page = from & !(crate::watch::PAGE - 1);
        while page < to {
            f.pages.insert(page);
            page += crate::watch::PAGE;
        }
    }
}

/// The pages to look at whole now (whole: all those asked of, at every
/// sync; else once a frame, none after).
pub(crate) fn to_check(frame: u64) -> Vec<usize> {
    let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    if whole() {
        let_go_caught(frame);
        let out: Vec<usize> = std::mem::take(&mut f.pages).into_iter().collect();
        CHECKED[0].fetch_add(out.len() as u64, Relaxed);
        return out;
    }
    if f.looked == frame {
        return Vec::new();
    }
    f.looked = frame;
    let_go_caught(frame);
    // What the last look's pages took (they were all looked at by now: the
    // sync that took them waited for its threads).
    let ns_now = CHECK_NS_ALL.load(Relaxed);
    if f.gave > 0 {
        let a_page = ns_now.saturating_sub(f.ns_then) as f64 / f.gave as f64;
        f.ns_a_page = if f.ns_a_page == 0.0 { a_page } else { 0.75 * f.ns_a_page + 0.25 * a_page };
    }
    let budget = pages_for(check_ms() * 1e6, f.ns_a_page, check_budget());
    BUDGET.store(budget.min(u64::MAX as usize) as u64, Relaxed);
    let mut out = Vec::new();
    while out.len() < budget {
        let from = f.next;
        let Some(&page) = f.pages.range(from..).next().or_else(|| f.pages.iter().next()) else {
            break;
        };
        f.pages.remove(&page);
        f.next = page + crate::watch::PAGE;
        out.push(page);
    }
    CHECKED[0].fetch_add(out.len() as u64, Relaxed);
    BACKLOG.store(f.pages.len() as u64, Relaxed);
    f.gave = out.len();
    f.ns_then = ns_now;
    out
}

/// The written pages the fallback had not looked at after its last look
/// ([`to_check`]): 0 when its budget covers what the title writes.
static BACKLOG: AtomicU64 = AtomicU64::new(0);

/// The fallback found `n` changed records that are no views (a job's, at once).
pub(crate) fn others_changed(n: u64) {
    if n != 0 {
        CHECKED[2].fetch_add(n, Relaxed);
    }
}

/// The fallback found slot `index` (at `handle`) with a new record: a view
/// record that no mark told of is counted and said.
pub(crate) fn missed(index: u32, handle: u64, view: bool, tabled: bool) {
    if !view {
        CHECKED[2].fetch_add(1, Relaxed);
        return;
    }
    if tabled {
        // A draw read it through a table lately: the draw makes it anyway.
        CHECKED[5].fetch_add(1, Relaxed);
    }
    let adopted = ADOPTED.read().unwrap_or_else(|e| e.into_inner());
    let Some(a) = adopted.as_ref() else { return };
    if marked(a, index) {
        // Told, not taken yet.
        CHECKED[3].fetch_add(1, Relaxed);
        return;
    }
    CHECKED[1].fetch_add(1, Relaxed);
    // Said by the run's count, not the line's (which starts again at every
    // frame line: 43,000 such warnings in a 30-minute run).
    let n = MISSED_ALL.fetch_add(1, Relaxed);
    let rip = a.writers.get(((handle - a.start) >> 16) as usize).map_or(0, |w| w.load(Relaxed));
    let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
    let writer = writer_name(rip, base, size);
    {
        let mut by = WRITERS.lock().unwrap_or_else(|e| e.into_inner());
        *by.entry(writer.clone()).or_default() += 1;
    }
    // The record's own writer, if the catcher saw its store; else its block
    // is caught some frames on.
    let own = own_writer(handle);
    match own {
        Some((own, via)) => {
            let mut name = own_name(own, base, size);
            if via[0] != 0 {
                let vias: Vec<String> = via.iter().filter(|&&v| v != 0).map(|&v| own_name(v, base, size)).collect();
                name = format!("{name} called from {}", vias.join(" < "));
            }
            let k = CAUGHT[3].fetch_add(1, Relaxed);
            *OWN_WRITERS.lock().unwrap_or_else(|e| e.into_inner()).entry(name.clone()).or_default() += 1;
            if k < 20 || k.is_power_of_two() {
                tracing::warn!(
                    slot = index,
                    handle = format_args!("{handle:#x}"),
                    own_writer = %name,
                    block_writer = %writer,
                    "renderer port 2: the store that wrote a missed view record, caught (VICTORY_PORT_DESCRIPTORS_CATCH)"
                );
            }
        }
        None => arm(handle, crate::frame::current()),
    }
    if own.is_none() && (n < 20 || n.is_power_of_two()) {
        tracing::warn!(
            slot = index,
            handle = format_args!("{handle:#x}"),
            %writer,
            "renderer port 2: a view record in the title's heap that no store told of (found by the fallback; made now)"
        );
    }
}

// The catcher (`VICTORY_PORT_DESCRIPTORS_CATCH=1`, with port #2; off by
// default). A missed record's block writer ([`faulted`]) is the block's first
// write after it was guarded: the frame allocator's bookkeeping, a vertex
// loop, the runtime's `memcpy` (run d454811's writers, `BOOKKEEPING`), never
// the record's. So a block where a record was missed is caught: while it is,
// every store of the title's into it faults, is done beside the guards
// (`crate::titlewrite::store_caught`, the block stays read-only and is told
// as written) and is noted by its instruction, record by record. The next
// look of the fallback at the block then names the instruction that wrote
// each missed record: the one to hook. [`CATCHES`] blocks at a time, for
// [`CATCH_FRAMES`] frames each, at most [`CATCH_STORES`] stores a block (a
// fault each, some microseconds), a block every [`CATCH_EVERY`] frames.

/// Blocks caught at a time.
const CATCHES: usize = 2;
/// Frames a block stays caught.
const CATCH_FRAMES: u64 = 2;
/// Stores done beside the guards in a caught block, at most; then it is
/// opened by its next fault as any other.
const CATCH_STORES: u32 = 2048;
/// Frames from one block's catching to the next's.
const CATCH_EVERY: u64 = 8;
/// Records of a block.
const RECORDS: usize = crate::watch::PAGE / 32;

/// A block being caught.
struct Catch {
    /// Its number + 1 (0: none, `u64::MAX`: being made ready).
    block: AtomicU64,
    /// The frame it was caught in.
    armed: AtomicU64,
    /// Stores done beside the guards in it since.
    stores: AtomicU32,
    /// The heap's first record whose first byte lies in the block.
    first: AtomicU64,
    /// By record from `first` on: the instruction that stored into it last
    /// (0: none); the one that stored its first word (its tag) last, and the
    /// two frames above that one (a copy routine's callers).
    by_record: [AtomicU64; RECORDS],
    by_tag: [AtomicU64; RECORDS],
    tag_via: [[AtomicU64; 2]; RECORDS],
}

static CATCH: [Catch; CATCHES] = [const {
    Catch {
        block: AtomicU64::new(0),
        armed: AtomicU64::new(0),
        stores: AtomicU32::new(0),
        first: AtomicU64::new(0),
        by_record: [const { AtomicU64::new(0) }; RECORDS],
        by_tag: [const { AtomicU64::new(0) }; RECORDS],
        tag_via: [const { [const { AtomicU64::new(0) }; 2] }; RECORDS],
    }
}; CATCHES];

/// Blocks being caught now (the fault handler's first look), and the frame
/// the last one was caught in.
static CAUGHT_NOW: AtomicU64 = AtomicU64::new(0);
static LAST_CAUGHT: AtomicU64 = AtomicU64::new(0);

/// Since the start: blocks caught, stores done beside the guards in them,
/// stores the catcher could not do (noted, the block opened), missed
/// records whose own writer was caught.
static CAUGHT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Since the start: the missed records by the instruction that stored into them.
static OWN_WRITERS: std::sync::Mutex<std::collections::BTreeMap<String, u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Off unless `VICTORY_PORT_DESCRIPTORS_CATCH=1`: run c5a9b0d's catcher saw
/// no missed record's store in 308 blocks, for 26,933 faults.
fn catch_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| on() && std::env::var_os("VICTORY_PORT_DESCRIPTORS_CATCH").is_some_and(|v| v == "1"))
}

/// The heap's record that holds the byte at `at`, from its start `start`.
fn record_of(at: u64, start: u64) -> u64 {
    (at - start) / 32
}

/// The block of the heap's memory being caught that holds `at`, if any.
fn catch_of(at: u64) -> Option<&'static Catch> {
    let block = at / crate::watch::PAGE as u64 + 1;
    CATCH.iter().find(|c| c.block.load(Acquire) == block)
}

/// Catches the block of the record at `handle`, if the catcher is on, a
/// place is free and the last was caught [`CATCH_EVERY`] frames ago or more.
fn arm(handle: u64, frame: u64) {
    if catch_on() {
        arm_now(handle, frame);
    }
}

/// [`arm`] without the switch.
fn arm_now(handle: u64, frame: u64) {
    let last = LAST_CAUGHT.load(Relaxed);
    if last != 0 && frame < last + CATCH_EVERY || catch_of(handle).is_some() {
        return;
    }
    let start = MARKS.start.load(Relaxed);
    let block = handle / crate::watch::PAGE as u64;
    for c in &CATCH {
        if c.block.compare_exchange(0, u64::MAX, AcqRel, Relaxed).is_err() {
            continue;
        }
        if LAST_CAUGHT.swap(frame.max(1), AcqRel) != last {
            // Another thread caught one meanwhile.
            c.block.store(0, Release);
            return;
        }
        c.stores.store(0, Relaxed);
        c.armed.store(frame, Relaxed);
        c.by_record.iter().chain(&c.by_tag).chain(c.tag_via.iter().flatten()).for_each(|r| r.store(0, Relaxed));
        c.first.store((block * crate::watch::PAGE as u64).saturating_sub(start).div_ceil(32), Relaxed);
        c.block.store(block + 1, Release);
        CAUGHT_NOW.fetch_add(1, Relaxed);
        CAUGHT[0].fetch_add(1, Relaxed);
        return;
    }
}

/// Lets go of the blocks caught [`CATCH_FRAMES`] frames ago (once a frame,
/// by [`to_check`]).
fn let_go_caught(frame: u64) {
    for c in &CATCH {
        let block = c.block.load(Acquire);
        if block != 0 && block != u64::MAX && frame >= c.armed.load(Relaxed) + CATCH_FRAMES {
            c.block.store(0, Release);
            CAUGHT_NOW.fetch_sub(1, Relaxed);
        }
    }
}

/// For the fault handler (`crate::watch`): whether a write at `at` is in a
/// block being caught that may take more stores.
pub(crate) fn catching(at: usize) -> bool {
    if CAUGHT_NOW.load(Relaxed) == 0 {
        return false;
    }
    let (start, len) = (MARKS.start.load(Relaxed), MARKS.len.load(Relaxed));
    let at = at as u64;
    at >= start && at < start + len && catch_of(at).is_some_and(|c| c.stores.load(Relaxed) < CATCH_STORES)
}

/// The catcher did a store of `size` bytes at `at` by the instruction at
/// `rip`, whose frame's callers are `via`.
pub(crate) fn caught(at: usize, size: usize, rip: usize, via: [usize; 2]) {
    CAUGHT[1].fetch_add(1, Relaxed);
    note_store(at as u64, size.max(1) as u64, rip as u64, via, true);
}

/// A store the catcher could not do: its instruction is noted for the record
/// at `at` (the block is opened then, and the later ones go unseen).
pub(crate) fn caught_not_done(at: usize, rip: usize, via: [usize; 2]) {
    CAUGHT[2].fetch_add(1, Relaxed);
    note_store(at as u64, 1, rip as u64, via, false);
}

fn note_store(at: u64, size: u64, rip: u64, via: [usize; 2], counted: bool) {
    let Some(c) = catch_of(at) else { return };
    if counted {
        c.stores.fetch_add(1, Relaxed);
    }
    let start = MARKS.start.load(Relaxed);
    if at < start {
        return;
    }
    let first = c.first.load(Relaxed);
    for record in record_of(at, start)..=record_of(at + size - 1, start) {
        let Some(r) = record.checked_sub(first).map(|r| r as usize).filter(|&r| r < RECORDS) else {
            continue;
        };
        c.by_record[r].store(rip, Relaxed);
        // The store wrote the record's first word: its tag.
        let tag = start + record * 32;
        if at <= tag && tag < at + size {
            c.by_tag[r].store(rip, Relaxed);
            for (slot, via) in c.tag_via[r].iter().zip(via) {
                slot.store(via as u64, Relaxed);
            }
        }
    }
}

/// Of the record at `handle`, if its block is being caught and the catcher
/// saw a store into it: the instruction that wrote its first word last and
/// that store's callers, else the instruction that stored into it last.
fn own_writer(handle: u64) -> Option<(usize, [usize; 2])> {
    let c = catch_of(handle)?;
    let start = MARKS.start.load(Relaxed);
    let r = record_of(handle, start).checked_sub(c.first.load(Relaxed)).map(|r| r as usize).filter(|&r| r < RECORDS)?;
    let tag = c.by_tag[r].load(Relaxed);
    if tag != 0 {
        return Some((tag as usize, c.tag_via[r].each_ref().map(|v| v.load(Relaxed) as usize)));
    }
    let rip = c.by_record[r].load(Relaxed);
    (rip != 0).then_some((rip as usize, [0; 2]))
}

/// Our own writes into title memory (read-backs of what the card wrote,
/// the title's buffer copies done on the CPU, landings of shader writes):
/// the slots of the marked heap they touched are marked, as the title's own
/// table copies' are. The catcher found the runtime's `memcpy` storing the
/// first word of missed records (run afca6c3: 21 of the 23 it saw); the
/// title's `memcpy` and `memmove` are ours and mark the view records they
/// copy, so these were copies of the layer's own.
pub(crate) fn ours_wrote(at: usize, len: usize) {
    if MARKS.len.load(Relaxed) == 0 {
        return;
    }
    let marked = mark_range(at as u64, len as u64);
    if marked > 0 {
        OURS[0].fetch_add(1, Relaxed);
        OURS[1].fetch_add(marked, Relaxed);
    }
}

/// Since the last line: our own writes into the heap ([`ours_wrote`]), and
/// the slots they marked.
static OURS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// For a test of the fault handler (`crate::watch`): `f` with the marked
/// heap at `[start, start + len)` and its first block caught; then as before.
#[cfg(test)]
pub(crate) fn with_caught_heap<R>(start: u64, len: u64, f: impl FnOnce() -> R) -> R {
    let _turn = tests::SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (was_start, was_len) = (MARKS.start.load(Relaxed), MARKS.len.load(Relaxed));
    MARKS.start.store(start, Relaxed);
    MARKS.len.store(len, Relaxed);
    LAST_CAUGHT.store(0, Relaxed);
    arm_now(start, 1_000);
    let out = f();
    let_go_caught(u64::MAX / 2);
    LAST_CAUGHT.store(0, Relaxed);
    MARKS.start.store(was_start, Relaxed);
    MARKS.len.store(was_len, Relaxed);
    out
}

/// [`own_writer`], for that test.
#[cfg(test)]
pub(crate) fn own_writer_for_test(handle: u64) -> Option<usize> {
    own_writer(handle).map(|(rip, _)| rip)
}

/// An instruction that wrote a record itself: the title's offset, or the
/// module (or memory) it is in.
fn own_name(rip: usize, base: usize, size: usize) -> String {
    if rip >= base && rip < base + size {
        return format!("title+{:#x}", rip - base);
    }
    writer_name(rip, base, size)
}

/// The title's instructions that write the frame allocator's own
/// bookkeeping into the heap's memory (game_scarlett_master.exe 1.0.2.1,
/// image offsets; read with `dumpbin /disasm`, 2026-11-27). They are often
/// the first write to a block after it is guarded, so the fault names them
/// as its block's writer ([`faulted`]), but they write no view record: the
/// record [`missed`] found was written later in the same block by code
/// that did not fault.
const BOOKKEEPING: [(usize, &str); 5] = [
    // +0x188430: a 24-byte node from the frame allocator (+0x4d9f400),
    // pushed on a list: `mov [rbx], rdx`.
    (0x18_849c, "a list node of the frame allocator's"),
    // +0x4e9b480: a 24-byte footer at the end of a block it hands out:
    // `mov qword ptr [r14], 0`.
    (0x4e9_b4e2, "a block footer of the frame allocator's"),
    // A 0x40-byte object from an allocator's `Allocate(0x40, 0x10)`, filled
    // a dword at a time: `mov [rbx], eax`.
    (0x49_478d, "a 0x40-byte object of an allocator's"),
    // +0x2474a90: as +0x188430, for another allocator (+0x4e32440).
    (0x247_4afc, "a list node of another frame allocator's"),
    // +0x2a6a8ff..+0x2a6a969: a loop that puts 24-byte vertices, two floats
    // from a table, 1.0, 0x1a or 0xff and a zero qword, behind a write
    // pointer it moves on by 24: `vmovlps qword ptr [rcx], xmm6`. Its
    // blocks' missed records lie 255 slots apart (8,160 bytes): the frame
    // allocator's 8 KiB pieces less their 32-byte footer (+0x4e9b4e2).
    (0x2a6_a94f, "24-byte vertices put into a frame allocation"),
];

/// Who wrote the block of a record [`missed`] found, as said in the log: an
/// instruction of the title (`title+<offset>`, with what it writes when it
/// is one of [`BOOKKEEPING`]), of a module (`<module>+<offset>`), or of
/// executable memory no module holds. Cached by address.
fn writer_name(rip: usize, base: usize, size: usize) -> String {
    if rip == 0 {
        return "not known (no fault on its block)".into();
    }
    if rip >= base && rip < base + size {
        let at = rip - base;
        return match BOOKKEEPING.iter().find(|(o, _)| *o == at) {
            Some((_, what)) => format!("title+{at:#x} ({what}: the block's first write, not the record's writer)"),
            None => format!("title+{at:#x}"),
        };
    }
    static NAMES: std::sync::Mutex<Option<std::collections::HashMap<usize, String>>> = std::sync::Mutex::new(None);
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    names.get_or_insert_with(Default::default).entry(rip).or_insert_with(|| outside_name(rip)).clone()
}

/// [`writer_name`] for an address outside the title: the module that holds
/// it and the offset, or the allocation of the memory there.
#[cfg(windows)]
fn outside_name(rip: usize) -> String {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
        GetModuleHandleExW,
    };
    use windows_sys::Win32::System::Memory::{MEM_IMAGE, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, VirtualQuery};
    let mut module = std::ptr::null_mut();
    // SAFETY: an address asked about, not read; the handle is not counted
    // (UNCHANGED_REFCOUNT), so nothing is to be freed.
    let found = unsafe {
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, rip as *const u16, &mut module)
    } != 0;
    if found && !module.is_null() {
        let mut path = [0u16; 260];
        // SAFETY: a buffer of that many characters.
        let n = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&path[..n.min(path.len())]);
        let name = path.rsplit(['\\', '/']).next().unwrap_or("a module");
        return format!("{name}+{:#x} (not the title's)", rip - module as usize);
    }
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: a query about an address, into a buffer of that size.
    let asked = unsafe { VirtualQuery(rip as *const _, &mut info, size_of_val(&info)) } != 0;
    if asked {
        let kind = match info.Type {
            MEM_PRIVATE => "private memory",
            MEM_IMAGE => "an image no module list holds",
            _ => "mapped memory",
        };
        return format!("{rip:#x} (not the title's: {kind}, allocation {:#x}+{:#x})", info.AllocationBase as usize, rip - info.AllocationBase as usize);
    }
    format!("{rip:#x} (not the title's)")
}

#[cfg(not(windows))]
fn outside_name(rip: usize) -> String {
    format!("{rip:#x} (not the title's)")
}

/// The runtime's own `memcpy` and `memmove` ([`import`]).
static REAL: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// Since the last line: the title's copies into the marked heap, records they marked.
static COPIES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// What the title's import of `name` (bound to `address`) is bound to: with
/// the switch, its `memcpy` and `memmove` mark the view records they copy
/// into the heap (the fallback of run port2-2 found ~250 view records a
/// frame on 16 pages that the six stores had not told of, the last writers
/// of their blocks the runtime's `memcpy` among them).
pub fn import(name: &str, address: usize) -> usize {
    let (which, ours) = match name {
        "memcpy" => (0, copy as *const () as usize),
        "memmove" => (1, shift as *const () as usize),
        _ => return address,
    };
    if !on() {
        return address;
    }
    REAL[which].store(address, Relaxed);
    ours
}

type Copy = unsafe extern "system-unwind" fn(*mut u8, *const u8, usize) -> *mut u8;

unsafe extern "system-unwind" fn copy(to: *mut u8, from: *const u8, n: usize) -> *mut u8 {
    // SAFETY: the title's copy, by the function it asked for.
    unsafe { copied(to, from, n, REAL[0].load(Relaxed)) }
}

unsafe extern "system-unwind" fn shift(to: *mut u8, from: *const u8, n: usize) -> *mut u8 {
    // SAFETY: as above.
    unsafe { copied(to, from, n, REAL[1].load(Relaxed)) }
}

/// # Safety
/// `real` copies as `memcpy` does; the rest are the title's.
#[inline]
unsafe fn copied(to: *mut u8, from: *const u8, n: usize, real: usize) -> *mut u8 {
    // SAFETY: the host's function, noted by `import` before the title ran.
    let real: Copy = unsafe { std::mem::transmute(real) };
    // SAFETY: by the caller.
    let out = unsafe { real(to, from, n) };
    let len = MARKS.len.load(Acquire);
    if len != 0 && n >= 4 {
        let start = MARKS.start.load(Relaxed);
        let (lo, hi) = ((to as u64).max(start), (to as u64 + n as u64).min(start + len));
        if lo < hi {
            COPIES[0].fetch_add(1, Relaxed);
            // Each slot whose first word now lies in the copy and is a view's.
            let mut slot = (lo - start).div_ceil(32);
            let mut marked = 0;
            while start + slot * 32 + 4 <= hi {
                let at = start + slot * 32;
                // SAFETY: just written by the copy, inside the heap.
                if unsafe { (at as *const u32).read_unaligned() } == crate::descriptor::VIEW_TAG {
                    mark_slot(slot as usize);
                    marked += 1;
                }
                slot += 1;
            }
            COPIES[1].fetch_add(marked, Relaxed);
        }
    }
    out
}

/// The title's own `memcpy`, whose calls in the frame allocator's two table
/// copiers go to [`title_copy`] (`victory_loader::descriptor_sites::apply_copies`).
static TITLE_MEMCPY: AtomicUsize = AtomicUsize::new(0);

/// Since the last line: the title's table copies into the marked heap through
/// its own `memcpy`, and the slots they marked.
static TITLE_COPIES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The function the title's patched `memcpy` calls go to, with the title's
/// `memcpy` at `real` behind it.
pub fn title_copy_hook(real: usize) -> usize {
    TITLE_MEMCPY.store(real, Relaxed);
    title_copy as *const () as usize
}

/// The title's copy of a descriptor table (or of anything else) by its own
/// `memcpy`: done by it, then every slot of the marked heap the copy wrote a
/// byte of is marked, view record or not (a slot the title made null by a
/// copy must be made again too).
unsafe extern "system-unwind" fn title_copy(to: *mut u8, from: *const u8, n: usize) -> *mut u8 {
    // SAFETY: the title's `memcpy`, noted before the title ran.
    let real: Copy = unsafe { std::mem::transmute(TITLE_MEMCPY.load(Relaxed)) };
    // SAFETY: the title's copy, by the function it asked for.
    let out = unsafe { real(to, from, n) };
    let marked = mark_range(to as u64, n as u64);
    if marked > 0 {
        TITLE_COPIES[0].fetch_add(1, Relaxed);
        TITLE_COPIES[1].fetch_add(marked, Relaxed);
    }
    out
}

/// Marks every slot of the marked heap with a byte in `[to, to + n)`: how many.
fn mark_range(to: u64, n: u64) -> u64 {
    let len = MARKS.len.load(Acquire);
    if len == 0 || n == 0 {
        return 0;
    }
    let start = MARKS.start.load(Relaxed);
    let (lo, hi) = (to.max(start), to.saturating_add(n).min(start + len));
    if lo >= hi {
        return 0;
    }
    let (first, last) = ((lo - start) / 32, (hi - 1 - start) / 32);
    for slot in first..=last {
        mark_slot(slot as usize);
    }
    last - first + 1
}

/// Marks slot `slot` of the marked heap (in it: checked by the caller).
#[inline]
fn mark_slot(slot: usize) {
    // SAFETY: the maps are leaked, as long as the length says.
    unsafe {
        (*MARKS.slots.load(Relaxed).add(slot)).store(1, Release);
        (*MARKS.chunks.load(Relaxed).add(slot / CHUNK)).store(1, Release);
    }
}

/// Our own calls' marks since the last line.
static MARKED_BY_US: AtomicU64 = AtomicU64::new(0);
/// Since the last line: slots taken, takings, nanoseconds taking.
static TAKEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Since the last line, of the fallback: pages looked at whole, view records
/// no mark told of, other records changed (not views), view records told and
/// not taken yet; nanoseconds.
/// and of the view records no mark told of, those of draws' tables.
pub(crate) static CHECKED: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// Since the start: view records the fallback found that no mark told of.
static MISSED_ALL: AtomicU64 = AtomicU64::new(0);
/// Since the start: the missed records by the place that last faulted on their block.
static WRITERS: std::sync::Mutex<std::collections::BTreeMap<String, u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
/// Since the start: slots taken, of them marked by our calls; pages checked.
static ALL: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// With the frame line: what port #2 did per frame over `frames`.
pub(crate) fn line(frames: f64) {
    if !on() {
        return;
    }
    let [taken, takings, ns] = [0, 1, 2].map(|i| TAKEN[i].swap(0, Relaxed));
    let ours = MARKED_BY_US.swap(0, Relaxed);
    let [pages, missed, other, pending, check_ns, tabled] = [0, 1, 2, 3, 4, 5].map(|i| CHECKED[i].swap(0, Relaxed));
    let copies = [0, 1].map(|i| COPIES[i].swap(0, Relaxed));
    let title_copies = [0, 1].map(|i| TITLE_COPIES[i].swap(0, Relaxed));
    let ours_wrote = [0, 1].map(|i| OURS[i].swap(0, Relaxed));
    ALL[0].fetch_add(taken, Relaxed);
    ALL[1].fetch_add(ours, Relaxed);
    ALL[2].fetch_add(pages, Relaxed);
    if !working() {
        tracing::info!("renderer port 2 (VICTORY_PORT_DESCRIPTORS=1): not working, no store of the title's was patched");
        return;
    }
    let writers = {
        let by = WRITERS.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<(&String, &u64)> = by.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1));
        v.iter().take(10).map(|(w, n)| format!("{w} {n}")).collect::<Vec<_>>().join(", ")
    };
    tracing::info!(
        "renderer port 2 (VICTORY_PORT_DESCRIPTORS=1) per frame: {:.0} slots told (of them {:.0} marked by our calls, the rest by the title's {} patched stores) in {:.1} takings, {:.3} ms taking; \
         of the title's memcpy/memmove calls into the heap {:.0}, {:.0} records they marked; its own memcpy's table copies {:.0}, {:.0} slots they marked; our own writes into it (read-backs, copies on the CPU, landings) {:.0}, {:.0} slots they marked; fallback: {:.1} pages looked at whole, {:.2} view records no store told of ({:.2} of them of draws' tables), {:.0} other records changed, {:.1} told and not taken yet, {:.2} ms (a budget of {} pages, VICTORY_PORT_DESCRIPTORS_CHECK_MS), {} written pages left for later looks; \
         since the start: {} slots told ({} by our calls), {} pages looked at, {} view records missed; their writers: {}",
        taken as f64 / frames,
        ours as f64 / frames,
        IMAGE[2].load(Relaxed),
        takings as f64 / frames,
        ns as f64 / 1e6 / frames,
        copies[0] as f64 / frames,
        copies[1] as f64 / frames,
        title_copies[0] as f64 / frames,
        title_copies[1] as f64 / frames,
        ours_wrote[0] as f64 / frames,
        ours_wrote[1] as f64 / frames,
        pages as f64 / frames,
        missed as f64 / frames,
        tabled as f64 / frames,
        other as f64 / frames,
        pending as f64 / frames,
        check_ns as f64 / 1e6 / frames,
        BUDGET.load(Relaxed),
        BACKLOG.load(Relaxed),
        ALL[0].load(Relaxed),
        ALL[1].load(Relaxed),
        ALL[2].load(Relaxed),
        MISSED_ALL.load(Relaxed),
        if writers.is_empty() { "none".into() } else { writers }
    );
    if catch_on() {
        let own = {
            let by = OWN_WRITERS.lock().unwrap_or_else(|e| e.into_inner());
            let mut v: Vec<(&String, &u64)> = by.iter().collect();
            v.sort_by(|a, b| b.1.cmp(a.1));
            v.iter().take(10).map(|(w, n)| format!("{w} {n}")).collect::<Vec<_>>().join(", ")
        };
        let [blocks, done, not_done, found] = CAUGHT.each_ref().map(|n| n.load(Relaxed));
        tracing::info!(
            "renderer port 2's catcher (VICTORY_PORT_DESCRIPTORS_CATCH), since the start: {blocks} blocks caught, {done} stores done beside the guards in them, {not_done} it could not do; {found} missed view records whose own store it saw, by instruction: {}",
            if own.is_empty() { "none yet".into() } else { own }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The marked heap is one for the process: its tests one at a time.
    pub(crate) static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A caught block takes stores up to its share, notes each record's last
    /// writer (a store over two records notes both), lets go after its
    /// frames, and the next block is caught no sooner than it may be.
    #[test]
    fn the_catcher_notes_each_records_own_writer() {
        let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        const P: u64 = crate::watch::PAGE as u64;
        let start = 0x7f00_0000_0000_u64;
        let (was_start, was_len) = (MARKS.start.load(Relaxed), MARKS.len.load(Relaxed));
        MARKS.start.store(start, Relaxed);
        MARKS.len.store(64 * P, Relaxed);
        let record = start + 3 * P + 5 * 32;
        arm_now(record, 100);
        assert!(catching((start + 3 * P + 64) as usize) && !catching((start + 4 * P) as usize));
        assert_eq!(own_writer(record), None);
        let rip = |h: u64| own_writer(h).map(|(rip, _)| rip);
        caught((record + 8) as usize, 8, 0x1234, [0; 2]);
        assert_eq!(rip(record), Some(0x1234));
        // Over the end of record 5 into record 6: its tag, with the callers.
        caught((record + 24) as usize, 16, 0x5678, [0xaa, 0xbb]);
        assert_eq!(own_writer(record + 32), Some((0x5678, [0xaa, 0xbb])));
        // Record 5's tag writer stays the one that wrote its first word: none
        // yet, so the last store into it.
        assert_eq!(rip(record), Some(0x5678));
        caught(record as usize, 4, 0x4444, [0xcc, 0]);
        caught((record + 16) as usize, 8, 0x7777, [0; 2]);
        assert_eq!(own_writer(record), Some((0x4444, [0xcc, 0])), "the tag's writer, not the last store");
        caught_not_done((record + 64) as usize, 0x9abc, [0; 2]);
        assert_eq!(rip(record + 64), Some(0x9abc));
        // Too soon for another block.
        arm_now(start + 9 * P, 101);
        assert!(!catching((start + 9 * P) as usize));
        for _ in 0..CATCH_STORES {
            caught((record + 96) as usize, 4, 1, [0; 2]);
        }
        assert!(!catching(record as usize), "a block past its share opens as any other");
        let_go_caught(100 + CATCH_FRAMES);
        assert_eq!(own_writer(record), None);
        assert_eq!(CAUGHT_NOW.load(Relaxed), 0);
        arm_now(start + 9 * P, 100 + CATCH_EVERY);
        assert!(catching((start + 9 * P) as usize));
        let_go_caught(200);
        LAST_CAUGHT.store(0, Relaxed);
        MARKS.start.store(was_start, Relaxed);
        MARKS.len.store(was_len, Relaxed);
    }

    /// The time cap gives the pages that fit, within the fewest and the page
    /// budget; no cap, or no time known yet, gives the page budget.
    #[test]
    fn the_time_cap_gives_the_pages_that_fit() {
        assert_eq!(pages_for(0.0, 80_000.0, 1024), 1024);
        assert_eq!(pages_for(4e6, 0.0, 1024), 1024);
        assert_eq!(pages_for(4e6, 80_000.0, 1024), 50);
        assert_eq!(pages_for(4e6, 80_000.0, 16), 16);
        assert_eq!(pages_for(1e5, 80_000.0, 1024), FEWEST);
    }

    /// A missed record's writer is named: the title's offset (and what a
    /// bookkeeping store writes), a module and its offset, or the
    /// allocation of memory no module holds.
    #[test]
    fn writers_are_named_by_module_and_offset() {
        let (base, size) = (0x1_4000_0000usize, 0x100_0000usize);
        assert_eq!(writer_name(0, base, size), "not known (no fault on its block)");
        assert_eq!(writer_name(base + 0x1234, base, size), "title+0x1234");
        assert!(writer_name(base + 0x18_849c, base, size).starts_with("title+0x18849c (a list node of the frame allocator's"));
        // An instruction of a system module.
        let ours = windows_sys::Win32::System::LibraryLoader::GetModuleHandleExW as *const () as usize;
        let named = writer_name(ours, base, size);
        assert!(named.to_ascii_lowercase().contains(".dll+0x"), "{named}");
        // Private memory.
        let mem = vec![0u8; 64];
        let named = writer_name(mem.as_ptr() as usize + 8, base, size);
        assert!(named.contains("private memory, allocation 0x"), "{named}");
    }

    #[test]
    fn marks_layout_is_what_the_stores_read() {
        assert_eq!(size_of::<Marks>(), victory_loader_marks_len());
        assert_eq!(std::mem::offset_of!(Marks, start), 0);
        assert_eq!(std::mem::offset_of!(Marks, len), 8);
        assert_eq!(std::mem::offset_of!(Marks, slots), 16);
        assert_eq!(std::mem::offset_of!(Marks, chunks), 24);
    }

    /// `victory_loader::descriptor_sites::MARKS_LEN` (no dependency on the loader).
    fn victory_loader_marks_len() -> usize {
        32
    }

    /// A copy marks the slots it wrote a byte of in the marked heap, and
    /// nothing outside it.
    #[test]
    fn a_copy_marks_the_slots_it_wrote() {
        let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let start = 0x2000_0000u64;
        assert!(adopt_now(start, 1000));
        assert_eq!(mark_range(start + 32 * 10 + 16, 64), 3); // slots 10, 11, 12
        assert_eq!(mark_range(start - 64, 64), 0);
        assert_eq!(mark_range(start - 16, 32), 1); // slot 0
        assert_eq!(mark_range(start + 32 * 999, 4096), 1); // slot 999, the last
        assert_eq!(mark_range(start + 32 * 20, 0), 0);
        assert_eq!(take(start).unwrap(), [(0, 1), (10, 3), (999, 1)]);
        // Our own writes (a read-back's rows, a copy done on the CPU) mark
        // the slots they touch, and are counted.
        let before = OURS[1].load(Relaxed);
        ours_wrote((start + 32 * 40 + 8) as usize, 48);
        ours_wrote((start - 4096) as usize, 64);
        assert_eq!(take(start).unwrap(), [(40, 2)]);
        assert_eq!(OURS[1].load(Relaxed) - before, 2);
        let_go(start);
        assert_eq!(mark_range(start, 32), 0);
    }

    /// Unset, the fallback keeps the port's budget (16 pages, the watch
    /// asked every 8 frames); `all` is every written page.
    #[test]
    fn fallback_keeps_the_ports_budget_unless_told_otherwise() {
        assert_eq!(budget_of(None), 16);
        assert_eq!(budget_of(Some("all")), usize::MAX);
        assert_eq!(budget_of(Some(" 32 ")), 32);
        assert_eq!(budget_of(Some("0")), 0);
        assert_eq!(budget_of(Some("x")), 16);
        assert_eq!(every_of(None), 8);
        assert_eq!(every_of(Some("1")), 1);
        assert_eq!(every_of(Some("0")), 1);
    }

    /// Slots marked as the stores mark them, and by our calls, come out once
    /// each, as runs; outside the heap nothing is marked.
    #[test]
    fn marked_slots_are_taken_once_as_runs() {
        let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let start = 0x1000_0000u64;
        assert!(adopt_now(start, 1000));
        assert!(adopted(start) && !adopted(start + 32));
        let store = |slot: usize| {
            let a = ADOPTED.read().unwrap();
            let a = a.as_ref().unwrap();
            a.slots[slot].store(1, Release);
            a.chunks[slot / CHUNK].store(1, Release);
        };
        store(5);
        mark(start + 6 * 32 + 7);
        mark(start + 300 * 32);
        store(999);
        mark(start - 32);
        mark(start + 1000 * 32);
        assert_eq!(take(start).unwrap(), [(5, 2), (300, 1), (999, 1)]);
        assert_eq!(take(start).unwrap(), []);
        assert!(take(start + 32).is_none());
        let_go(start);
        mark(start + 5 * 32);
        assert!(take(start).is_none());
        assert_eq!(MARKS.len.load(Relaxed), 0);
    }
}
