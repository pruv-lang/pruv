"""LMAP-O / LMAP-ADN runner: generated cases (fixed + boundaries + random) judged by Node on the Lair sources at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of the two .pruv files; a structure check
against the hand; a small perf cell (M/L, time and memory) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
OUT_LLVM = 'impl Text for clk::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
RUNTIME, BAR = 'src/terminal/runtime.ts', 'src/capture/record-bar.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
PKGS = {'viewer': (HERE / 'root.pruv', HERE / 'pruv.json'), 'clock': (HERE / 'clock/root.pruv', HERE / 'clock/pruv.json')}

# The judged line ranges of the two files, by number and SHA-256 of the lines joined by '\n'.
RANGES = [
    (RUNTIME, [(57, 57, '71af66675e018b6790accf053524399b18ecc83b465f1cd21ae592f6c72fa870'),
               (58, 58, '044981ca0f4e8b65c41a53a2ce9aef3e49b2e8878dae4cd22dd5dc13d6eadb47'),
               (64, 64, 'a594c890c46b725e2d025dfccb2fd45bfab09481767686de62743b1da350ebc2'),
               (301, 301, '9082fee6a3dfcbc9cfd2b8336eae0ae5a9632c0ad8ab4460cfba8d3b89ba184b'),
               (304, 304, 'ed2c6bb2c1cb0fc33ab7fceca897c9034a4f090adbb1698c04fb215f993236d5'),
               (307, 307, '78e0c6a858b600f56cf14e77ce543191870f92288b6aea06ba8ba74be192144a'),
               (310, 310, '77d456d14ec7f09a9342395cdbadcea1e51ece48db6831e927f8b26074d70cfe'),
               (464, 468, 'a32a848cca0c30e593d6ea80d37870c21b82e13840bca4694a185c25e46bc5bb')]),
    (BAR, [(54, 57, '89b63adc90c8ac20bfbb7783632075404d8c55dfc73817614b7c7e7eb854080d')]),
]
# spec.ts = the loaded text with JS-syntax regex edits, each with its expected hit count: KD-1 (`format` divides exact
# BigInt seconds).
SPEC_EDITS = [
    (r'Math\.floor\((\w+) / 1000\)', lambda m: f'(BigInt(Math.floor({m.group(1)})) / 1000n)', 1),
    (r'Math\.floor\((\w+) / 60\)', lambda m: f'({m.group(1)} / 60n)', 1),
    (r'% 60\b', lambda m: '% 60n', 1),
]


# ---------------------------------------------------------------- cases
def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """viewer.ts: the judged ranges (asserted by number and hash) and one export; spec.ts: SPEC_EDITS applied."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, wanted in RANGES:
        lines = source_text(f).split('\n')
        for a, b, h in wanted:
            w = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {len(parts)} ranges of {LAIR_COMMIT} match (number, hash)')
    parts.append('export { capOf, owed, holds, behind, better, format };')
    text = '\n'.join(parts) + '\n'
    (dst / 'viewer.ts').write_text(text)
    spec = text
    for pat, new, hits in SPEC_EDITS:
        spec, n = re.subn(pat, new, spec)
        assert n == hits, (pat, n)
    (dst / 'spec.ts').write_text(spec)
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
    fixed = fixed_cases()
    return cases + fixed, len(fixed)


