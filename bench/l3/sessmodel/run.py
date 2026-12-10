"""LMAP-FC runner (re-pinned and re-shaped by LMAP-AAS): generated cases (boundaries + random + fixed) judged by Node on
the exact Lair source lines at LAIR_COMMIT, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv;
the structure check against hand (types and fns); smoke perf cells.
Judged Lair names, per file: src/shared/contracts.ts ENGINE_IDS, ACP_ENGINE_IDS (and AppRequest, Snapshot,
the request / result types in the setSession* signatures); src/logic/engines.ts isAcpEngine;
src/backend/requests/session-model.ts SpeedLists, SessionModelDeps, speedsOf, keepSpeed, explicitSpeed,
assertTemporaryEngine, setSessionModel, setSessionEffort, setSessionSpeed.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--mutants', help='comma list of mutant names (default all); lets lanes split the list')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--lair-copy', help='a folder holding the RANGES files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/sessmodel.rs'

# ---------------------------------------------------------------- Lair copy
# (file, first line, last line, sha256 of those lines joined by '\n'): each block is the exact run of lines of the file
# at LAIR_COMMIT, asserted to occur once: ENGINE_IDS / ACP_ENGINE_IDS, isAcpEngine, speedsOf .. setSessionSpeed. Types sit
# in type positions only and node strips them. PRELUDE stubs what session-model.ts imports (wire, WireError,
# assertEngineOn: texts and the settings table, not ported); each stub tags its error with a key.
RANGES = [
    ('src/shared/contracts.ts', 466, 467, 'f40720c4ee8a5e46db4c8d3f73ae9085abf37f4514596186250c76ae899df3de'),
    ('src/logic/engines.ts', 7, 9, '1f75403b21029f319f0901980e76f1fec9efdb606f0a2373c065978a6193494f'),
    ('src/backend/requests/session-model.ts', 37, 137, '0d133ec33d2306de9df494f5598788f9bf2d14f56b578e86681d3cbf9a3a48d8'),
]
PRELUDE = '''const wire = (key) => ({ key });
export class WireError extends Error { constructor(w, text) { super(text ?? w.key); this.w = w; } }
function assertEngineOn(engine, enabled) { if (!enabled[engine]) throw new WireError({ key: 'engineOff' }); }'''


def source(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the stub prelude, then the judged lines as of LAIR_COMMIT (no spec.ts: the port has no known difference)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    blocks = []
    for f, a, b, h in RANGES:
        lines = source(f).split('\n')
        w = '\n'.join(lines[a - 1:b])
        n = b - a + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (f, a, hits)
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b, 'block changed')
        blocks.append(w)
    (dst / 'lair.ts').write_text(PRELUDE + '\n\n' + '\n\n'.join(blocks) + '\n')
    print(f'judge: {len(RANGES)} blocks, {sum(b - a + 1 for _, a, b, _ in RANGES)} lines, the exact Lair lines at '
          f'{LAIR_COMMIT} (number + sha256)')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


MODELS = ['m1', 'm2', '', 'M1', 'm1 ', '모델']
SPEEDS = ['fast', 'slow', '', 'Fast', 'priority', '빠름']
ACCTS = ['a1', 'a2', '']
EFFS = ['low', 'high', '', 'max']


# an optional text in a case: None = undefined, 'NULL' = null, else hex
def kind(v):
    return 0 if v is None else 1 if v == 'NULL' else 2


def text(v):
    return '-' if v is None or v == 'NULL' else hd(bytes.fromhex(v).decode())


def has(v):
    """the host's present flag: not undefined and not null (`session.effort` may be null; `??` maps it)"""
    return int(v is not None and v != 'NULL')


def rlist(r):
    if r.random() < 0.15:
        return None
    return [(hx(r.choice(MODELS)), None if r.random() < 0.15 else [hx(r.choice(SPEEDS)) for _ in range(r.choice([0, 1, 2, 3]))])
            for _ in range(r.choice([0, 1, 2, 3, 4]))]


def flat(lst):
    """the host side of a model list: ids with each one's region of the flat speed ids (no speeds field = empty)"""
    if not lst:
        return '= ='
    ms, ids = [], []
    for mid, sp in lst:
        a = len(ids)
        ids += [bytes.fromhex(s).decode() for s in (sp or [])]
        ms.append(f'{hd(bytes.fromhex(mid).decode())}.{a}.{len(ids)}')
    return '/'.join(ms) + ' ' + ('/'.join(hd(s) for s in ids) or '=')


