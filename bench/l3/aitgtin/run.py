"""LMAP-DP / LMAP-AAP runner: generated cases (fixed + random) judged by Node on the Lair source at LAIR_COMMIT, hand
Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; structure check; perf
smoke cells (M/L) against hand with memory.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
The Lair repo is $LAIR_REPO (default ~/Projects/lair)."""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='1000,100000', help='perf cells: model ids / accounts (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/aitgtin.rs'

# The judged Lair lines, cut by number and checked by sha256 (of the lines joined by '\n', no final newline), so a
# different file cannot pass. Judged names: ENGINE_IDS, RETIRED_ENGINE_IDS, RETIRED_ENGINE_LABELS, ENGINE_LABELS,
# isRetiredEngine, DEFAULT_ACCOUNT, targetEngineIds, hasDelegableExtraAccount, enginesWithModel, aiTargetEngines (with
# the type AiTargetEnginesDeps in a type position). Types sit in type positions only and are stripped.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
RPR = 'src/backend/role-policy-resolve.ts'
ATI = 'src/backend/ai-targets-input.ts'
RANGES = [
    (CONTRACTS, 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
    (CONTRACTS, 469, 469, '0cc85816e4bbc7ae4454ea5bbb25c3a6b592aed86460c79923eb35df013ad804'),
    (CONTRACTS, 472, 472, '37f691db6154961938987fe8bc31ea404a49689639da63e460ae4c28ba355fad'),
    (CONTRACTS, 474, 474, '7b25b2415cab38bec70eef3370b2c058a303eb2e954b02fdb4214fa229ab0af0'),
    (ENGINES, 4, 6, '6fdc3be5733cd8d8d3d482db1f70ed9dd6789bf7af481fc46c1649d8c78c8d32'),
    (RPR, 158, 158, '0fe530cf5294b4bb354bc0e5cb8cec974312f5656beb8f837257224cd3ce27e0'),
    (ATI, 26, 76, 'd878d26deff7e8ec5feb4aa4d882f7a9704a692ecf75dde99f09256c8dcfc7ec'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the judged lines as of LAIR_COMMIT (no spec.ts: the port has no known difference)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, parts, count = {}, [], 0
    for path, first, last, digest in RANGES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        w = '\n'.join(texts[path][first - 1:last])
        assert hashlib.sha256(w.encode()).hexdigest() == digest, (path, first, last)
        parts.append(w)
        count += last - first + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


ENABLED_PINS = [[0] * 10, [1] * 10] + [[int(k == e) for k in range(10)] for e in range(10)] \
    + [[int(k != e) for k in range(10)] for e in range(10)] + [[k % 2 for k in range(10)], [1 - k % 2 for k in range(10)]]


def r_enabled(r):
    return r.choice(ENABLED_PINS) if r.random() < 0.3 else [int(r.random() < 0.6) for _ in range(10)]


MODELS = ['gpt-5', 'gpt-5 ', ' gpt-5', 'GPT-5', 'gpt-5.1', 'gpt-', 'claude-opus', 'opus', '', '모델', 'gpt-5\x00',
          'grok-4', 'default', 'gemini-3']


# a view: models None (no field) or a list; accounts None or a list of account model lists (None = no models field)
def r_view(r, model):
    pool = MODELS + [model] * 2

    def ids():
        return [r.choice(pool) for _ in range(r.choice([0, 1, 2, 3, 6]))]
    models = None if r.random() < 0.2 else ids()
    accounts = None if r.random() < 0.3 else [None if r.random() < 0.2 else ids() for _ in range(r.choice([0, 1, 2, 3]))]
    return {'models': models, 'accounts': accounts}


def w_case(enabled, model, views, r):
    """the host's flat lists: (engine, id) rows of every engine's models and every account's models, rows shuffled
    (the port does not rely on the order)"""
    mrows, arows = [], []
    for e, v in enumerate(views):
        mrows += [(e, x) for x in v['models'] or []]
        for acc in v['accounts'] or []:
            arows += [(e, x) for x in acc or []]
    r.shuffle(mrows)
    r.shuffle(arows)
    return {'p': 'W', 'enabled': enabled, 'model': hd(model), 'views': [{'models': None if v['models'] is None else [hd(x) for x in v['models']],
            'accounts': None if v['accounts'] is None else [None if a is None else [hd(x) for x in a] for a in v['accounts']]} for v in views],
            'mrows': [(e, hd(x)) for e, x in mrows], 'arows': [(e, hd(x)) for e, x in arows]}


def w_pins():
    r = random.Random(11)
    out = []
    empty = [{'models': None, 'accounts': None}] * 10
    for en in ([1] * 10, [0] * 10):
        out.append(w_case(en, 'gpt-5', empty, r))
        out.append(w_case(en, '', empty, r))
    for e in range(10):
        for where in ('models', 'account', 'account-nomodels', 'both', 'near'):
            views = [{'models': [], 'accounts': []} for _ in range(10)]
            if where == 'models':
                views[e] = {'models': ['opus', 'gpt-5'], 'accounts': None}
            elif where == 'account':
                views[e] = {'models': None, 'accounts': [None, ['x', 'gpt-5']]}
            elif where == 'account-nomodels':
                views[e] = {'models': ['opus'], 'accounts': [None, []]}
            elif where == 'both':
                views[e] = {'models': ['gpt-5'], 'accounts': [['gpt-5']]}
            else:
                views[e] = {'models': ['GPT-5', 'gpt-5 '], 'accounts': [['gpt-5.1', 'gpt-']]}
            for en in ([1] * 10, [int(k == e) for k in range(10)], [int(k != e) for k in range(10)]):
                out.append(w_case(en, 'gpt-5', views, r))
    # every engine has it: the result is exactly the enabled engines
    full = [{'models': ['gpt-5'], 'accounts': None}] * 10
    for en in ENABLED_PINS:
        out.append(w_case(en, 'gpt-5', full, r))
    return out


def r_w(r):
    model = r.choice(MODELS)
    return w_case(r_enabled(r), model, [r_view(r, model) for _ in range(10)], r)


KINDS = ['api-key', 'bedrock', 'chatgpt', 'claude', 'grok', 'other', 'none', 'API-KEY', 'api-key ', 'apikey', 'bedrock\x00',
         'Bedrock', '']
REMOVED = ['absent', 'nologin', True, False, 'true', 1, None]   # engineLogins[id] missing / no removed field / the value
STATES = ['ready', 'login-needed', 'missing', 'error']
EXTRA_PROVIDER = [None, '', 'openrouter', 'p']
EXTRA_INVALID = [None, True, False, 1, '']
AUTH = [None] + KINDS


def kind_code(k):
    """host: view.account?.kind / deps.authKind(..) -> 3 absent (None), 1 'api-key', 2 'bedrock' (exact), 0 other"""
    return 3 if k is None else 1 if k == 'api-key' else 2 if k == 'bedrock' else 0


def a_engine(kind, limits, removed, state, avail, ready, extras):
    """kind: None = no account; extras: [(provider, providerInvalid, authKind)]"""
    return {'kind': kind, 'limits': limits, 'removed': removed, 'state': state, 'avail': avail, 'ready': ready,
            'extras': extras}


def a_case(enabled, engines, logins_absent=False):
    return {'p': 'A', 'enabled': enabled, 'loginsAbsent': logins_absent, 'engines': engines}


def a_pins():
    out = []
    plain = a_engine(None, 1, 'absent', 'ready', 1, 1, [])
    for kind in [None] + KINDS:
        for limits in (0, 1):
            for removed in REMOVED:
                for ready in (0, 1):
                    e = a_engine(kind, limits, removed, 'login-needed', 1, ready, [])
                    out.append(a_case([1] * 10, [e] + [plain] * 9))
    for p in EXTRA_PROVIDER:
        for pi in EXTRA_INVALID:
            for ak in AUTH:
                for limits in (0, 1):
                    e = a_engine('chatgpt', limits, 'absent', 'ready', 1, 1, [(p, pi, ak), (None, None, None)])
                    out.append(a_case([1] * 10, [plain] * 3 + [e] + [plain] * 6))
    removed_all = [a_engine('claude', 1, True, 'ready', 1, 1, [(None, None, None)])] * 10
    for en in ENABLED_PINS:
        out.append(a_case(en, removed_all))
        out.append(a_case(en, removed_all, logins_absent=True))
    return out


def r_a(r):
    engines = [a_engine(r.choice([None] + KINDS), int(r.random() < 0.7), r.choice(REMOVED), r.choice(STATES),
                        int(r.random() < 0.7), int(r.random() < 0.6),
                        [(r.choice(EXTRA_PROVIDER), r.choice(EXTRA_INVALID), r.choice(AUTH)) for _ in range(r.choice([0, 0, 1, 2, 4]))])
               for _ in range(10)]
    return a_case(r_enabled(r), engines, logins_absent=r.random() < 0.1)


ENGINE_NAMES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
# account engine strings that are no engine: the host has no `Engine` for them and passes no row
OTHER_ENGINES = ['none', '', 'Codex', 'codex ', 'unknown']


def d_case(enabled, accounts):
    """accounts: the engine string of every extra account"""
    return {'p': 'D', 'enabled': enabled, 'accounts': accounts}


def r_d(r):
    enabled = r_enabled(r)
    off = [n for k, n in enumerate(ENGINE_NAMES) if not enabled[k]]
    pool = off + OTHER_ENGINES if off and r.random() < 0.4 else ENGINE_NAMES * 3 + OTHER_ENGINES
    return d_case(enabled, [r.choice(pool) for _ in range(r.choice([0, 1, 1, 2, 3, 6, 20]))])


def fixed_cases():
    """LMAPWXWY-T1: inputs the random generators rarely make"""
    r = random.Random(13)
    out = []
    # U+0000-U+001F in the model, in model ids and in account kind / auth strings
    for k in range(32):
        ch = chr(k)
        for model in (ch, 'gpt-5' + ch, ch + 'gpt-5'):
            views = [{'models': [], 'accounts': []} for _ in range(10)]
            views[k % 10] = {'models': [model], 'accounts': None}
            views[(k + 3) % 10] = {'models': None, 'accounts': [[model]]}
            views[(k + 5) % 10] = {'models': ['gpt-5', ''], 'accounts': [['gpt-5' + chr((k + 1) % 32)]]}
            out.append(w_case([1] * 10, model, views, r))
        for kind in (ch, 'api-key' + ch, ch + 'bedrock'):
            e = a_engine(kind, 1, 'absent', 'ready', 1, 1, [(None, None, kind)])
            out.append(a_case([1] * 10, [e] * 10))
    # empty model against empty ids / no rows; empty rows with non-empty account rows and the reverse
    for views in ([{'models': [''], 'accounts': None}] * 10, [{'models': [], 'accounts': [['']]}] * 10,
                  [{'models': [], 'accounts': []}] * 10):
        for en in ENABLED_PINS:
            out.append(w_case(en, '', views, r))
    # D: no accounts; accounts only on disabled engines; each engine alone with one account per engine; duplicates
    for en in ENABLED_PINS:
        out.append(d_case(en, []))
        out.append(d_case(en, [n for k, n in enumerate(ENGINE_NAMES) if not en[k]]))
        out.append(d_case(en, ENGINE_NAMES))
        out.append(d_case(en, OTHER_ENGINES))
    for e in range(10):
        alone = [int(k == e) for k in range(10)]
        for a in range(10):
            out.append(d_case(alone, [ENGINE_NAMES[a]]))
        out.append(d_case(alone, [ENGINE_NAMES[(e + 1) % 10]] * 3 + [ENGINE_NAMES[e]] * 2))
    # no extra accounts anywhere
    for limits in (0, 1):
        out.append(a_case([1] * 10, [a_engine(None, limits, 'absent', 'ready', 1, 1, [])] * 10))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'T', 'enabled': en} for en in ENABLED_PINS]
    fixed = fixed_cases()
    cases += w_pins() + a_pins() + fixed
    print(f'cases: {len(cases)} fixed ({len(fixed)} added by LMAP-AAP) + {args.random} random')
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'T', 'enabled': r_enabled(r)})
        elif k < 0.3:
            cases.append(r_d(r))
        elif k < 0.65:
            cases.append(r_w(r))
        else:
            cases.append(r_a(r))
    return cases