def fixed_cases():
    """The boundaries random generation rarely hits; `bad` rows are outside the domain and decided by the harness."""
    out = []

    def V(kind=0, vis=1, shown=1, sync=0, held=0, unacked=0, snap=0, li=T0, at=T0):
        return [kind, vis, shown, sync, held, unacked, snap, li, at]

    out.append({'p': 'V', 'f': V(unacked=5000, snap=5000)})
    for snap in (0, 7):
        for owed in (K, K + 1):
            out.append({'p': 'V', 'f': V(unacked=owed + snap, snap=snap)})
    for held in (K, K + 1):
        out.append({'p': 'V', 'f': V(sync=1, held=held)})
    for kind in range(3):
        for vis in (0, 1):
            for shown in (0, 1):
                out.append({'p': 'V', 'f': V(kind=kind, vis=vis, shown=shown)})
    for a, b in (((0, T0, T0), (0, T0, T0)),                 # full tie
                 ((1, T0, T0), (1, T0, T0)),
                 ((1, T0, T0), (0, T0, T0 + 1)),             # equal input, visible decides
                 ((0, T0, T0 + 1), (1, T0, T0)),
                 ((1, T0, T0 + 1), (1, T0, T0)),             # equal input and visible, attach decides
                 ((1, T0, T0), (1, T0, T0 + 1)),
                 ((0, T0 + 1, T0), (1, T0, T0)),             # equal attach, input decides
                 ((1, T0, T0), (0, T0 + 1, T0))):
        out.append({'p': 'B', 'f': V(vis=a[0], li=a[1], at=a[2]) + V(vis=b[0], li=b[1], at=b[2])})
    for ms in (0, 999, 1000, 59999, 60000, 3599999, 2 ** 43, 2 ** 53 - 1):
        out.append({'p': 'F', 'ms': ms})
    over = 2 ** 53 + 2
    bad = [V(held=-1), V(unacked=-1), V(snap=-1), V(unacked=5, snap=6), V(li=-1), V(at=-1), V(held=over),
           V(unacked=over), V(li=over), V(at=over), V(kind=3), V(held=1.5), V(li=0.5)]
    for f in bad:
        out.append({'p': 'V', 'f': f, 'bad': True})
        out.append({'p': 'B', 'f': V() + f, 'bad': True})
        out.append({'p': 'B', 'f': f + V(), 'bad': True})
    for ms in (-1, -1000, 1.5, over):
        out.append({'p': 'F', 'ms': ms, 'bad': True})
    return out


def harness_line(cs):
    if cs['p'] in 'VB':
        return cs['p'] + ' ' + ' '.join(str(x) for x in cs['f'])
    return f"F {cs['ms'] if cs.get('bad') else math.floor(cs['ms'])}"


def compile_pkg(name, backend, out):
    src, manifest = PKGS[name]
    return g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])