def opt_text(r, pool, null=False):
    """undefined / (null) / a text from the pool"""
    x = r.random()
    if x < 0.25:
        return None
    if null and x < 0.4:
        return 'NULL'
    return hx(r.choice(pool))


def sess_text(r, pool, null=False):
    """a session field: undefined / (null, session.effort only) / a text"""
    x = r.random()
    return None if x < 0.3 else 'NULL' if null and x < 0.4 else hx(r.choice(pool))


def r_m(r):
    engs = r.choice([list(range(-1, 10)), [-1, 0], [0, 1], [3, 4], [r.randrange(-1, 10)]])
    rf = opt_text(r, EFFS, True)
    ek = r.choice([0, 1, 1, 1, 2]) if rf is not None else r.choice([0, 1, 1])
    return {'p': 'M', 're': r.choice(engs), 'se': r.choice(engs), 'tmp': int(r.random() < 0.3), 'on': int(r.random() < 0.8),
            'ra': opt_text(r, ACCTS, True), 'sa': sess_text(r, ACCTS), 'pick': int(r.random() < 0.85),
            'ae': r.choice(engs + [-1]), 'runAs': int(r.random() < 0.3), 'login': int(r.random() < 0.85),
            'rf': rf, 'ek': ek, 'ev': hx(r.choice(EFFS)), 'sf': sess_text(r, EFFS, True), 'rm': hx(r.choice(MODELS)),
            'sm': hx(r.choice(MODELS)), 'ss': sess_text(r, SPEEDS), 'asst': int(r.random() < 0.3), 'al': rlist(r), 'el': rlist(r)}


def r_e(r):
    return {'p': 'E', 'se': r.choice([-1, 0, 1, 1]), 'rf': opt_text(r, EFFS, True), 'ek': r.choice([0, 1, 1]),
            'ev': hx(r.choice(EFFS)), 'sf': sess_text(r, EFFS, True), 'sm': hx('m1')}


def r_s(r):
    return {'p': 'S', 'se': r.choice([-1, 0, 1, 1]), 'rs': opt_text(r, SPEEDS, True), 'sm': hx(r.choice(MODELS)),
            'sa': sess_text(r, ACCTS), 'ss': sess_text(r, SPEEDS), 'al': rlist(r), 'el': rlist(r)}


def r_k(r):
    return {'p': 'K', 'x': r.choice([0, 1]), 'sp': opt_text(r, SPEEDS, True), 'rm': hx(r.choice(MODELS)), 'el': rlist(r)}


def pins():
    out = [{'p': 'T', 'tmp': t, 'e': e} for t in (0, 1) for e in range(10)]
    fixed = [(hx('m1'), [hx('slow'), hx('fast')]), (hx('m1'), [hx('priority')]), (hx('m2'), None), (hx(''), [hx('')])]
    for x in (0, 1):
        for sp in [None, 'NULL'] + [hx(s) for s in SPEEDS]:
            for rm in MODELS:
                for lst in (None, [], fixed):
                    out.append({'p': 'K', 'x': x, 'sp': sp, 'rm': hx(rm), 'el': lst})
    for se, rf, ek, ev, sf in itertools.product([-1, 1], [None, 'NULL', hx(''), hx('low')], [0, 1], ['', 'low', 'high'],
                                                [None, 'NULL', hx(''), hx('low')]):
        out.append({'p': 'E', 'se': se, 'rf': rf, 'ek': ek, 'ev': hx(ev), 'sf': sf, 'sm': hx('m1')})
    other = [(hx('m1'), [hx('priority')])]
    for se, rs, sm, sa, ss in itertools.product([-1, 1], [None, 'NULL', hx(''), hx('fast'), hx('priority')], ['m1', 'm2'],
                                                [None, hx(''), hx('a1')], [None, hx(''), hx('fast'), hx('priority')]):
        out.append({'p': 'S', 'se': se, 'rs': rs, 'sm': hx(sm), 'sa': sa, 'ss': ss, 'al': other, 'el': fixed})
    # setSessionModel: the refusal order and the account / login branches over a small grid; lists differ so the list
    # choice shows in the kept speed
    base = {'p': 'M', 'tmp': 0, 'on': 1, 'pick': 1, 'runAs': 0, 'login': 1, 'rf': None, 'ek': 1, 'ev': hx('low'),
            'sf': hx('low'), 'rm': hx('m1'), 'sm': hx('m1'), 'ss': hx('fast'), 'asst': 0, 'al': other, 'el': fixed}
    for re_, se, ra, sa, ae in itertools.product([-1, 0, 1, 3, 4], [-1, 0, 1], [None, 'NULL', hx(''), hx('a1')],
                                                 [None, hx(''), hx('a1')], [-1, 0, 1]):
        for tweak in ({}, {'on': 0}, {'tmp': 1}, {'pick': 0}, {'login': 0}, {'runAs': 1, 'login': 0},
                      {'rf': hx('max'), 'ek': 2}, {'rf': 'NULL', 'ek': 0}, {'asst': 1}, {'ss': None}, {'sf': None, 'ek': 0}, {'sf': 'NULL', 'ek': 0}):
            out.append({**base, 're': re_, 'se': se, 'ra': ra, 'sa': sa, 'ae': ae, **tweak})
    return out