def flags(en):
    return ''.join(str(x) for x in en)


def harness_line(cs):
    """the host side: the flags / kinds it passes (removed `=== true`, provider / providerInvalid truthiness,
    kinds from exact strings, an account engine that is no engine dropped)"""
    p = cs['p']
    if p == 'T':
        return f"T {flags(cs['enabled'])}"
    if p == 'W':
        rows = lambda rs: '/'.join(f'{e}:{x}' for e, x in rs) or '-'
        return f"W {flags(cs['enabled'])} {cs['model']} {rows(cs['mrows'])} {rows(cs['arows'])}"
    if p == 'D':
        known = ','.join(str(ENGINE_NAMES.index(x)) for x in cs['accounts'] if x in ENGINE_NAMES) or '-'
        return f"D {flags(cs['enabled'])} {known}"
    if p == 'A':
        parts = []
        for e in cs['engines']:
            removed = int(not cs['loginsAbsent'] and e['removed'] is True)
            extras = ','.join(f"{int(bool(pv))}.{int(bool(pi))}.{kind_code(ak)}" for pv, pi, ak in e['extras']) or '-'
            parts.append(f"{kind_code(e['kind'])}:{e['limits']}:{removed}:{e['state']}:{e['avail']}:{e['ready']}:{extras}")
        return f"A {flags(cs['enabled'])} {'/'.join(parts)}"
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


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
        extra, err = g.build_llvm_objects(sol['ll'], 'aitgtin', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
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


def run_cases(cases, expect):
    failed = False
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
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
FIRST_WALK = 'if want[e] && !found[e] && string_eq(id, model) {\n      found[e] = true;\n    }\n    i = i + 1;'
MUTANTS = [
    ('target_enabled', 'if !retired && enabled_at(enabled, e) {', 'if !retired && !enabled_at(enabled, e) {'),
    ('want_skip', FIRST_WALK, FIRST_WALK.replace('want[e] && ', '')),
    ('model_eq', FIRST_WALK, FIRST_WALK.replace('string_eq(id, model)', 'len(id) == len(model)')),
    ('model_never', FIRST_WALK, FIRST_WALK.replace('found[e] = true', 'found[e] = false')),
    ('account_skip', 'while j < len(account_rows)\n', 'while j < 0\n'),
    ('out_want', '    if found[k] {', '    if want[k] {'),
    ('metered_bedrock', 'return k != AuthKind::Other;', 'return k == AuthKind::ApiKey;'),
    ('limits_removed', 'limits_applicable: limits_on && !metered && !removed,', 'limits_applicable: limits_on && !metered,'),
    ('ready_off', 'ready_off: removed }', 'ready_off: false }'),
    ('extra_limits_on', 'move out, limits_on && !a.provider', 'move out, !a.provider'),
    ('extra_invalid', '&& !a.provider_invalid && !is_metered(a.auth)', '&& !is_metered(a.auth)'),
    ('extra_metered', '&& !a.provider_invalid && !is_metered(a.auth)', '&& !a.provider_invalid'),
    ('delegable_never', '{\n      return true;\n    }\n    i = i + 1;', '{\n      return false;\n    }\n    i = i + 1;'),
    ('delegable_any_engine', 'if want[engine_pos(a.engine)] {', 'if engine_pos(a.engine) < 10 {'),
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
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one call of a lane, and the max RSS (KB) of that process"""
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
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (smoke; hand and Pruv alternating, median ns per call over {args.rounds} rounds; '
              f'ratio = Pruv / hand; Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<10} n={n:<7} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body_ in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body_.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^([ \t]*)(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index(f'\n{m.group(1)}}}\n', m.start())]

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
