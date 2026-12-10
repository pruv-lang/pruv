"""LMAP-ACW runner: generated cases (boundaries + random + fixed) judged by Node on the Lair source at dc75b4738, hand
Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check (fns and types); a perf smoke
(M/L, time, allocations, peak heap, max RSS) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/shared/role-policy.ts'
CORE = 'src/logic/role-policy-core.ts'
CONTRACTS = 'src/shared/contracts.ts'
sys.path.insert(0, str(HERE.parents[2] / 'tests'))
import llvm_lto  # noqa: E402
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='50,5000', help='perf model counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC}, {CORE} and {CONTRACTS} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/rolepick.rs'

# The judged lines at LAIR_COMMIT, loaded in this order into one file (the second range uses names of the first, so no
# import is needed): (path, first line, last line, sha256 of the lines joined by '\n').
RANGES = [
    (SRC, 8, 178, 'b51b68a5d0f6d52d45fa8c3de4128132759a70fb04eec6f941056f4d93bc6de8'),
    (CORE, 11, 145, '47fe50b15070de0a53a6922ba5d099e7bbe625b7e5dba203b1a4c38c9f4081e2'),
    (CONTRACTS, 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
]
# spec.ts: the port's rule. KD-2: `toLowerCase()` is ASCII A..Z.
SPEC_PRELUDE = "const L = (s: string) => s.replace(/[A-Z]/g, c => String.fromCharCode(c.charCodeAt(0) + 32));\n"


def git_show(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for path, a, b, h in RANGES:
        w = '\n'.join(git_show(path).split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (path, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    s = '\n'.join(parts) + '\n'
    (dst / 'rolepick.ts').write_text(s)
    t = re.sub(r'([\w.]+)\.toLowerCase\(\)', lambda m: f'L({m.group(1)})', s)
    assert s.count('.toLowerCase()') == 2 and '.toLowerCase()' not in t, 'every KD-2 site is edited'
    (dst / 'spec.ts').write_text(SPEC_PRELUDE + t)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


# tier names: every pattern, case mixes, near misses, KD-2 (Kelvin sign U+212A lowercases to k; Turkish dotted I
# U+0130 lowercases to i + U+0307; final sigma), non-ASCII around patterns
TIER_NAMES = ['', 'a', 'claude-haiku-4-5', 'HAIKU', 'Luna', 'gpt-5-mini', 'gemini-flash', 'FAST', 'terra-x', 'small',
              'lite', 'LiTe', 'claude-opus-4', 'OPUS', 'fable', 'Astra', 'ultra', 'max', 'gpt-5', 'sonnet', 'o3',
              'minimax', 'ultralite', 'haik', 'opu', 'fabl', 'ma', 'mAx-mini', 'gpt-5.5-codex-max', 'liter', 'haikú',
              'haiKu', 'haİku', 'MINİ', 'miniİ', 'LİTE', 'li̇te', 'Σmax', 'maΣ',
              'opuς', 'Ämax', 'mäx', 'fÄst', 'ＭＡＸ', 'm a x', 'ma\u0000x', 'faſt', 'flashK',
              'ᴍax', 'claude-fable-5-2', 'claude-opus-5-5', 'claude-sonnet-5-5', 'claude-haiku-5-5', 'grok-4-fast',
              'astral', 'pastra', 'xmaxx', '\U0001f600mini']
EFFORT_LISTS = [None, [], ['low'], ['medium'], ['high'], ['low', 'high'], ['low', 'medium', 'high'], ['minimal', 'low',
                'medium', 'high', 'xhigh'], ['a', 'b'], ['a', 'b', 'c'], ['a', 'b', 'c', 'd'], ['', 'x'], ['x', ''],
                [''], ['LOW', 'Medium', 'HIGH'], ['high', 'low'], ['medium', 'medium'], ['low ', ' high'],
                ['xhigh', 'max', 'ultra'], ['é', 'ü', 'ß']]
WORDS = ['low', 'medium', 'high', 'minimal', 'xhigh', 'max', '', 'LOW', 'é', 'x']


def rand_model(r):
    name = r.choice(TIER_NAMES) if r.random() < 0.6 else ''.join(r.choice('abcxyz-.0123') for _ in range(r.randint(0, 8)))
    if r.random() < 0.3:
        name += r.choice(['', '-2', 'X', 'K'])
    ef = None if r.random() < 0.2 else [r.choice(WORDS) for _ in range(r.randint(0, 5))]
    if ef is not None and r.random() < 0.3:
        ef = r.choice(EFFORT_LISTS) or []
    return {'e': r.randrange(10), 'm': hx(name), 'md': r.randrange(16), 'ef': None if ef is None else [hx(w) for w in ef]}


def rand_models(r, n=None):
    return [rand_model(r) for _ in range(r.randint(0, 7) if n is None else n)]


def model(e, name, md=15, ef=None):
    return {'e': e, 'm': hx(name), 'md': md, 'ef': None if ef is None else [hx(w) for w in ef]}


FIXED_MODELS = [
    [],
    [model(0, 'gpt-5', 15, ['low', 'medium', 'high'])],
    [model(1, 'claude-haiku', 15, ['low', 'high']), model(1, 'claude-sonnet', 15, ['low', 'medium', 'high']),
     model(1, 'claude-opus', 15, ['low', 'medium', 'high', 'max'])],
    [model(0, 'gpt-5-mini', 1, ['minimal', 'low']), model(1, 'claude-haiku', 4), model(0, 'gpt-5', 15, ['']),
     model(1, 'claude-opus', 15, ['high']), model(3, 'grok-max', 15, ['a', 'b', 'c', 'd'])],
    [model(0, 'gpt-5-mini', 15, ['low']), model(0, 'gpt-5-mini-2', 15, ['low']), model(1, 'haiku', 15, ['low'])],
    [model(2, 'opus', 2), model(2, 'max', 2), model(4, 'x', 2)],     # write only, strong + mid on one / two engines
    [model(5, 'small', 0), model(6, 'lite', 8)],                     # no research mode
    [model(7, 'mid-a', 15), model(7, 'mid-b', 15, ['low', 'medium'])],
]


def fixed_cases():
    """inputs the random generator rarely makes (LMAPWXWY-T1)"""
    out = []
    none = [model(0, 'gpt-5', 0, ['low'])]                          # one model with no modes
    absent, empty = [model(0, 'gpt-5', 15, None)], [model(0, 'gpt-5', 15, [])]
    for ms in ([], none, absent, empty):
        out.append({'p': 'S', 'tier': 1, 'l': 1, 'o': 0, 'xe': -1, 'xp': '', 'mode': 0, 'av': -1, 'ms': ms})
        out += [{'p': 'P', 'id': i, 'ms': ms} for i in range(4)]
    for l in (0, 1, 2):
        out += [{'p': 'E', 'l': l, 'ef': None}, {'p': 'E', 'l': l, 'ef': []}]
        # the level word is not in the list, 1 / 2 / 3 words
        out += [{'p': 'E', 'l': l, 'ef': [hx(w) for w in ws]} for ws in (['a'], ['a', 'b'], ['a', 'b', 'c'])]
    L = lambda ts=0, t=(), fs=0, f=0, ss=0, s=0: {'ts': ts, 't': list(t), 'fs': fs, 'f': f, 'ss': ss, 's': s}
    for state in (0, 1, 2):                                          # Inherit / Clear / Set on each of the three
        for base in ([], [5, 6, 7]):
            out.append({'p': 'G', 'b': base, 'ly': [L(ts=state, t=[8, 9])]})
            out.append({'p': 'G', 'b': base, 'ly': [L(fs=state, f=8)]})
            out.append({'p': 'G', 'b': base, 'ly': [L(ss=state, s=9)]})
    out += [{'p': 'G', 'b': b, 'ly': [L(ts=2, t=[])]} for b in ([], [5, 6, 7])]
    out.append({'p': 'G', 'b': [5], 'ly': [L(ts=2, t=[]), L(ss=2, s=9)]})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for role in range(9):
        cases += [{'p': p, 'r': role} for p in 'ROAD']
    cases += [{'p': 'I', 'e': e} for e in range(10)]
    cases += [{'p': 'T', 't': hx(t)} for t in TIER_NAMES]
    for l in (-1, 0, 1, 2):
        cases += [{'p': 'E', 'l': l, 'ef': None if ef is None else [hx(w) for w in ef]} for ef in EFFORT_LISTS]
    for ms in FIXED_MODELS:
        for tier in range(3):
            for l in (-1, 0, 1, 2):
                for o in (0, 1):
                    for mode in range(4):
                        for av in (-1, 0, 1):
                            cases.append({'p': 'S', 'tier': tier, 'l': l, 'o': o, 'xe': -1, 'xp': '', 'mode': mode,
                                          'av': av, 'ms': ms})
        for xe, xp in ((0, 'mini'), (1, 'opus'), (1, 'OPUS'), (0, ''), (3, 'max'), (9, 'x')):
            cases.append({'p': 'S', 'tier': 1, 'l': 1, 'o': 0, 'xe': xe, 'xp': hx(xp), 'mode': 0, 'av': -1, 'ms': ms})
        cases += [{'p': 'P', 'id': i, 'ms': ms} for i in range(4)]
    # mergeRoleSlots boundaries: no layers, only first / second, holes, null, targets replacing then first on top
    L = lambda ts=0, t=(), fs=0, f=0, ss=0, s=0: {'ts': ts, 't': list(t), 'fs': fs, 'f': f, 'ss': ss, 's': s}
    fixed_g = [([], []), ([1, 2, 3], []), ([], [L(ss=2, s=7)]), ([], [L(fs=2, f=7)]), ([5], [L(ss=2, s=7)]),
               ([5, 6, 7], [L(fs=1)]), ([5, 6, 7], [L(ss=1)]), ([5, 6], [L(ts=1)]), ([5, 6], [L(ts=2, t=[])]),
               ([5, 6], [L(ts=2, t=[9]), L(ss=2, s=8)]), ([5], [L(fs=2, f=1), L(ts=1)]), ([5], [L(ts=1), L(fs=2, f=4)]),
               ([], [L(fs=1), L(ss=1)]), ([1, 2, 3, 4], [L(fs=2, f=9, ss=2, s=8)]), ([1], [L(ts=2, t=[1, 2, 3], fs=2, f=9)])]
    cases += [{'p': 'G', 'b': b, 'ly': ly} for b, ly in fixed_g]
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            name = ''.join(r.choice(['h', 'a', 'i', 'k', 'u', 'm', 'x', 'M', 'A', 'X', 'o', 'p', 's', 'f', 'l', 't', 'e',
                                     'K', 'İ', 'é', '-']) for _ in range(r.randint(0, 9)))
            cases.append({'p': 'T', 't': hx(name)})
        elif k < 0.3:
            ef = None if r.random() < 0.1 else [r.choice(WORDS) for _ in range(r.randint(0, 7))]
            cases.append({'p': 'E', 'l': r.randint(-1, 2), 'ef': None if ef is None else [hx(w) for w in ef]})
        elif k < 0.6:
            xe = r.randrange(10) if r.random() < 0.3 else -1
            cases.append({'p': 'S', 'tier': r.randrange(3), 'l': r.randint(-1, 2), 'o': r.randrange(2), 'xe': xe,
                          'xp': hx(r.choice(['', 'mini', 'opus', 'o', 'x', 'MAX', 'max', 'k'])) if xe >= 0 else '',
                          'mode': r.randrange(4), 'av': r.randint(-1, 9), 'ms': rand_models(r)})
        elif k < 0.8:
            cases.append({'p': 'P', 'id': r.randrange(4), 'ms': rand_models(r, r.randint(0, 12))})
        else:
            ly = []
            for _ in range(r.randint(0, 5)):
                ly.append(L(r.choice([0, 0, 1, 2]), [r.randint(1, 9) for _ in range(r.randint(0, 4))],
                            r.choice([0, 0, 1, 2]), r.randint(1, 9), r.choice([0, 0, 1, 2]), r.randint(1, 9)))
            cases.append({'p': 'G', 'b': [r.randint(1, 9) for _ in range(r.randint(0, 4))], 'ly': ly})
    fixed = fixed_cases()
    print(f'cases: {len(cases)} generated + {len(fixed)} fixed')
    return cases + fixed


def efforts_field(ef):
    return '-' if not ef else '/'.join('x' + w for w in ef)


def models_field(ms):
    return '-' if not ms else ','.join(f"{m['e']}:{m['m']}:{m['md']}:{efforts_field(m['ef'])}" for m in ms)


def harness_line(cs):
    p = cs['p']
    if p in 'ROAD':
        return f"{p} {cs['r']}"
    if p == 'I':
        return f"I {cs['e']}"
    if p == 'T':
        return f"T {cs['t'] or '-'}"
    if p == 'E':
        return f"E {cs['l']} {efforts_field(cs['ef'])}"
    if p == 'S':
        return (f"S {cs['tier']} {cs['l']} {cs['o']} {cs['xe']} {cs['xp'] or '-'} {cs['mode']} {cs['av']} "
                f"{models_field(cs['ms'])}")
    if p == 'P':
        return f"P {cs['id']} {models_field(cs['ms'])}"
    base = '-' if not cs['b'] else ','.join(map(str, cs['b']))
    ly = '-' if not cs['ly'] else ';'.join(
        f"{x['ts']}:{'.'.join(map(str, x['t'] if x['ts'] == 2 else []))}:{x['fs']}:{x['f']}:{x['ss']}:{x['s']}"
        for x in cs['ly'])
    return f"G {base} {ly}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, err = llvm_lto.host_objects(g.RUSTC, clang, sol['ll'], HERE.parents[2] / 'pruvc/runtime.c', str(out), 'gen')
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-2 makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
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
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-2 judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:12]:
            print('  DIFF', str(d)[:500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('lower_off', '    return b + 32;\n', '    return b + 31;\n'),
    ('cheap_lite', '"small", "lite"]', '"small", "lyte"]'),
    ('strong_first', '      return ModelTier::Cheap;\n', '      return ModelTier::Strong;\n'),
    ('effort_mid', 'vec_get::<String>(efforts, n / 2)', 'vec_get::<String>(efforts, (n + 1) / 2)'),
    ('effort_high_last', 'vec_get::<String>(efforts, n - 1)', 'vec_get::<String>(efforts, 0)'),
    ('effort_empty_kept', '      if len(e) > 0 {', '      if len(e) >= 0 {'),
    ('other_engine', 'Some(e) => { return m.engine != e; }', 'Some(e) => { return m.engine == e; }'),
    ('mid_fallback_strong', 'if slot.tier == ModelTier::Cheap || slot.tier == ModelTier::Strong {', 'if slot.tier == ModelTier::Cheap {'),
    ('mode_bit', 'if vec_get::<WorkerMode>(m.modes, i) == mode {', 'if vec_get::<WorkerMode>(m.modes, i) != mode {'),
    ('preset_best_verify', 'one(slot_of(ModelTier::Mid, EffortLevel::High))', 'one(slot_of(ModelTier::Mid, EffortLevel::Medium))'),
    # `use != delegate -> no targets` is dead for the four presets (main / off roles have no slots), so its mutant is
    # equivalent; the avoid engine of the second slot is the live one.
    ('second_avoid', '          avoid = Some(t.engine);\n', '          avoid = None;\n'),
    ('merge_hole', '      if size < 2 {\n        size = 2;', '      if size < 1 {\n        size = 1;'),
    ('merge_targets_reset', '          n = MAX_ITEMS;\n        }\n        first = None;\n        second = None;\n', '          n = MAX_ITEMS;\n        }\n        first = None;\n'),
    ('app_use_verify', '  if role == RoleId::Design || role == RoleId::Verify {\n    return RoleUse::Main;', '  if role == RoleId::Design {\n    return RoleUse::Main;'),
    ('example_engine', 'm.engine == example.engine', 'm.engine != example.engine'),
    ('save_freq', 'PresetId::Save => { return PresetRules { frequency: Frequency::Low,', 'PresetId::Save => { return PresetRules { frequency: Frequency::High,'),
    ('field_clear', '        match layer.first {\n          Field::Inherit => {}\n', '        match layer.first {\n          Field::Inherit => {}\n          Field::Clear => {}\n'),
    ('avoid_ignored', '  if !other {\n    return true;', '  if !other || other {\n    return true;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'allocs, peak heap B, max RSS KB are Pruv/hand; load {os.getloadavg()[0]:.1f})')
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for lane in [x[:-5] for x in rows if x.endswith('_pruv')]:
                j, h = rows[lane + '_pruv'], rows[lane + '_hand']
                mj, mh = memory(exe, n, lane + '_pruv'), memory(exe, n, lane + '_hand')
                print(f"  {lane:<7} models={n:<5} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mj['allocs']}/{mh['allocs']} "
                      f"peak {mj['peak_heap']}/{mh['peak_heap']} rss {mj['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'(?m)^\s*//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
