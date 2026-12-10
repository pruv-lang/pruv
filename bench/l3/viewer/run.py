"""LMAP-O runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (the clock cell waits on rs/llvm: LG-25); mutants of the two .pruv files; a small
perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
RUNTIME, BAR = 'src/terminal/runtime.ts', 'src/capture/record-bar.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
PKGS = {'viewer': (HERE / 'root.pruv', HERE / 'pruv.json'), 'clock': (HERE / 'clock/root.pruv', HERE / 'clock/pruv.json')}
LG25 = 'integer text (P17)'

# The exact source lines judged (asserted once each), in order.
RUNTIME_LINES = [
    'const WINDOW_CAP = 1024 * 1024;',
    'const REMOTE_CAP = 256 * 1024;',
    'const WINDOW_HOLD_RESUME = 256 * 1024;',
    "const capOf = (viewer: Viewer) => viewer.kind === 'window' ? WINDOW_CAP : REMOTE_CAP;",
    'const owed = (viewer: Viewer) => viewer.unacked - viewer.snapshot;',
    "const holds = (viewer: Viewer) => viewer.kind === 'window' && viewer.visible && viewer.conn.shown;",
    'const behind = (viewer: Viewer) => viewer.syncing ? viewer.heldSize > WINDOW_HOLD_RESUME : owed(viewer) > WINDOW_HOLD_RESUME;',
    'function better(a: Viewer, b: Viewer): boolean {\n'
    '  if (a.lastInput !== b.lastInput) return a.lastInput > b.lastInput;\n'
    '  if (a.visible !== b.visible) return a.visible;\n'
    '  return a.attachedAt > b.attachedAt;\n'
    '}',
]
BAR_LINES = [
    'const format = (ms: number): string => {\n'
    '  const seconds = Math.floor(ms / 1000);\n'
    "  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;\n"
    '};',
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """viewer.ts: the judged lines of the two files as of LAIR_COMMIT (git show, or --lair-copy) and one export."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    out = []
    for f, wanted in ((RUNTIME, RUNTIME_LINES), (BAR, BAR_LINES)):
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:40], hits)
            out.append(w)
    out.append('export { capOf, owed, holds, behind, better, format };')
    (dst / 'viewer.ts').write_text('\n'.join(out) + '\n')
    return dst


K = 262144
NEAR = [0, 1, K - 1, K, K + 1, 2 * K, 1048575, 1048576, 1048577]
T0 = 1_764_000_000_000


def vf(r):
    """One viewer, weighted towards the 256 KiB boundary and equal times."""
    unacked = r.choice(NEAR) if r.random() < 0.5 else r.randint(0, 2_000_000)
    if r.random() < 0.3:
        snapshot = 0
    elif r.random() < 0.5:
        snapshot = max(0, unacked - r.choice([K - 1, K, K + 1]))
    else:
        snapshot = r.randint(0, unacked)
    held = r.choice(NEAR) if r.random() < 0.6 else r.randint(0, 2_000_000)
    li = 0 if r.random() < 0.3 else T0 + r.randint(0, 3)
    return [r.randint(0, 2), r.randint(0, 1), r.randint(0, 1), r.randint(0, 1), held, unacked, snapshot, li, T0 + r.randint(0, 3)]


MS = [0, 1, 999, 1000, 1001, 9999, 10000, 59999, 60000, 60999, 61000, 599999, 600000, 3599999, 3600000, 5999999,
      6000000, 59999999, 60000000, 999.5, 59999.99, 60000.0001, 1000.000001, 0.5, 2 ** 31, 2 ** 32 + 999, 2 ** 43,
      2 ** 43 + 999, 2 ** 52 - 1, 2 ** 53 - 1, 2 ** 53, 2 ** 53 - 999, 2 ** 53 - 1001, 4503599627370495.5]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # every kind and flag against the boundary byte counts
    for kind in range(3):
        for vis in (0, 1):
            for shown in (0, 1):
                for sync in (0, 1):
                    for n in NEAR:
                        cases.append({'p': 'V', 'f': [kind, vis, shown, sync, n, n, 0, 0, T0]})
                        cases.append({'p': 'V', 'f': [kind, vis, shown, sync, NEAR[-1 - NEAR.index(n)], n + 5000, 5000, 0, T0]})
    for _ in range(args.random):
        cases.append({'p': 'V', 'f': vf(r)})
    # better: every order of lastInput, visible, attachedAt (incl. the full tie), every kind pair
    for la in (0, 1, 2):
        for vb in [(0, 0), (0, 1), (1, 0), (1, 1)]:
            for at in (0, 1, 2):
                for ka, kb in [(0, 0), (1, 2), (2, 1)]:
                    a = [ka, vb[0], 1, 0, 0, 10, 0, T0 + la, T0 + at]
                    b = [kb, vb[1], 0, 1, K + 1, K + 10, 0, T0 + 1, T0 + 1]
                    cases.append({'p': 'B', 'f': a + b})
    for _ in range(args.random):
        cases.append({'p': 'B', 'f': vf(r) + vf(r)})
    # format
    for ms in MS:
        cases.append({'p': 'F', 'ms': ms})
    for _ in range(args.random):
        k = r.random()
        ms = r.randint(0, 3_600_000) if k < 0.6 else r.randint(0, 2 ** 53) if k < 0.8 else r.uniform(0, 3_600_000)
        cases.append({'p': 'F', 'ms': ms})
    return cases


