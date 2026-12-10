"""LMAP-DY runner: generated cases (boundaries + random) judged by Node on Lair b64726c5 src/backend/engine-model-cache.ts,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; a smoke perf
cell (M/L).
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'b64726c5'
SRC = 'src/backend/engine-model-cache.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf key counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'
# the only line left out of the judged copy (types only; Node strips the rest of the types)
IMPORT = "import type { EngineId, EngineInfo, EngineModel } from '../shared/contracts';"


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """cache.ts: the whole file at LAIR_COMMIT without the `import type` line. spec.ts: the same text (no known difference,
    README.md "Intent / bug / accident")."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / SRC).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    assert lines.count(IMPORT) == 1
    s = '\n'.join(x for x in lines if x != IMPORT)
    (dst / 'cache.ts').write_text(s)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
ENGINES = ['codex', 'claude', 'grok', 'a', '', 'a:b', '코덱스']
ACCOUNTS = ['acc_1', 'acc_2', '', 'a:b', ':', '한글', '😀', 'x' * 40, 'a,b', ' ', 'acc_1:']
KEYS = sorted({e for e in ENGINES} | {f'{e}:{a}' for e in ENGINES for a in ACCOUNTS} | {':', '::', 'codex:', 'codexx:acc_1',
              'codex-acc_1', 'cod', 'a:b:c'})
MODEL_OK = {'id': 'm', 'label': 'M'}
MODELS = [MODEL_OK, {'id': 'm2', 'label': '모델'}, {'id': 1, 'label': 'M'}, {'id': 'm'}, {'label': 'M'}, None, 'm', [],
          {'id': '', 'label': ''}, {'id': 'm', 'label': None}, {'id': True, 'label': 'M'}, ['m', 'M']]
VALUES = [None, 0, 1, '', 'x', True, False, [], [MODEL_OK], {}, {'models': None}, {'models': []}, {'models': {}},
          {'models': 'm'}, {'models': [MODEL_OK]}, {'models': [MODEL_OK, MODEL_OK]}, {'models': [MODEL_OK, None]},
          {'models': [{'id': 'm'}]}, {'models': [MODEL_OK], 'checkedAt': 3, 'version': 'v'}]


def r_value(r):
    if r.random() < 0.4:
        return r.choice(VALUES)
    return {'models': [r.choice(MODELS) if r.random() < 0.3 else MODEL_OK for _ in range(r.randrange(0, 4))]}


def r_list(r):
    return [{'id': r.choice(['m', 'm2', '모', '😀', '"', '\\']), 'label': r.choice(['M', '', 'a b'])}
            for _ in range(r.randrange(0, 3))]


def r_keys(r, n):
    return r.sample(KEYS, min(n, len(KEYS)))


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'K', 'engine': e, 'account': a} for e in ENGINES for a in [None] + ACCOUNTS]
    cases += [{'p': 'S', 'key': k} for k in KEYS]
    cases += [{'p': 'O', 'value': v} for v in VALUES]
    cases += [{'p': 'O', 'value': {'models': [m]}} for m in MODELS]
    cases += [{'p': 'L', 'keys': [], 'values': [], 'known': []}, {'p': 'L', 'keys': ['codex'], 'values': [None], 'known': []},
              {'p': 'L', 'keys': ['codex:acc_1', 'codex:'], 'values': [None, VALUES[14]], 'known': ['acc_1']},
              {'p': 'L', 'keys': ['codex:', ':', '::'], 'values': [VALUES[14]] * 3, 'known': ['', ':']}]
    cases += [{'p': 'F', 'keys': KEYS, 'account': a} for a in ACCOUNTS + ['acc', 'b', 'b:c']]
    cases += [{'p': 'F', 'keys': [], 'account': 'acc_1'}]
    cases += [{'p': 'Q', 'before': [MODEL_OK], 'after': a} for a in
              ([], [MODEL_OK], [MODEL_OK, MODEL_OK], [{'label': 'M', 'id': 'm'}], [{'id': 'm', 'label': 'N'}])]
    cases += [{'p': 'A', 'engine': e, 'models': m, 'showing': s} for e in ENGINES for m in (None, 0, 1)
              for s in ([], [e], [f'{e}:acc_1', e], [f'{e}:', f'{e}x:acc_1', f'{e}:a:b', 'a:b:c'])
              if len(set(s)) == len(s)]
    for _ in range(args.random):
        p = r.choice('KSOLFQA')
        if p == 'K':
            cases.append({'p': 'K', 'engine': r.choice(ENGINES), 'account': r.choice([None] + ACCOUNTS)})
        elif p == 'S':
            cases.append({'p': 'S', 'key': r.choice(KEYS)})
        elif p == 'O':
            cases.append({'p': 'O', 'value': r_value(r)})
        elif p == 'L':
            keys = r_keys(r, r.randrange(0, 12))
            cases.append({'p': 'L', 'keys': keys, 'values': [r_value(r) for _ in keys],
                          'known': r.sample(ACCOUNTS, r.randrange(0, len(ACCOUNTS)))})
        elif p == 'F':
            cases.append({'p': 'F', 'keys': r_keys(r, r.randrange(0, 15)), 'account': r.choice(ACCOUNTS)})
        elif p == 'Q':
            b = r_list(r) or [MODEL_OK]
            cases.append({'p': 'Q', 'before': b, 'after': list(b) if r.random() < 0.4 else r_list(r)})
        else:
            cases.append({'p': 'A', 'engine': r.choice(ENGINES), 'models': r.choice([None, 0, 1, 2]),
                          'showing': r_keys(r, r.randrange(0, 12))})
    for cs in cases:
        if cs['p'] == 'Q':
            cs['before_text'], cs['after_text'] = js(cs['before']), js(cs['after'])
    return cases