def fixed_cases():
    """added by LMAP-AAS: control characters in every id / session field, empty and one-item lists, the first / last /
    absent speed, and every refusal"""
    out = []
    base = {'p': 'M', 're': 1, 'se': 1, 'tmp': 0, 'on': 1, 'ra': None, 'sa': None, 'pick': 1, 'ae': 1, 'runAs': 0, 'login': 1,
            'rf': None, 'ek': 1, 'ev': hx('low'), 'sf': hx('low'), 'rm': hx('m'), 'sm': hx('m'), 'ss': hx('s0'), 'asst': 0,
            'al': None, 'el': [(hx('m'), [hx('s0')])]}
    sbase = {'p': 'S', 'se': 1, 'rs': None, 'sm': hx('m'), 'sa': None, 'ss': None, 'al': None, 'el': [(hx('m'), [hx('s0')])]}
    for n in range(32):
        ch = chr(n)
        for pre in ('', 'x'):
            m, s, a, e = (hx(k + ch if pre else ch) for k in 'msae')
            lst = [(m, [s])]
            for x in (0, 1):
                out.append({'p': 'K', 'x': x, 'sp': s, 'rm': m, 'el': lst})
                out.append({'p': 'K', 'x': x, 'sp': hx('s'), 'rm': m, 'el': lst})
            for ra, sa in ((a, a), (a, None), (None, a)):
                out.append({**base, 'rm': m, 'sm': m, 'ra': ra, 'sa': sa, 'rf': e, 'ev': e, 'sf': e, 'ss': s, 'al': lst, 'el': lst})
            out.append({**base, 'rm': m, 'ss': hx('s'), 'sf': hx('e'), 'rf': e, 'ev': e, 'el': lst})
            for sf in (e, hx('e')):
                out.append({'p': 'E', 'se': 1, 'rf': e, 'ek': 1, 'ev': e, 'sf': sf, 'sm': m})
            for ss in (s, hx('s'), None):
                out.append({**sbase, 'rs': s, 'sm': m, 'ss': ss, 'sa': a, 'al': lst})
    lists = [None, [], [(hx('m'), None)], [(hx('m'), [])], [(hx('m'), [hx('s0')])], [(hx(''), [hx('')])],
             [(hx('m'), [hx('first'), hx('mid'), hx('last')])]]
    speeds = [None, 'NULL', hx(''), hx('s0'), hx('first'), hx('last'), hx('absent')]
    for lst, sp, mid in itertools.product(lists, speeds, ['m', '']):
        for x in (0, 1):
            out.append({'p': 'K', 'x': x, 'sp': sp, 'rm': hx(mid), 'el': lst})
        ss = None if sp == 'NULL' else sp
        for cur in (None, hx(''), hx('first')):
            out.append({**sbase, 'rs': sp, 'sm': hx(mid), 'ss': cur, 'el': lst})
        out.append({**base, 'rm': hx(mid), 'sm': hx(mid), 'ss': ss, 'el': lst})
    for empty in ({'ra': hx('')}, {'sa': hx('')}, {'rf': hx(''), 'ev': hx('')}, {'sf': hx(''), 'ev': hx('')}, {'rm': hx(''), 'sm': hx('')}):
        out.append({**base, **empty})
    # every refusal
    out.append({**base, 'se': 0, 'on': 0})
    for e in (3, 4, 5, 6, 7, 8, 9):
        out.append({'p': 'T', 'tmp': 1, 'e': e})
        out.append({**base, 're': -1, 'se': e, 'tmp': 1})
        out.append({**base, 're': e, 'se': 0, 'tmp': 1})
    out.append({**base, 'ra': hx('a1'), 'pick': 0})
    out.append({**base, 'ra': hx('a1'), 'ae': 0})
    out.append({**base, 'ra': 'NULL', 'login': 0})
    out.append({**base, 'rf': hx('max'), 'ek': 2})
    return out