def harness_line(cs):
    if cs['p'] in 'VB':
        return cs['p'] + ' ' + ' '.join(str(x) for x in cs['f'])
    return f"F {math.floor(cs['ms'])}"


def compile_pkg(name, backend, out):
    src, manifest = PKGS[name]
    return g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])


def build(backend, tag, srcs=None):
    """srcs: optional {pkg: (root, manifest)} override (mutants). Returns (exe, err, clock_waits)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    saved = dict(PKGS)
    if srcs:
        PKGS.update(srcs)
    try:
        built = {}
        for name in PKGS:
            (out / name).mkdir(exist_ok=True)
            built[name] = compile_pkg(name, backend, out / name)
    finally:
        PKGS.clear(); PKGS.update(saved)
    v, k = built['viewer'], built['clock']
    if v['rc']:
        return None, v['errors'] or v['stderr'], False
    waits = False
    if k['rc']:
        errs = k['errors']
        if backend == 'llvm' and errs and errs[0].get('code') == 'unsupported_type' and LG25 in errs[0].get('message', ''):
            waits = True                                          # LG-25: the clock cell waits on rs/llvm
        else:
            return None, errs or k['stderr'], False
    extra = []
    if v['ll']:
        extra, err = g.build_llvm_objects(v['ll'], 'viewer', str(out / 'viewer'))
        if err:
            raise RuntimeError(err)
    clock = out / 'clock_wait.rs'
    if waits:
        clock.write_text('pub fn format_test(_ms: i64) -> String { String::from("wait") }\n')
    else:
        clock = Path(k['rs'])
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', v['rs']).replace('@CLOCK@', str(clock))
                       .replace('@HAND@', str(HERE / 'hand/viewer.rs')).replace('@HANDCLOCK@', str(HERE / 'hand/clock.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None, waits


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs.get('ms'))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and res[lane] == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, _ = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kd[:6]}; clock cells waiting (LG-25): {waits}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of a .pruv)
MUTANTS = [
    ('viewer', 'cap_swap', '  if viewer.kind == Kind::Window { return WINDOW_CAP; } else { return REMOTE_CAP; }',
     '  if viewer.kind == Kind::Window { return REMOTE_CAP; } else { return WINDOW_CAP; }'),
    ('viewer', 'owed_nosnap', '  return viewer.unacked - viewer.snapshot;', '  return viewer.unacked;'),
    ('viewer', 'holds_noshown', '  return viewer.kind == Kind::Window && viewer.visible && viewer.shown;',
     '  return viewer.kind == Kind::Window && viewer.visible;'),
    ('viewer', 'behind_held_ge', 'return viewer.held_size > WINDOW_HOLD_RESUME;', 'return viewer.held_size >= WINDOW_HOLD_RESUME;'),
    ('viewer', 'behind_owed_ge', 'return owed(viewer) > WINDOW_HOLD_RESUME;', 'return owed(viewer) >= WINDOW_HOLD_RESUME;'),
    ('viewer', 'behind_nosync', '  if viewer.syncing { return viewer.held_size > WINDOW_HOLD_RESUME; }',
     '  if false { return viewer.held_size > WINDOW_HOLD_RESUME; }'),
    ('viewer', 'better_tie_true', '  return a.attached_at > b.attached_at;', '  return a.attached_at >= b.attached_at;'),
    ('viewer', 'better_skip_visible', '  if a.visible != b.visible {\n    return a.visible;\n  }\n', ''),
    ('viewer', 'better_input_less', '    return a.last_input > b.last_input;', '    return a.last_input < b.last_input;'),
    ('clock', 'format_nopad', '  s = string_push_int_pad(move s, seconds % 60, 2);', '  s = string_push_int(move s, seconds % 60);'),
    ('clock', 'format_round', '  let seconds: i64 = ms / 1000;', '  let seconds: i64 = (ms + 500) / 1000;'),
    ('clock', 'format_hours', '  s = string_push_int(move s, seconds / 60);', '  s = string_push_int(move s, seconds / 60 % 60);'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    for pkg, name, old, new in MUTANTS:
        src_path, manifest = PKGS[pkg]
        src = src_path.read_text()
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'pruv.json').write_text(manifest.read_text())
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err, _ = build('rust', f'mut_{name}', {pkg: (d / 'root.pruv', d / 'pruv.json')})
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err, waits = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n] + ([] if waits else ['clock']), capture_output=True,
                               text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('; format: wait (LG-25)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