def js(v):
    return json.dumps(v, separators=(',', ':'), ensure_ascii=False)


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def is_obj(v):
    return isinstance(v, (dict, list))


def flags(value):
    """readSaved's host read: n_models (0 when there is no non-empty model array) and per-model text-id / text-label flags"""
    models = value.get('models') if isinstance(value, dict) else None
    if not isinstance(models, list):
        return 0, [], []
    return (len(models), [str(int(isinstance(m, dict) and isinstance(m.get('id'), str))) for m in models],
            [str(int(isinstance(m, dict) and isinstance(m.get('label'), str))) for m in models])


def harness_line(cs):
    p = cs['p']
    if p == 'K':
        return f"K {hx(cs['engine'])} {'-' if cs['account'] is None else hx(cs['account'])}"
    if p == 'S':
        return f"S {hx(cs['key'])}"
    if p == 'O':
        n, i, l = flags(cs['value'])
        return f"O {n} {lst(i)} {lst(l)}"
    if p == 'L':
        fs = [flags(v) for v in cs['values']]
        return ' '.join(['L', lst([hx(k) for k in cs['keys']]), lst([str(f[0]) for f in fs]),
                         lst([x for f in fs for x in f[1]]), lst([x for f in fs for x in f[2]]),
                         lst([hx(k) for k in cs['known']])])
    if p == 'F':
        return f"F {lst([hx(k) for k in cs['keys']])} {hx(cs['account'])}"
    if p == 'Q':
        return f"Q {hx(cs['before_text'])} {hx(cs['after_text'])}"
    return f"A {hx(cs['engine'])} {cs['models'] or 0} {lst([hx(k) for k in cs['showing']])}"


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if root != ROOT:
        shutil.copy(HERE / 'pruv.json', Path(root).parent / 'pruv.json')
    sol = g.compile_pruv('rs', str(root), str(out), backend, [])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'modelcache', str(out))
        if err:
            raise RuntimeError(err)
    outimpl = 'impl Text for sol::pruv_owned::PruvText { fn utf8(&self) -> &[u8] { self.as_slice() } }' if sol['ll'] else ''
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/modelcache.rs')).replace('@OUTIMPL@', outimpl))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True,
                       env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    removed = sum(e[1].split(',').count('0') for cs, e in zip(cases, expect) if cs['p'] == 'L' and e[1])
    forgot = sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'F' and e[1])
    saved = sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'A' and not e[1].endswith('|_'))
    print(f'judged: {len(cases)} cases {kinds}; {removed} removed keys in L, {forgot} F with a removal, '
          f'{saved} A with saved accounts')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1], ensure_ascii=False)[:1500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('key_empty_account', 'if len(a) > 0 {', 'if len(a) >= 0 {'),
    ('start_at_colon', '      return i + 1;', '      return i;'),
    ('row_zero_models', 'if n_models <= 0 {', 'if n_models < 0 {'),
    ('row_and', 'if id_text[i] != 1 || label_text[i] != 1 {', 'if id_text[i] != 1 && label_text[i] != 1 {'),
    ('load_known_flip', '!known_id(ids, subview(key, at, len(key)))', 'known_id(ids, subview(key, at, len(key)))'),
    ('load_no_ids', 'let _i: bool = set_insert::<String>(inout ids, own(vec_get::<String>(known, a)));', 'let _i: bool = false;'),
    ('load_ok_nonzero', 'if ok == 1 {', 'if ok != 0 {'),
    ('forget_empty', '      out = vec_push::<i64>(move out, k);\n', ''),
    ('forget_any_account', 'return at >= 0 && same_account(subview(key, at, len(key)), account);', 'return at >= 0;'),
    ('same_list_len', 'return string_eq(before, after);', 'return len(before) == len(after);'),
    ('engine_no_colon', ' && key[len(engine)] == 58;\n', ';\n'),
    ('source_zero', 'if models_len <= 0 {', 'if models_len < 0 {'),
    ('source_prefix', 'if string_eq(vec_get::<String>(showing, k), engine) {',
     'if engine_account(vec_get::<String>(showing, k), engine) {'),
    ('saved_empty', '      out = vec_push::<String>(move out, engine_part(vec_get::<String>(showing, k), engine));\n', ''),
    ('saved_keep_colon', 'return own(subview(key, len(engine) + 1, len(key)));', 'return own(subview(key, len(engine), len(key)));'),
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
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / alloc spots)
def run_structure():
    """the same fns in the same order (root's `own` is hand's to_owned) and the same count of loops, set inserts and
    output pushes per fn."""
    hand = (HERE / 'hand/modelcache.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m != 'own']
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        j = src.find('\nfn ', i + 1)
        k = src.find('\npub fn ', i + 1)
        return src[i:min(x for x in (j, k, len(src)) if x > 0)]
    for f in ('model_key', 'account_start', 'row_ok', 'key_plan', 'load_plan', 'of_account', 'forget_plan', 'ai_source',
              'saved_accounts'):
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('.insert('), hb.count('out.push(') + hb.count('out.push_str('))
        r = (rb.count('while '), rb.count('set_insert'), rb.count('vec_push') + rb.count('string_push_str') + rb.count('string_push_char'))
        print(f'  {f}: hand loops/inserts/pushes {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
