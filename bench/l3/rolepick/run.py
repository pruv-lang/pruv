"""LMAP-AP runner: generated cases (boundaries + random) judged by Node on the Lair source at 6b68cbdf, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; a small perf cell (M/L) against hand.
On rs/llvm the fillSlot / fillPreset entries take Vec<String> next to Vec<i64> params, which the backend refuses
(LMAPAJ-G1): the full root must fail with exactly that codegen/unsupported_type error, and the lane then builds the same
root with those four entries private (`fn`, not `pub fn`) and runs the other cases; S / P print `wait`.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '6b68cbdf'
SRC = 'src/shared/role-policy.ts'
CONTRACTS = 'src/shared/contracts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='50,5000', help='perf model counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {CONTRACTS} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/rolepick.rs'
ENTRIES = ('fill_slot_index', 'fill_slot_effort', 'fill_preset_roles', 'fill_preset_effort')
LLVM_WAIT = {'stage': 'codegen', 'code': 'unsupported_type',
             'message': 'host entry crate::{} has owned collections in its signature, which have no C ABI'}

# The judged lines: role-policy.ts at 6b68cbdf is 307 lines; lines 1..7 are the header comment and the type-only
# import, lines 8..307 (from the ROLE_IDS comment to the end of fillPreset) are loaded, with ENGINE_IDS (contracts.ts
# line 470) appended. The line counts, the first and the last lines are asserted.
FIRST = '/** 기본 6 + 선택 3(설계 1절). 순서는 화면 표 순서다. */'
LAST_BUT_ONE = '  return { preset: id, roles, rules };'
ENGINE_LINE = ("export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', "
               "'gemini', 'copilot', 'cursor'];")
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
    lines = git_show(SRC).split('\n')
    assert len(lines) == 308 and lines[307] == '' and lines[7] == FIRST and lines[305] == LAST_BUT_ONE \
        and lines[306] == '}', 'not the 6b68cbdf role-policy.ts'
    eng = git_show(CONTRACTS).split('\n')
    assert eng[469] == ENGINE_LINE, 'not the 6b68cbdf ENGINE_IDS line'
    body = lines[7:307] + [eng[469]]
    s = '\n'.join(body) + '\n'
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
    return cases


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


def private_entries(root, tag):
    """the same root with the fillSlot / fillPreset entries private (the rs/llvm lane, LMAPAJ-G1)"""
    d = WORK / f'{tag}_root'
    d.mkdir(exist_ok=True)
    src = Path(root).read_text()
    for e in ENTRIES:
        assert src.count(f'pub fn {e}(') == 1, e
        src = src.replace(f'pub fn {e}(', f'fn {e}(')
    (d / 'root.pruv').write_text(src)
    return d / 'root.pruv'


def is_llvm_wait(err):
    """the exact refusal of the full root on rs/llvm: codegen/unsupported_type for one of the four entries"""
    if not isinstance(err, list) or len(err) != 1:
        return False
    e = err[0]
    return (e.get('stage'), e.get('code')) == (LLVM_WAIT['stage'], LLVM_WAIT['code']) and \
        e.get('message') in [LLVM_WAIT['message'].format(n) for n in ENTRIES]


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err, sp): sp is whether the fillSlot / fillPreset entries are in."""
    root = root or ROOT
    sp = True
    if backend == 'llvm':
        out = WORK / f'{tag}_full'
        out.mkdir(exist_ok=True)
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if not sol['rc']:
            return None, 'rs/llvm accepted the full root: LMAPAJ-G1 is gone, wire the S / P lanes', True
        if not is_llvm_wait(sol['errors']):
            return None, sol['errors'] or sol['stderr'], True
        root, sp = private_entries(root, tag), False
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], sp
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'rolepick', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
    exe = out / 'runner'
    cfg = (['--cfg', 'sp'] if sp else []) + (['--cfg', 'llvm'] if backend == 'llvm' else [])
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', *cfg, str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None, sp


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
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if s == 'wait':
            assert h == 'wait' and cs['p'] in 'SP'
            waits += 1
            continue
        if ts != want:                    # only KD-2 makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, sp = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        note = '' if sp else f'; wait (LMAPAJ-G1, exact codegen/unsupported_type checked): {waits} S/P cases'
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-2 judged by spec: '
              f'{len(kd)} {kinds}{note}')
        for d in diffs[:12]:
            print('  DIFF', str(d)[:500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('lower_off', '    return b + 32;\n', '    return b + 31;\n'),
    ('cheap_lite', '"small", "lite"]', '"small", "lyte"]'),
    ('strong_first', '    if contains_fold(model, cheap[k]) {\n      return CHEAP;', '    if contains_fold(model, cheap[k]) {\n      return STRONG;'),
    ('effort_mid', 'words, lo + (hi - lo) / 2)', 'words, lo + (hi - lo + 1) / 2)'),
    ('effort_high_last', 'words, hi - 1)', 'words, lo)'),
    ('effort_empty_kept', '      if len(e) > 0 {', '      if len(e) >= 0 {'),
    ('other_engine', '(!other || vec_get::<i64>(engines, i) != avoid)', '(!other || vec_get::<i64>(engines, i) == avoid)'),
    ('mid_fallback_strong', 'if chosen < 0 && (tier == CHEAP || tier == STRONG) {', 'if chosen < 0 && tier == CHEAP {'),
    ('mode_bit', '(vec_get::<i64>(modes, i) >> mode) & 1 == 1', '(vec_get::<i64>(modes, i) >> mode) & 1 == 0'),
    ('preset_best_verify', '    12, -1, -1, -1, 22, -1, 14, -1,', '    12, -1, -1, -1, 22, -1, 12, -1,'),
    # `use_code != DELEGATE -> n = 0` is dead for the four presets (main / off roles have no slots), so its mutant is
    # equivalent; the avoid engine of the second slot is the live one.
    ('second_avoid', '      avoid = vec_get::<i64>(engines, first);', '      avoid = -1;'),
    ('merge_hole', '  if second >= 0 && size < 2 {\n    size = 2;', '  if second >= 0 && size < 1 {\n    size = 1;'),
    ('merge_targets_reset', '      first = -1;\n      second = -1;\n    } else {', '      first = -1;\n    } else {'),
    ('app_use_verify', '  if role == 1 || role == 3 {\n    return MAIN;', '  if role == 1 {\n    return MAIN;'),
    ('example_engine', '&& vec_get::<i64>(engines, i) == ex_engine', '&& vec_get::<i64>(engines, i) != ex_engine'),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err, sp = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('' if sp else ' — fillSlot / fillPreset wait (LMAPAJ-G1)'))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} models={n:<5} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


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
