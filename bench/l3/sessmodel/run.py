"""LMAP-FC runner: generated cases (boundaries + random) judged by Node on the Lair source at 67a8cfa4, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (L/M) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '67a8cfa4'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--mutants', help='comma list of mutant names (default all); lets lanes split the list')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='L,M', help='perf cells: L speed_pick, M model_change')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sessmodel.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# contracts.ts 472-473 (ENGINE_IDS, ACP_ENGINE_IDS), engines.ts 7-9 (isAcpEngine), session-model.ts 37-62 (speedsOf,
# keepSpeed, explicitSpeed, assertTemporaryEngine), 64-107 (setSessionModel), 109-122 (setSessionEffort), 124-137
# (setSessionSpeed). Types sit in type positions only and are stripped. PRELUDE stubs what session-model.ts imports
# (wire, WireError, assertEngineOn: texts and the settings table, not ported); each stub tags its error with a key.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
SM = 'src/backend/requests/session-model.ts'
PIECES = [
    (CONTRACTS, "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (CONTRACTS, "export const ACP_ENGINE_IDS: readonly AcpEngineId[] = ['opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (ENGINES, '''export function isAcpEngine(id: string): id is AcpEngineId {
  return (ACP_ENGINE_IDS as readonly string[]).includes(id);
}'''),
    (SM, '''/**
 * 그 모델이 알린 속도 등급. 고른 계정 자신의 목록에서만 찾는다. 추가 계정이 목록을 알리지 않았으면 기본 계정 목록으로 내려가지 않고 없음이다
 * (3절 필수3, 생각 강도 찾기의 계정→엔진 내려가기와 다르다).
 */
export function speedsOf(lists: SpeedLists, engine: EngineId, model: string, account: string | undefined): EngineSpeed[] | undefined {
  const models = account ? lists.accountModels(account) : lists.engineModels(engine);
  return models?.find(item => item.id === model)?.speeds;
}

/** 지금 속도가 그 모델(계정)의 등급에 있으면 그대로, 없으면 null(엔진 기본). 모델·계정을 바꿀 때와 실행 시작 때 쓴다(D4). */
export function keepSpeed(lists: SpeedLists, engine: EngineId, model: string, speed: string | null | undefined, account: string | undefined): string | null {
  return speed && speedsOf(lists, engine, model, account)?.some(item => item.id === speed) ? speed : null;
}

/** 명시한 속도(문자열)가 그 모델(계정)의 등급에 없으면 거절한다. null·없음은 엔진 기본이다. */
export function explicitSpeed(lists: SpeedLists, engine: EngineId, model: string, speed: string | null | undefined, account: string | undefined): string | null {
  const kept = keepSpeed(lists, engine, model, speed, account);
  if (typeof speed === 'string' && !kept) throw new WireError(wire('wireWork.request.speedUnsupported'));
  return kept;
}

/** 임시 대화가 쓸 수 없는 엔진이면 던진다(로컬 모델 연결이 계정을 만들기 전에 같은 거절을 먼저 낸다). */
export function assertTemporaryEngine(session: Session, engine: EngineId): void {
  if (session.temporary && isAcpEngine(engine)) throw new WireError(wire('wireWork.request.temporaryAcp'));
  if (session.temporary && engine === 'grok') throw new WireError(wire('wireWork.request.temporaryGrok'));
}'''),
    (SM, '''/** 만든 대화의 엔진·모델·계정을 바꾼다(docs/notes/engine-switch-2026-09-24.md 1번). */
export function setSessionModel(deps: SessionModelDeps, session: Session, request: Extract<AppRequest, { kind: 'set-session-model' }>): Snapshot {
  const engine = request.engine ?? session.engine;
  // 다른 엔진으로 바꾸는 선택만 켜진 엔진에서 고른다. 지금 쓰는 엔진 안에서 모델·계정을 바꾸는 것은 그 엔진이 꺼져 있어도 된다(설계 6번).
  if (request.engine && request.engine !== (session.engine ?? 'codex')) assertEngineOn(request.engine, deps.engineEnabled());
  assertTemporaryEngine(session, engine ?? 'codex');
  // 계정은 엔진마다 따로다. 엔진을 바꾸면서 계정을 말하지 않으면 기본 계정이다(docs/notes/accounts-2026-09-26.md 9번).
  const account = request.account !== undefined ? request.account ?? undefined : engine !== session.engine ? undefined : session.account;
  if (account) {
    deps.assertPickable(account);
    if (deps.accountEngine(account) !== (engine ?? 'codex')) throw new WireError(wire('wireEngine.account.notFound'), '고른 계정을 찾을 수 없어. 계정 목록을 다시 열어 골라 줘.');
  } else if (!session.runAs && (engine !== session.engine || request.account === null)) deps.assertEngineLogin(engine ?? 'codex');
  // 강도를 명시했으면 null 또는 새 모델(바뀐 계정 기준) 단계 안의 값만 받는다. 아니면 모델·계정도 저장하지 않고 거절한다(폰 지시서 4.2).
  // 말하지 않았으면 새 모델이 지금 강도를 지원할 때만 유지하고 아니면 엔진 기본으로 되돌린다(docs/notes/effort-approval-2026-10-01.md 1.2).
  const effort = request.effort !== undefined
    ? deps.explicitEffort(engine ?? 'codex', request.model, request.effort, account, true)
    : deps.keepEffort(engine ?? 'codex', request.model, session.effort, account);
  // 속도도 새 모델(새 계정 자신의 목록)이 지금 등급을 알릴 때만 유지하고 아니면 지운다(D4).
  const speed = keepSpeed(deps, engine ?? 'codex', request.model, session.speed, account);
  if (session.model === request.model && engine === session.engine && account === session.account && (session.effort ?? null) === effort
    && (session.speed ?? null) === speed) return deps.snapshot(session.id);
  const next = session.recovery ? structuredClone(session) : { ...session };
  next.model = request.model;
  if (effort) next.effort = effort; else delete next.effort;
  if (speed) next.speed = speed; else delete next.speed;
  if (engine) next.engine = engine;
  if (session.settingsAssistant) next.mode = deps.assistantMode(engine ?? 'codex');
  if (account) next.account = account; else delete next.account;
  // 대화의 모델·계정을 바꾸면 이어 가기 예약은 지운다(같은 문서 R8·논쟁 필수 9).
  deps.invalidatePlanning(session.id);
  deps.cancelRecoveryIn(next);
  if (session.recovery) deps.save(next); else deps.saveHead(next);
  if (!next.recovery && session.recovery) deps.forgetRecovery(session, next);
  // 지금 실행은 시작 때 고정한 엔진·모델로 계속 돌고, 바꾼 선택은 다음 요청부터 쓴다. 다른 엔진이면 그때 인계 글을 붙인다
  // (docs/notes/claude-engine-2026-09-24.md 9번, docs/notes/engine-switch-2026-09-24.md 1·3번).
  session.model = request.model;
  if (effort) session.effort = effort; else delete session.effort;
  if (speed) session.speed = speed; else delete session.speed;
  if (engine) session.engine = engine;
  if (session.settingsAssistant) session.mode = next.mode;
  if (account) session.account = account; else delete session.account;
  deps.changed();
  return deps.snapshot(session.id);
}'''),
    (SM, '''/** 다음 요청의 생각 강도. null 이면 엔진 기본이다(docs/notes/effort-approval-2026-10-01.md 1.2). */
export function setSessionEffort(deps: SessionModelDeps, session: Session, request: Extract<AppRequest, { kind: 'set-session-effort' }>): Snapshot {
  const engine = deps.engineOf(session);
  const effort = engine ? deps.keepEffort(engine, session.model, request.effort, session.account) : null;
  if (request.effort && !effort) throw new WireError(wire('wireRequests.service.effortUnsupported'), '이 모델은 그 effort를 지원하지 않아.');
  if ((session.effort ?? null) === effort) return deps.snapshot(session.id);
  const next = { ...session };
  if (effort) next.effort = effort; else delete next.effort;
  deps.saveHead(next);
  // 지금 실행은 시작 때 고정한 강도로 끝나고, 바꾼 값은 다음 요청부터 쓴다.
  if (effort) session.effort = effort; else delete session.effort;
  deps.changed();
  return deps.snapshot(session.id);
}'''),
    (SM, '''/** 다음 요청의 속도 등급. null 이면 지우고(엔진 기본), 값이면 지금 모델(고른 계정)이 알린 등급일 때만 저장한다(D5). */
export function setSessionSpeed(deps: SessionModelDeps, session: Session, request: Extract<AppRequest, { kind: 'set-session-speed' }>): Snapshot {
  const engine = deps.engineOf(session);
  if (request.speed !== null && !engine) throw new WireError(wire('wireWork.request.speedUnsupported'));
  const speed = engine ? explicitSpeed(deps, engine, session.model, request.speed, session.account) : null;
  if ((session.speed ?? null) === speed) return deps.snapshot(session.id);
  const next = { ...session };
  if (speed) next.speed = speed; else delete next.speed;
  deps.saveHead(next);
  // 지금 실행은 시작 때 고정한 속도로 끝나고, 바꾼 값은 다음 요청부터 쓴다.
  if (speed) session.speed = speed; else delete session.speed;
  deps.changed();
  return deps.snapshot(session.id);
}'''),
]
PRELUDE = '''const wire = (key) => ({ key });
export class WireError extends Error { constructor(w, text) { super(text ?? w.key); this.w = w; } }
function assertEngineOn(engine, enabled) { if (!enabled[engine]) throw new WireError({ key: 'engineOff' }); }'''


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the stub prelude, then the judged lines as of LAIR_COMMIT (no spec.ts: the port has no known difference)"""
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
    (dst / 'lair.ts').write_text(PRELUDE + '\n\n' + '\n\n'.join(w for _, w in PIECES) + '\n')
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