def build(backend, tag, srcs=None):
    """srcs: optional {pkg: (root, manifest)} override (mutants). Returns (exe, err)."""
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
    extra = []
    for name, b in built.items():
        if b['rc']:
            return None, b['errors'] or b['stderr']
        if b['ll']:
            objs, err = g.build_llvm_objects(b['ll'], name, str(out / name))
            if err:
                raise RuntimeError(err)
            if extra:
                # two llvm packages in one binary (SPEC, LLVM symbol prefix): the first brings the runtime object and
                # the pruv_host_* hooks, the second links only its own object
                rt = f'link-arg={out / name / f"{name}_rt.o"}'
                objs = [x for o in zip(objs[::2], objs[1::2]) if o[1] not in extra and o[1] != rt for x in o]
                extra += ['--cfg', f'pruv_shared_host="{name}"']
            extra += objs
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['viewer']['rs'])
                       .replace('@CLOCK@', built['clock']['rs'])
                       .replace('@HAND@', str(HERE / 'hand/viewer.rs')).replace('@HANDCLOCK@', str(HERE / 'hand/clock.rs'))
                       .replace('@OUTIMPL@', OUT_LLVM if built['clock']['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases, n_fixed = gen_cases()
    print(f'{len(cases)} cases, {n_fixed} of them fixed ({sum(1 for cs in cases if cs.get("bad"))} outside the domain)')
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
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs.get('ms'))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kd[:6]}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of a .pruv)
MUTANTS = [
    ('viewer', 'cap_swap', '  if viewer.kind == Kind::Window { return WINDOW_CAP; } else { return REMOTE_CAP; }',
     '  if viewer.kind == Kind::Window { return REMOTE_CAP; } else { return WINDOW_CAP; }'),
    ('viewer', 'cap_desktop_window', '  if viewer.kind == Kind::Window { return WINDOW_CAP; } else { return REMOTE_CAP; }',
     '  if viewer.kind != Kind::Phone { return WINDOW_CAP; } else { return REMOTE_CAP; }'),
    ('viewer', 'owed_nosnap', '  return viewer.unacked - viewer.snapshot;', '  return viewer.unacked;'),
    ('viewer', 'holds_noshown', '  return viewer.kind == Kind::Window && viewer.visible && viewer.shown;',
     '  return viewer.kind == Kind::Window && viewer.visible;'),
    ('viewer', 'behind_held_ge', 'return viewer.held_size > WINDOW_HOLD_RESUME;', 'return viewer.held_size >= WINDOW_HOLD_RESUME;'),
    ('viewer', 'behind_owed_ge', 'return owed(viewer) > WINDOW_HOLD_RESUME;', 'return owed(viewer) >= WINDOW_HOLD_RESUME;'),
    ('viewer', 'behind_nosync', '  if viewer.syncing { return viewer.held_size > WINDOW_HOLD_RESUME; }',
     '  if false { return viewer.held_size > WINDOW_HOLD_RESUME; }'),
    ('viewer', 'better_tie_true', '  return a.attached_at > b.attached_at;', '  return a.attached_at >= b.attached_at;'),
    ('viewer', 'better_attach_less', '  return a.attached_at > b.attached_at;', '  return a.attached_at < b.attached_at;'),
    ('viewer', 'better_skip_visible', '  if a.visible != b.visible {\n    return a.visible;\n  }\n', ''),
    ('viewer', 'better_input_less', '    return a.last_input > b.last_input;', '    return a.last_input < b.last_input;'),
    ('clock', 'format_nopad', '  s = string_push_int_pad(move s, i64(seconds % 60), 2);', '  s = string_push_int(move s, i64(seconds % 60));'),
    ('clock', 'format_round', '  let seconds: u64 = ms / 1000;', '  let seconds: u64 = ms / 1000 + ms % 1000 / 500;'),
    ('clock', 'format_hours', '  s = string_push_uint(move s, usize(seconds / 60));', '  s = string_push_uint(move s, usize(seconds / 60 % 60));'),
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
        exe, err = build('rust', f'mut_{name}', {pkg: (d / 'root.pruv', d / 'pruv.json')})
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


# ---------------------------------------------------------------- structure
def check_structure():
    """each root against its hand file: the same fns and the same types (with their member names) in file order, and
    per fn the same count of loops and string pushes (`write!` counts as one)."""
    diffs, n_fns, n_types = 0, 0, 0
    for name, (src, _) in PKGS.items():
        hand = re.sub(r'//[^\n]*', '', (HERE / f'hand/{name}.rs').read_text())
        root = re.sub(r'(?m)^\s*//[^\n]*', '', src.read_text())

        def fns(text):
            return re.findall(r'^(?:pub )?fn (\w+)', text, re.M)

        def types(text):
            out = []
            for kind, tname, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', text, re.M | re.S):
                members = [re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip()]
                out.append((kind, tname, tuple(members)))
            return out

        def body(text, fn):
            m = re.search(rf'^(?:pub )?fn {fn}\b', text, re.M)
            return text[m.start():text.index('\n}', m.start())]

        hf, rf = fns(hand), fns(root)
        ht, rt = types(hand), types(root)
        n_fns, n_types = n_fns + len(hf), n_types + len(ht)
        if hf != rf:
            diffs += 1
            print(f'{name} fns differ: hand {hf}\n  root {rf}')
        if ht != rt:
            diffs += 1
            print(f'{name} types differ: hand {ht}\n  root {rt}')
        for fn in hf:
            if fn not in rf:
                continue
            h = tuple(len(re.findall(p, body(hand, fn))) for p in (r'\bwhile ', r'\.push\(|\bwrite!'))
            r = tuple(len(re.findall(p, body(root, fn))) for p in (r'\bwhile ', r'string_push'))
            if h != r:
                diffs += 1
                print(f'  {fn}: hand loops/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({n_fns} fns, {n_types} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (int(kv[0][1]), kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'structure'):
    failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
