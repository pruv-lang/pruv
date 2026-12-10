"""LMAP-F runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared bit-exactly on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only verify|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]

The verified build is reported first (`verify`): the f64 obligations the prover cannot close are gap LMAPF-G3 (NOTES).
Cases, mutants and perf run the same source built with --no-verify, whose entry `requires` stay as run-time checks.
On rs/llvm the @LLVM_LEFT blocks (zoom_layout: Option<f64> parameter; step_zoom: enum parameter next to
f64; selection_crop: Option result next to f64 parameters; LG-26)
are cut out and their cases run on the hand lane only."""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/desktop/browser/zoom.ts', 'src/capture/overlay.ts', 'src/backend/system-resources/sample.ts',
              'src/shared/board-video.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['verify', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the four Lair files at 657ef63e (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
LLVM_LEFT = re.compile(r'// @LLVM_LEFT_BEGIN.*?// @LLVM_LEFT_END\n', re.S)
SOL = {
    'rust': {
        '@ZOOM_SOL@': 'let z = sol::zoom_layout(w, h, t, u); format!("{} {} {} {} {}", b(z.view_width), z.offset, b(z.factor), z.css_width, z.css_height)',
        '@STEP_SOL@': 'let s = match step { "in" => sol::ZoomStep::In, "out" => sol::ZoomStep::Out, _ => sol::ZoomStep::Reset }; b(sol::step_zoom(cur, s))',
        '@STEP_PERF@': '(sol::step_zoom(z, sol::ZoomStep::In) * 100.0) as u64 + (sol::step_zoom(z, sol::ZoomStep::Out) * 100.0) as u64',
        '@SELECT_SOL@': 'let s = sol::selection_size(fw, fh, vw, vh, ax, ay, cx, cy); let c = sol::selection_crop(fw, fh, vw, vh, ax, ay, cx, cy); '
                        'select_line((s.w, s.h), c.map(|c| (c.x, c.y, c.w, c.h)), c.map(|c| { let r = sol::record_region(fw, fh, c); [r.x, r.y, r.w, r.h] }))',
        '@SELECT_PERF@': 'sol::selection_crop(black_box(3840), 2160, 1440, 810, d[0], d[1], d[2], d[3]).map_or(0, |c| (c.x + c.w) as u64)',
    },
    'llvm': {'@ZOOM_SOL@': '"skip".to_string()', '@STEP_SOL@': '"skip".to_string()', '@STEP_PERF@': 'u64::MAX',
             '@SELECT_SOL@': '"skip".to_string()', '@SELECT_PERF@': 'u64::MAX'},
}


def bits(x):
    return struct.pack('>d', x).hex()


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy)
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


STEPS = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0]


