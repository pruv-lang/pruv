"""LMAP-DP runner: generated cases (boundaries + random) judged by Node on the Lair source at 2b94c19e, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '2b94c19e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='1000,100000', help='perf cells: model ids / extra accounts (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/aitgtin.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# contracts.ts 472 (ENGINE_IDS), 475 (RETIRED_ENGINE_IDS), 478 (RETIRED_ENGINE_LABELS) and 480 (ENGINE_LABELS, read by
# aiTargetEngines), engines.ts 4-6 (isRetiredEngine), role-policy-resolve.ts 134 (DEFAULT_ACCOUNT), ai-targets-input.ts
# 26-70 (targetEngineIds, enginesWithModel, aiTargetEngines). Types sit in type positions only and are stripped.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
RPR = 'src/backend/role-policy-resolve.ts'
ATI = 'src/backend/ai-targets-input.ts'
PIECES = [
    (CONTRACTS, "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (CONTRACTS, 'export const RETIRED_ENGINE_IDS: readonly RetiredEngineId[] = [];'),
    (CONTRACTS, "export const RETIRED_ENGINE_LABELS: Record<RetiredEngineId, string> = { none: '' };"),
    (CONTRACTS, "export const ENGINE_LABELS: Record<EngineId, string> = { codex: 'Codex', claude: 'Claude', grok: 'Grok', agy: 'Antigravity', opencode: 'OpenCode', kiro: 'Kiro', qwen: 'Qwen Code', gemini: 'Gemini CLI', copilot: 'GitHub Copilot', cursor: 'Cursor', ...RETIRED_ENGINE_LABELS } as Record<EngineId, string>;"),
    (ENGINES, '''export function isRetiredEngine(id: unknown): id is RetiredEngineId {
  return typeof id === 'string' && (RETIRED_ENGINE_IDS as readonly string[]).includes(id);
}'''),
    (RPR, "export const DEFAULT_ACCOUNT = 'default';"),
    (ATI, '''/** ai_targets 가 대상으로 삼는 엔진 번호: 켜져 있고 퇴역하지 않은 엔진(ENGINE_IDS 순서). */
export function targetEngineIds(enabled: EngineEnabled): EngineId[] {
  return ENGINE_IDS.filter(id => !isRetiredEngine(id) && enabled[id]);
}

/** 그 모델 번호를 엔진 모델 목록이나 계정 모델 목록에 가진 대상 엔진(ENGINE_IDS 순서). aiTargetEngines 가 쓰는 자료와 같은 칸을 읽는다. */
export function enginesWithModel(views: Record<EngineId, EngineInfo>, enabled: EngineEnabled, model: string): EngineId[] {
  return targetEngineIds(enabled).filter(id => (views[id].models ?? []).some(item => item.id === model)
    || (views[id].accounts ?? []).some(account => (account.models ?? []).some(item => item.id === model)));
}

/** 켜진 엔진마다 ai_targets 엔진 입력 하나를 만든다. */
export function aiTargetEngines(deps: AiTargetEnginesDeps): AiTargetsEngineInput[] {
  const { views, context, defaultName, limitedTargets } = deps;
  return targetEngineIds(deps.enabled).map((id): AiTargetsEngineInput => {
    const view = views[id];
    const metered = view.account?.kind === 'api-key' || view.account?.kind === 'bedrock';
    const limitsOn = deps.readsLimits(id);
    const models = view.models ?? [];
    // 제거한 엔진 로그인 행은 removed 로 싣고 준비 안 됨으로 둔다. 한도는 갱신하지 않는다(docs/notes/settings-accounts-2026-10-08.md 3번 S3).
    const removed = deps.engineLogins?.[id]?.removed === true;
    const defaultPolicy = deps.policyOf(context, id, undefined, models, view.defaultModel);
    const defaultAccount: AiTargetsAccountInput = { id: DEFAULT_ACCOUNT, name: deps.loginName(id) ?? defaultName, kind: 'default', state: removed ? 'removed' : view.state, available: removed ? false : view.available,
      ...(view.account?.plan ? { plan: view.account.plan } : {}), limits: view.limits, limitsApplicable: limitsOn && !metered && !removed,
      ...(view.limitResetsAt ? { limitResetsAt: view.limitResetsAt } : {}),
      ...(deps.engineLogins?.[id]?.creditUse ? { creditUse: true } : {}),
      policy: removed ? { ...defaultPolicy, ready: false, readyReason: 'engine-login-removed' } : defaultPolicy,
      ...(limitedTargets ? { modelAllow: deps.modelAllowOf(id, undefined, models) } : {}) };
    const extra = (view.accounts ?? []).map((account): AiTargetsAccountInput => ({ id: account.id, name: account.name, kind: account.provider ? 'provider' : 'extra',
      state: account.state, available: account.available, ...(account.authBusy ? { authBusy: true } : {}), ...(account.hasKey !== undefined ? { hasKey: account.hasKey } : {}),
      ...(account.plan ? { plan: account.plan } : {}), ...(account.models?.length ? { models: account.models } : {}), limits: account.limits,
      // 감사 1 고침 D3: 기본 계정처럼 실제 인증 종류(API 키·Bedrock)도 본다.
      limitsApplicable: limitsOn && !account.provider && !account.providerInvalid
        && deps.authKind(account.id) !== 'api-key' && deps.authKind(account.id) !== 'bedrock',
      ...(account.limitResetsAt ? { limitResetsAt: account.limitResetsAt } : {}),
      ...(account.creditUse ? { creditUse: true } : {}),
      policy: deps.policyOf(context, id, account.id, account.models?.length ? account.models : models, view.defaultModel),
      ...(limitedTargets ? { modelAllow: deps.modelAllowOf(id, account.id, account.models?.length ? account.models : models) } : {}) }));
    return { id, label: ENGINE_LABELS[id], state: view.state, available: view.available, ...(view.checkedAt ? { checkedAt: view.checkedAt } : {}),
      ...(view.defaultModel ? { defaultModel: view.defaultModel } : {}), ...(view.capabilities ? { capabilities: view.capabilities } : {}),
      models, accounts: [defaultAccount, ...extra],
      // engineViews 는 상태 목록(엔진이 알린 것·저장 목록)이 없을 때만 fallbackModels 를 채운다. 같은 조건으로 가르고, 저장 목록이면 saved 다.
      ...deps.modelsSourceOf(id) };
  });
}'''),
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
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    (dst / 'lair.ts').write_text('\n\n'.join(w for _, w in PIECES) + '\n')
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
    """host: view.account?.kind / deps.authKind(..) -> 0 other or absent, 1 'api-key', 2 'bedrock' (exact)"""
    return 1 if k == 'api-key' else 2 if k == 'bedrock' else 0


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


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'T', 'enabled': en} for en in ENABLED_PINS]
    cases += w_pins() + a_pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'T', 'enabled': r_enabled(r)})
        elif k < 0.55:
            cases.append(r_w(r))
        else:
            cases.append(r_a(r))
    return cases


def flags(en):
    return ''.join(str(x) for x in en)


def harness_line(cs):
    """the host side: the flags / codes it passes (removed `=== true`, provider / providerInvalid truthiness,
    kind codes from exact strings)"""
    p = cs['p']
    if p == 'T':
        return f"T {flags(cs['enabled'])}"
    if p == 'W':
        rows = lambda rs: '/'.join(f'{e}:{x}' for e, x in rs) or '-'
        return f"W {flags(cs['enabled'])} {cs['model']} {rows(cs['mrows'])} {rows(cs['arows'])}"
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


OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }'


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
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
MUTANTS = [
    ('target_enabled', 'if retired_index(true, names[k]) < 0 && enabled[k] != 0 {', 'if retired_index(true, names[k]) < 0 && enabled[k] == 0 {'),
    ('want_skip', 'if want[e] && !found[e] && string_eq(vec_get::<String>(model_ids, i), model)',
     'if !found[e] && string_eq(vec_get::<String>(model_ids, i), model)'),
    ('model_eq', 'string_eq(vec_get::<String>(model_ids, i), model)', 'len(vec_get::<String>(model_ids, i)) == len(model)'),
    ('model_never', '      found[e] = true;\n    }\n    i = i + 1;', '      found[e] = false;\n    }\n    i = i + 1;'),
    ('account_skip', 'while j < len(account_model_ids)\n', 'while j < 0\n'),
    ('out_want', '    if found[k] {', '    if want[k] {'),
    ('metered_bedrock', 'let metered: bool = account_kind == KIND_API_KEY || account_kind == KIND_BEDROCK;',
     'let metered: bool = account_kind == KIND_API_KEY;'),
    ('limits_removed', 'if limits_on != 0 && !metered && removed == 0 {', 'if limits_on != 0 && !metered {'),
    ('ready_bit', 'f = f + 4 + 8;', 'f = f + 4;'),
    ('extra_limits_on', 'if limits_on != 0 && provider[i] == 0', 'if provider[i] == 0'),
    ('extra_invalid', 'provider[i] == 0 && provider_invalid[i] == 0 && a', 'provider[i] == 0 && a'),
    ('extra_bedrock', 'a != KIND_API_KEY && a != KIND_BEDROCK {', 'a != KIND_API_KEY {'),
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
        print(f'\nrs/{backend} perf (smoke, loaded; hand and Pruv alternating, median ns per call over {args.rounds} '
              f'rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<7} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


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