def gen_cases():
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
        extra, err = g.build_llvm_objects(sol['ll'], 'sessmodel', str(out))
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


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('acp_table', 'let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];', 'let codes: [i64; 6] = [4, 5, 6, 7, 8, 8];'),
    ('temp_grok', 'if temporary != 0 && engine == GROK {', 'if engine == GROK {'),
    ('refusal_order', 'if refusal == 0 {\n    refusal = temporary_engine(temporary, target);', 'if true {\n    refusal = temporary_engine(temporary, target);'),
    ('engine_on_default', 'req_engine != eng_or_codex(sess_engine) && engine_on == 0', 'req_engine != sess_engine && engine_on == 0'),
    ('account_null', 'if req_acct_kind == K_TEXT {\n      return 1;', 'if req_acct_kind != K_UNDEF {\n      return 1;'),
    ('switch_keeps_account', 'if engine != sess_engine {\n    return 0;', 'if engine != engine {\n    return 0;'),
    ('empty_account', 'return len(req_acct) > 0;', 'return true;'),
    ('same_account_kept', 'if src == 2 {\n    return true;', 'if src == 2 {\n    return sess_has_acct != 0;'),
    ('login_null', '(engine != sess_engine || req_acct_kind == K_NULL) && login_ok == 0', '(engine != sess_engine) && login_ok == 0'),
    ('speed_region', 'end = mend[m];\n  }\n  let mut skind', 'end = len(speed_ids);\n  }\n  let mut skind'),
    ('same_speed', 'let same_speed: bool = speed >= 0 || sess_has_speed == 0;', 'let same_speed: bool = true;'),
    ('effort_empty_set', 'if eff_kind == E_TEXT && len(eff) > 0 {\n    eff_set = 1;', 'if eff_kind == E_TEXT {\n    eff_set = 1;'),
    ('mode_engine', 'mode = target;', 'mode = engine;'),
    ('effort_refuse_empty', 'if truthy(req_has, req_effort) && !(set && len(ans) > 0)', 'if req_has != 0 && !(set && len(ans) > 0)'),
    ('speed_null_no_engine', 'if req_kind != K_NULL && has_engine == 0', 'if req_kind == K_TEXT && has_engine == 0'),
    ('keep_empty_speed', 'if kind != K_TEXT || len(speed) == 0 || start < 0', 'if kind != K_TEXT || start < 0'),
    ('explicit_null', 'if kind == K_TEXT && kept < 0 {\n    return -2;', 'if kind != K_UNDEF && kept < 0 {\n    return -2;'),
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
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / (f'mutants-{pick[0]}.json' if pick else 'mutants.json')).write_text(json.dumps(results, indent=1))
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
                print(f"  {lane[:-5]:<13} {n} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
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