def gen_cases():
    """today's generators, seed and counts"""
    r = random.Random(args.seed)
    cases = pins()
    gens = [r_m, r_m, r_m, r_e, r_s, r_k]
    for _ in range(args.random):
        cases.append(r.choice(gens)(r))
    return cases


def harness_line(cs):
    """the host side: kind / has flags and hex texts, the lists flattened to columns"""
    p = cs['p']
    if p == 'T':
        return f"T {cs['tmp']} {cs['e']}"
    if p == 'K':
        return f"K {cs['x']} {kind(cs['sp'])} {text(cs['sp'])} {text(cs['rm'])} {flat(cs['el'])}"
    if p == 'M':
        return ' '.join(str(x) for x in [
            'M', cs['re'], cs['se'], cs['tmp'], cs['on'], kind(cs['ra']), text(cs['ra']), has(cs['sa']), text(cs['sa']),
            cs['pick'], cs['ae'], cs['runAs'], cs['login'], kind(cs['rf']), cs['ek'], text(cs['ev']), has(cs['sf']),
            text(cs['sf']), text(cs['rm']), text(cs['sm']), has(cs['ss']), text(cs['ss']), cs['asst'], flat(cs['al']),
            flat(cs['el'])])
    if p == 'E':
        return (f"E {int(cs['se'] >= 0)} {kind(cs['rf'])} {text(cs['rf'])} {int(cs['ek'] == 1)} {text(cs['ev'])} "
                f"{has(cs['sf'])} {text(cs['sf'])}")
    if p == 'S':
        return (f"S {int(cs['se'] >= 0)} {kind(cs['rs'])} {text(cs['rs'])} {text(cs['sm'])} {has(cs['sa'])} "
                f"{text(cs['sa'])} {has(cs['ss'])} {text(cs['ss'])} {flat(cs['al'])} {flat(cs['el'])}")
    raise ValueError(p)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv (its pruv.json beside it). Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(root.parent / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, built['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    generated = gen_cases()
    fixed = fixed_cases()
    cases = generated + fixed
    print(f'cases: {len(generated)} generated + {len(fixed)} fixed = {len(cases)}')
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    reached = set(outcomes(expect[len(generated):], fixed))
    need = {f'M:R{k}' for k in range(1, 8)} | {'T:2', 'T:3'}
    assert need <= reached, ('fixed cases miss', need - reached)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def outcomes(expect, cases):
    """how many cases reach each outcome (so no cell is always empty or always refused)"""
    by = {}
    for cs, want in zip(cases, expect):
        k = f"{cs['p']}:{want.split(' ')[0]}"
        by[k] = by.get(k, 0) + 1
    return dict(sorted(by.items()))


def run_cases(cases, expect):
    failed = False
    print('outcomes:', outcomes(expect, cases))
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:400], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
# (name, old, new): `old` occurs exactly once in root.pruv.
MUTANTS = [
    ('acp_table', '    || engine == Engine::Copilot || engine == Engine::Cursor;', '    || engine == Engine::Copilot;'),
    ('temp_grok', 'if temporary && engine == Engine::Grok {', 'if engine == Engine::Grok {'),
    ('refusal_order', '&& !deps.engine_on {', '&& !deps.engine_on && temporary_engine(sess.temporary, target) == None {'),
    ('engine_on_default', 'target != eng_or_codex(sess.engine)', 'req.engine != sess.engine'),
    ('account_null', 'Given::Null => { return None; }\n    Given::Absent => {\n      if req_engine', 'Given::Null => { return Some(AccountSource::Request); }\n    Given::Absent => {\n      if req_engine'),
    ('switch_keeps_account', 'if req_engine != None && req_engine != sess_engine {', 'if false {'),
    ('empty_account', 'Given::Text(v) => { return len(v) > 0; }', 'Given::Text(v) => { return true; }'),
    ('same_account_kept', 'if from == AccountSource::Session {\n        return true;', 'if from == AccountSource::Session {\n        return !absent(sess_account);'),
    ('login_null', '(engine != sess.engine || cleared)', '(engine != sess.engine)'),
    ('speed_region', 'vec_get::<ModelSpeeds>(models, i64(m));', 'vec_get::<ModelSpeeds>(models, 0);'),
    ('same_speed', 'let same_speed: bool = speed != None || absent(sess.speed);', 'let same_speed: bool = true;'),
    ('effort_empty_set', 'effort_set = len(v) > 0;', 'effort_set = true;'),
    ('mode_engine', 'mode_engine = Some(target);', 'mode_engine = engine;'),
    ('effort_refuse_empty', 'if len(v) > 0 && !usable {', 'if !usable {'),
    ('speed_null_no_engine', 'Given::Absent => {\n        return SpeedChange::Refused;\n      }', 'Given::Absent => { }'),
    ('keep_empty_speed', '  if len(speed) == 0 {\n    return None;\n  }\n', ''),
    ('explicit_null', 'None => { return SpeedPick::Refused; }\n      }\n    }\n    Given::Null => { return SpeedPick::Null; }', 'None => { return SpeedPick::Refused; }\n      }\n    }\n    Given::Null => { return SpeedPick::Refused; }'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    pick = args.mutants.split(',') if args.mutants else None
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        if pick and name not in pick:
            continue
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        shutil.copy(HERE / 'pruv.json', d / 'pruv.json')
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / (f'mutants-{pick[0]}.json' if pick else 'mutants.json')).write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure
TYPE = re.compile(r'^(?:pub )?(struct|enum) (\w+)\s*\{(.*?)\}[ \t]*$', re.M | re.S)
FN = re.compile(r'^(?:pub )?fn (\w+)', re.M)


def types_of(src):
    """(kind, name, member names with a payload mark) per type, in file order"""
    out = []
    for kind, name, body in TYPE.findall(src):
        body = re.sub(r'//.*', '', body)
        body = re.sub(r'\bpub\b|\s|::std::option::', '', body)
        # a tuple payload `V(T, U)` in Rust is `V(a:T, b:U)` in Pruv
        if kind == 'enum':
            body = re.sub(r'(?<![:\w])\w+:(?!:)', '', body)
        members = [m for m in body.split(',') if m]
        out.append((kind, name, members))
    return out


def shape(src, name):
    m = re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', src, re.M | re.S)
    b = re.sub(r'//.*', '', m.group(0))
    # contracts sit between the signature and the body's opening brace line
    b = b[b.index('\n{\n'):] if '\n{\n' in b else b[b.index('{'):]
    return (len(re.findall(r'\b(?:while|for) ', b)), len(re.findall(r'\bif\b', b)), len(re.findall(r'\bmatch\b', b)),
            len(re.findall(r'\bvec_push\b|\.push\(|\.push_str\(|string_push_str', b)))


def run_structure():
    hand = (HERE / 'hand' / 'sessmodel.rs').read_text()
    root = (HERE / 'root.pruv').read_text()
    ht, rt = types_of(hand), types_of(root)
    tdiff = sum(1 for a, b in zip(ht, rt) if a != b) + abs(len(ht) - len(rt))
    for a, b in zip(ht, rt):
        if a != b:
            print('  type', a, b)
    hf, rf = FN.findall(hand), FN.findall(root)
    order = hf == rf
    diff = [(n, shape(hand, n), shape(root, n)) for n in rf if n in hf and shape(hand, n) != shape(root, n)]
    print(f'structure: {len(rt)} types ({tdiff} differ), {len(rf)} fns, order {"same" if order else "DIFFERENT"}, '
          f'while/if/match/push per fn: {len(diff)} differ')
    for d in diff:
        print('  ', d)
    return bool(tdiff or diff or not order)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = [json.loads(l) for l in p.stdout.splitlines()]
        by = {r['lane']: r for r in rows}
        print(f'rs/{backend} perf, smoke: median ns over {args.rounds} rounds, ratio = Pruv / hand; memory is Pruv/hand')
        for r in rows:
            if r['lane'].endswith('_pruv'):
                name = r['lane'][:-5]
                h = by[name + '_hand']
                mp, mh = memory(exe, name + '_pruv'), memory(exe, name + '_hand')
                print(f"  {name} n={r['n']}: hand {h['median_ns']} pruv {r['median_ns']} "
                      f"ratio {r['median_ns'] / max(h['median_ns'], 1):.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']} "
                      f"check {h['check'] == r['check']}")


if __name__ == '__main__':
    bad = False
    if args.only in (None, 'cases', 'mutants'):
        cases, expect = judged_cases()
        if args.only in (None, 'cases'):
            bad |= run_cases(cases, expect)
        if args.only in (None, 'mutants'):
            bad |= run_mutants(cases, expect)
    if args.only in (None, 'structure'):
        bad |= run_structure()
    if args.only in (None, 'perf'):
        run_perf()
    sys.exit(1 if bad else 0)
