"""Summarizes Victory session logs for comparing builds (no game needed).

    python -I scripts\\session-summary.py <log> [<log> ...]

Per log, over the gameplay stretch (frame lines between 34 and 300 ms): the
median frame, the submitting thread's work, the card's busy share, the
in-place indirect executions (alone / in runs), renderer patch 2's missed
records, list resets, and the copy and refresh time on the submitting thread.
Medians of each line's values over that stretch.
"""
import re
import statistics
import sys

FRAME = re.compile(r'victory_gpu::host: ([\d.]+) fps, ([\d.]+) ms/frame')
PATTERNS = {
    'submit thread work (ms)': r'submissions prepared by a thread of ours.*?that thread worked ([\d.]+) ms',
    'title waited at presents (ms)': r'submissions prepared by a thread of ours.*?([\d.]+) ms at presents',
    'card busy (%)': r'the card\'s clock per frame: .*?the card about ([\d.]+)% busy',
    'submit thread waited for card (ms)': r'the submitting thread stood waiting for the card ([\d.]+) ms',
    'in-place indirect / frame': r'in place per frame: ([\d.]+)',
    'clamped alone / frame': r'in place per frame: [\d.]+, of them ([\d.]+) clamped',
    'in runs / frame': r'clamped alone after every shader write before them \(VICTORY_PORT_CONSTANTS_ORDER\), ([\d.]+) in',
    'runs / frame': r'clamped alone after every shader write before them \(VICTORY_PORT_CONSTANTS_ORDER\), [\d.]+ in ([\d.]+) runs',
    'clamp passes / frame (bounded)': r'([\d.]+) indirect commands bounded',
    'title barrier groups / frame': r'waits for every earlier shader write, per frame: ([\d.]+) for the title\'s barrier groups',
    'patch 2 missed records / frame': r'renderer port 2 \(VICTORY_PORT_DESCRIPTORS=1\) per frame: .*?fallback: [\d.]+ pages looked at whole, ([\d.]+) view records no store told of',
    'lists reset (ms)': r'lists reset in ([\d.]+) ms',
    'refresh checks on submit thread (ms)': r'preparing per frame, the submitting thread: .*?refreshes ([\d.]+) in',
    'write watch on submit thread (ms)': r'preparing per frame, the submitting thread: ([\d.]+) ms asking the write watch',
    'list translation, all threads (ms)': r'list calls translated by threads of ours per frame \(VICTORY_THIN\): [\d.]+ in ([\d.]+) ms',
    'CPU user time / frame (ms)': r'the process ran ([\d.]+) ms user',
}


def summarize(path):
    lines = open(path, encoding='utf-8', errors='replace').read().splitlines()
    frames = [(i, float(m.group(2))) for i, l in enumerate(lines) if (m := FRAME.search(l))]
    play = [(i, ms) for i, ms in frames if 34 < ms < 300]
    out = {'gameplay frame lines': len(play)}
    if not play:
        return out
    out['median frame (ms)'] = statistics.median(ms for _, ms in play)
    first, last = play[0][0], play[-1][0] + 200
    stretch = lines[first:last]
    for name, pattern in PATTERNS.items():
        values = [float(m.group(1)) for l in stretch if (m := re.search(pattern, l))]
        if values:
            out[name] = statistics.median(values)
    return out


def main():
    logs = sys.argv[1:]
    if not logs:
        print(__doc__)
        return
    rows = [summarize(p) for p in logs]
    names = []
    for r in rows:
        names += [k for k in r if k not in names]
    width = max(len(n) for n in names)
    print(' ' * width + ''.join(f'  {p.split(chr(92))[-1][-22:]:>22}' for p in logs))
    for n in names:
        cells = ''.join(f'  {r[n]:>22.1f}' if isinstance(r.get(n), float) else f'  {r.get(n, "-")!s:>22}' for r in rows)
        print(f'{n:<{width}}{cells}')


if __name__ == '__main__':
    main()