def near(x):
    """x and its neighbours: one ulp each side and the SAME (0.001) edges."""
    up = struct.unpack('>d', struct.pack('>Q', struct.unpack('>Q', struct.pack('>d', x))[0] + 1))[0] if x >= 0 else x
    dn = struct.unpack('>d', struct.pack('>Q', struct.unpack('>Q', struct.pack('>d', x))[0] - 1))[0] if x > 0 else x
    return [x, up, dn, x + 0.001, x - 0.001, x + 0.0005, x - 0.0005]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # zoom layout: no target, 0 target, equal, narrower (odd and fractional gaps), wider; factor clamps at both ends
    widths = [0.0, 1.0, 3.0, 800.0, 1280.0, 1281.0, 1366.5, 1920.0, 1000000.0]
    for wd in widths:
        for t in [None, 0.0, wd, wd - 1.0, wd / 3, wd + 1.0, wd * 2, 375.0, 1e6, 0.5]:
            if t is not None and not (0.0 <= t <= 1e6):
                continue
            for u in [0.0, 0.1, 0.25, 0.33, 1.0, 1.1, 2.5, 5.0, 5.000001, 7.0, 1e6]:
                cases.append({'p': 'Z', 'width': wd, 'height': r.choice([0.0, 1.0, 720.0, 1001.0, 1e6]), 'target': t, 'user': u})
    # Math.round halves: css width/height of exactly .5 (factor 0.25 or 1 divides evenly)
    for wd in [0.5, 1.5, 2.5, 1001.5, 0.125, 0.375, 1000.125]:
        for u in [1.0, 4.0, 0.25, 0.5]:
            cases.append({'p': 'Z', 'width': wd, 'height': wd, 'target': None, 'user': u})
    for _ in range(args.random // 2):
        wd = r.choice([r.uniform(0, 4000), float(r.randint(0, 4000)), r.uniform(0, 1e6)])
        t = r.choice([None, 0.0, wd, r.uniform(0, 4000), float(r.randint(1, 4000)), r.uniform(0, 1e6)])
        u = r.choice([r.uniform(0, 6), r.choice(STEPS), r.uniform(0, 0.3), r.uniform(4.5, 1e3)])
        cases.append({'p': 'Z', 'width': wd, 'height': r.uniform(0, 1e6), 'target': t, 'user': u})
    # step zoom: every step and its neighbours, outside the table, all three steps
    cur = [0.0, 0.1, 6.0, 100.0, 1e6] + [v for s in STEPS for v in near(s)]
    for x in cur:
        for st in ['in', 'out', 'reset']:
            cases.append({'p': 'S', 'current': x, 'step': st})
    for _ in range(args.random // 4):
        cases.append({'p': 'S', 'current': r.uniform(0, 6), 'step': r.choice(['in', 'out', 'reset'])})
    # same zoom: around the 0.001 edge
    for a in [0.0, 1.0, 1.25, 0.33, 5.0]:
        for d in [0.0, 0.001, -0.001, 0.0009999999999999, 0.0010000000000001, 0.002, 1e-17]:
            cases.append({'p': 'E', 'a': a, 'b': a + d})
    for _ in range(args.random // 4):
        a = r.uniform(0, 6)
        cases.append({'p': 'E', 'a': a, 'b': a + r.uniform(-0.002, 0.002)})
    # select window: pointer outside the window, below and at the 4 px minimum, frame edges, 0/1 px windows, halves
    frames = [(1, 1), (2, 3), (1920, 1080), (3840, 2160), (2880, 1800), (1000000, 1000000)]
    views = [(0, 0), (1, 1), (3, 5), (4, 4), (1440, 900), (1920, 1080), (1280, 800)]
    pts = [-100.0, -0.5, 0.0, 0.5, 3.5, 3.9999999999999996, 4.0, 4.5, 10.25, 719.5, 899.5, 900.0, 1439.5, 1440.0, 5000.0]
    for fw, fh in frames:
        for vw, vh in views:
            for _ in range(12):
                cases.append({'p': 'P', 'fw': fw, 'fh': fh, 'vw': vw, 'vh': vh, 'ax': r.choice(pts), 'ay': r.choice(pts),
                              'cx': r.choice(pts), 'cy': r.choice(pts)})
    for _ in range(args.random):
        fw, fh = r.choice(frames + [(r.randint(1, 5000), r.randint(1, 5000))])
        vw, vh = r.choice(views + [(r.randint(0, 3000), r.randint(0, 3000))])
        pt = lambda: r.choice([r.uniform(-50, vw + 50), float(r.randint(-5, vw + 5)), r.randint(0, 2 * max(vw, 1)) / 2])
        cases.append({'p': 'P', 'fw': fw, 'fh': fh, 'vw': vw, 'vh': vh, 'ax': pt(), 'ay': pt(), 'cx': pt(), 'cy': pt()})
    # grab: 0 and 1 edges, half-pixel products, regions past the right/bottom edge
    for fw, fh in frames:
        for reg in [(0, 0, 1, 1), (0, 0, 0, 0), (1, 1, 1, 1), (0.5, 0.5, 0.5, 0.5), (0.25, 0.75, 0.75, 0.5),
                    (0.999, 0.999, 0.001, 0.001), (0.0001, 0.0001, 0.0001, 0.0001), (1 / 3, 2 / 3, 1 / 3, 1 / 3)]:
            cases.append({'p': 'G', 'fw': fw, 'fh': fh, 'crop': dict(zip('xywh', map(float, reg)))})
    for _ in range(args.random // 2):
        fw, fh = r.choice(frames + [(r.randint(1, 5000), r.randint(1, 5000))])
        reg = [r.choice([r.random(), r.randint(0, 2 * fw) / (2 * fw), r.randint(0, 8) / 8]) for _ in range(4)]
        cases.append({'p': 'G', 'fw': fw, 'fh': fh, 'crop': dict(zip('xywh', reg))})

    # cpu: first sample, equal and smaller totals, idle growing faster than total (0), no idle (100), x.x5 roundings
    def cores(n, scale, ints=True):
        mk = (lambda: float(r.randint(0, scale))) if ints else (lambda: r.uniform(0, scale))
        return [{'times': {k: mk() for k in ['user', 'nice', 'sys', 'idle', 'irq']}} for _ in range(n)]

    def grow(cs, add_idle, add_busy, add_irq=0):
        out = []
        for core in cs:
            t = dict(core['times'])
            t['idle'] += add_idle
            t['user'] += add_busy
            t['irq'] += add_irq
            out.append({'times': t})
        return out
    for n in [1, 2, 8]:
        base = cores(n, 10 ** 6)
        for ai, ab in [(0, 0), (0, 10), (10, 0), (5, 5), (1, 999), (999, 1), (3, 997), (5, 995), (7, 3), (1, 1999),
                       (1, 3), (-10, 30), (10, -5), (1e9, 1), (0.5, 0.5)]:
            for seen in (True, False):
                cases.append({'p': 'C', 'seen': seen, 'before': base, 'now': grow(base, ai, ab)})
            cases.append({'p': 'C', 'seen': True, 'before': base, 'now': grow(base, ai, ab, 7)})
    for _ in range(args.random // 4):
        n = r.choice([1, 2, 4, 12])
        base = cores(n, r.choice([10 ** 4, 10 ** 9]), ints=r.random() < 0.6)
        now = grow(base, r.choice([r.randint(0, 2000), r.uniform(0, 2000)]), r.choice([r.randint(-5, 2000), r.uniform(0, 2000)]),
                   r.choice([0, 0, r.randint(0, 300), r.uniform(0, 300)]))
        cases.append({'p': 'C', 'seen': r.random() < 0.9, 'before': base, 'now': now})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'Z':
        t = cs['target']
        return f"Z {bits(cs['width'])} {bits(cs['height'])} {0 if t is None else 1} {bits(t or 0.0)} {bits(cs['user'])}"
    if p == 'S':
        return f"S {bits(cs['current'])} {cs['step']}"
    if p == 'E':
        return f"E {bits(cs['a'])} {bits(cs['b'])}"
    if p == 'P':
        return f"P {cs['fw']} {cs['fh']} {cs['vw']} {cs['vh']} " + ' '.join(bits(cs[k]) for k in ['ax', 'ay', 'cx', 'cy'])
    if p == 'G':
        return f"G {cs['fw']} {cs['fh']} " + ' '.join(bits(cs['crop'][k]) for k in 'xywh')
    vals = [bits(core['times'][k]) for side in ('before', 'now') for core in cs[side]
            for k in ['user', 'nice', 'sys', 'idle', 'irq']]
    return f"C {int(cs['seen'])} {len(cs['now'])} " + ' '.join(vals)


# Known differences (README.md): none so far. A case listed here would be judged by spec_judge instead of the TS output.
KNOWN = {}


def known(cs):
    return None


def build(backend, src, tag, verify=False):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    text = src.read_text()
    if backend == 'llvm':
        text = LLVM_LEFT.sub('', text)
    cut = out / 'root.pruv'
    cut.write_text(text)
    (out / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    flags = ['--manifest', str(out / 'pruv.json')] + ([] if verify else ['--no-verify'])
    built = g.compile_pruv('rs', str(cut), str(out), backend, flags)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    if verify:
        return True, None
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'geometry', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    text = (HERE / 'harness.rs').read_text().replace('@SOL@', built['rs']).replace('@HAND@', str(HERE / 'hand' / 'geometry.rs'))
    for k, v in SOL[backend].items():
        text = text.replace(k, v)
    harness.write_text(text)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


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
    diffs, kd, skipped = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        why = known(cs)
        want = e
        if why:
            want = KNOWN[why][1](cs)
            if e != want:
                kd[why] = kd.get(why, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and s == 'skip':
                skipped += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, skipped), None


def run_verify():
    """The verified build: list the obligations left (gap LMAPF-G3) per function; zoom_layout only on rs/rust."""
    for _, backend in c.PAIRS:
        ok, err = build(backend, HERE / 'root.pruv', f'verify_{backend}', verify=True)
        if ok:
            print(f'rs/{backend}: verified'); continue
        if not isinstance(err, list):
            print(f'rs/{backend}: compile failed: {err}'); continue
        by = {}
        for e in err:
            m = re.search(r'in crate::(\w+)', e.get('message', ''))
            key = (e.get('code'), m.group(1) if m else '?')
            by[key] = by.get(key, 0) + 1
        print(f'rs/{backend}: {len(err)} obligations not proved: ' + ', '.join(f'{f} {code} x{n}' for (code, f), n in sorted(by.items(), key=lambda kv: kv[0][1])))
        (WORK / f'verify_{backend}.json').write_text(json.dumps(err, indent=1))


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, skipped = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; Pruv cases left (LG-26): '
              f'{skipped}; known differences judged by spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('round_gt_half', 'if f64_fract(x) >= 0.5 {', 'if f64_fract(x) > 0.5 {'),
    ('zoom_target_eq', 'Some(t) if t != 0.0 && t != width => {', 'Some(t) if t != 0.0 => {'),
    ('zoom_max_4', 'f64_min(5.0, f64_max(0.25, place * user))', 'f64_min(4.0, f64_max(0.25, place * user))'),
    ('step_in_ge', 'if value > current + 0.001 {', 'if value >= current + 0.001 {'),
    ('step_out_no_same', 'if steps[index] < current - 0.001 {', 'if steps[index] < current {'),
    ('same_lt', 'return f64_abs(a - b) <= 0.001;', 'return f64_abs(a - b) < 0.001;'),
    ('select_min_le', 'if r.w < 4.0 || r.h < 4.0 {', 'if r.w <= 4.0 || r.h <= 4.0 {'),
    ('select_frame_edge', 'let x: i64 = min_i(frame_w - 1, max_i(0, round_half_up(r.x * scale_x)));',
     'let x: i64 = min_i(frame_w, max_i(0, round_half_up(r.x * scale_x)));'),
    ('scale_view_0', 'return f64(frame) / f64(max_i(view, 1));', 'return f64(frame) / f64(max_i(view, 2));'),
    ('grab_w_floor1', 'let w: i64 = max_i(1, min_i(frame_w - x, round_half_up(region.w * f64(frame_w))));',
     'let w: i64 = max_i(0, min_i(frame_w - x, round_half_up(region.w * f64(frame_w))));'),
    ('cpu_known_lt', 'return seen && !(now.total <= before.total);', 'return seen && !(now.total < before.total);'),
    ('cpu_no_irq', 'total = total + (user[i] + nice[i] + sys[i] + idle[i] + irq[i]);',
     'total = total + (user[i] + nice[i] + sys[i] + idle[i]);'),
    ('cpu_no_floor0', 'let kept: f64 = f64_min(100.0, f64_max(0.0, busy));', 'let kept: f64 = f64_min(100.0, busy);'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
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
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK DIFFERS'}")


failed = False
if args.only in (None, 'verify'):
    run_verify()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
