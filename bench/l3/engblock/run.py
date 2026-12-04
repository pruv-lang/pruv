"""LMAP-DU runner: generated cases (boundaries + random) judged by Node on the Lair source at 74dc1179, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '74dc1179'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='1000,100000', help='perf cells: turns (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/engblock.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# contracts.ts 472-473 (ENGINE_IDS, ACP_ENGINE_IDS), engines.ts 7-9 (isAcpEngine), engine-blocked.ts 9-13
# (terminalLoginCommand) and 23-39 (engineBlockedError), engine-active-count.ts 19-35 (engineRunCount). Types sit in
# type positions only and are stripped. PRELUDE stubs what engine-blocked.ts imports or defines beside the judged lines
# (texts and module state, not ported): each stub tags its result so judge.mjs reads the verdict.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
BLOCKED = 'src/backend/engine-blocked.ts'
COUNT = 'src/backend/engine-active-count.ts'
PIECES = [
    (CONTRACTS, "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (CONTRACTS, "export const ACP_ENGINE_IDS: readonly AcpEngineId[] = ['opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (ENGINES, '''export function isAcpEngine(id: string): id is AcpEngineId {
  return (ACP_ENGINE_IDS as readonly string[]).includes(id);
}'''),
    (BLOCKED, '''/** 터미널에서 로그인하는 엔진의 명령. ACP 는 엔진 상태가 알린 명령이 먼저이고 없으면 그 엔진 정의의 명령이다. */
function terminalLoginCommand(id: EngineId, info: EngineInfo): string {
  if (isAcpEngine(id)) return info.loginCommand ?? AGENTS[id].loginCommand;
  return id === 'codex' ? 'codex login' : id === 'claude' ? 'claude' : id;
}'''),
    (BLOCKED, '''/** 엔진이 막힌 까닭의 거절 오류. 설치 중이면 installingError, 로그인 필요면 다국어 키를 실은 WireError, 나머지는 지금 문장 그대로. */
export function engineBlockedError(id: EngineId, info: EngineInfo, appLogin: boolean): Error {
  if (engineInstallOnlyJob(id)) return installingError(id);
  const label = ENGINE_LABELS[id];
  // 지정한 경로가 실패한 때는 설치가 아니라 그 경로와 되돌리기 안내를 보인다.
  if (info.locate?.explicitUnusable) return detailNotSentError(info);
  if (info.state === 'missing') {
    const text = `${withJosa(label, '을/를')} 찾지 못해 보내지 않았어. 설치한 뒤 설정에서 다시 확인해 줘. (${info.detail})`;
    if (!info.detailI18n) return new Error(text);
    return new WireError(wire('wireEngine.blocked.missing', { subject: withJosa(label, '을/를'), ...{ name: label }, detail: wireLocal(info.detailI18n, info.detail, 'ko'), ...{ detailEn: wireLocal(info.detailI18n, info.detail, 'en') } }), text);
  }
  if (info.state === 'login-required') {
    if (appLogin) return new WireError(id === 'grok' ? wire('wireEngine.blocked.loginGrok') : wire('wireEngine.blocked.loginInApp', { name: label }));
    return new WireError(wire('wireEngine.blocked.loginTerminal', { name: label, command: terminalLoginCommand(id, info) }));
  }
  return detailNotSentError(info);
}'''),
    (COUNT, '''/** 그 엔진으로 도는 요청 수와, 그 엔진을 쓰는 도는 위임 수(작업자를 띄우기 전 준비 중이라 자식 수에 안 잡히는 것 포함)를 더한 값.
 *  위임 엔진은 기록에서 읽는다. 한도 넘김은 기록(조사·생성은 위임의 엔진, 쓰기는 후보마다의 엔진)을 새 대상으로 바꾸므로 지금 엔진을 따라간다. 명령 위임은 엔진이 없다. */
export function engineRunCount<S extends CountSession>(engine: EngineId, deps: EngineRunCountDeps<S>): number {
  let count = 0;
  for (const [sessionId, run] of deps.active) {
    const session = deps.session(sessionId);
    const turn = run.turnId ? session?.turns.find(item => item.id === run.turnId) : undefined;
    if ((turn?.execution?.engine ?? (session ? deps.engineOf(session) : undefined)) === engine) count += 1;
  }
  for (const [id, run] of deps.delegations) {
    const item = deps.session(run.sessionId)?.delegations?.find(entry => entry.id === id);
    if (!item) continue;
    const engines = item.write ? item.write.attempts.filter(attempt => attempt.status === 'preparing' || attempt.status === 'running').map(attempt => attempt.engine) : [item.engine];
    if (engines.includes(engine)) count += 1;
  }
  return count;
}'''),
]
# AGENTS[id].loginCommand: src/backend/acp/agents.ts 146, 199, 218, 246, 262, 272 at 74dc1179 (host data; harness.rs has
# the same strings, so the judged part is which source the command comes from).
PRELUDE = '''export const CASE = { inst: null };
const AGENTS = { opencode: { loginCommand: 'opencode auth login' }, kiro: { loginCommand: 'kiro-cli login' }, qwen: { loginCommand: 'qwen' },
  gemini: { loginCommand: 'gemini' }, copilot: { loginCommand: 'copilot login' }, cursor: { loginCommand: 'cursor-agent login' } };
const ENGINE_LABELS = new Proxy({}, { get: (_, k) => String(k) });
const withJosa = (label, josa) => label + josa;
const wire = (key, args) => ({ key, args });
const wireLocal = () => 'x';
export class WireError extends Error { constructor(w, text) { super(text ?? w.key); this.w = w; } }
const engineInstallOnlyJob = () => CASE.inst;
const installingError = () => ({ verdict: 0 });
const detailNotSentError = () => ({ verdict: 1 });'''
EPILOGUE = 'export { terminalLoginCommand };'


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
    (dst / 'lair.ts').write_text(PRELUDE + '\n\n' + '\n\n'.join(w for _, w in PIECES) + '\n\n' + EPILOGUE + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


STATES = ['checking', 'ready', 'missing', 'unsupported-version', 'login-required', 'usage-limit', 'unknown']
STATUSES = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'preparing']
# reported loginCommand: None = no field, 'NULL' = null, else hex of the text ('' the empty text, which `??` keeps)
REPORTED = [None, 'NULL', hx(''), hx('my-cli login'), hx('로그인 해 줘')]
INST = [None, {'id': 'job'}]
LOCATE = [None, {}, {'explicitUnusable': True}, {'explicitUnusable': False}]


def has_rep(rep):
    return int(rep is not None and rep != 'NULL')


def rep_text(rep):
    return '-' if not has_rep(rep) or rep == '' else rep


def l_cases():
    return [{'p': 'L', 'e': e, 'rep': rep} for e in range(10) for rep in REPORTED]


def b_cases():
    return [{'p': 'B', 'e': e, 'inst': inst, 'locate': loc, 'state': st, 'app': app, 'rep': rep, 'i18n': i18n}
            for e in range(10) for inst in INST for loc in LOCATE for st in STATES for app in (False, True)
            for rep in (None, 'NULL', hx('x login')) for i18n in (False, True)]


TIDS = ['t1', 't2', 't3', '', 'T1', 't1 ', '턴', 't1\x00']
DIDS = ['d1', 'd2', 'd3', '']


def r_case(r, engines):
    """sessions s0..s{n-1}; runs and delegation runs may name a missing session 'sx'"""
    sessions = []
    for _ in range(r.choice([0, 1, 2, 3, 4])):
        turns = [(r.choice(TIDS), r.choice(['noexec', None] + engines * 2)) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]
        delegs = None if r.random() < 0.2 else [
            (r.choice(DIDS), None if r.random() < 0.2 else r.choice(engines),
             None if r.random() < 0.5 else [(r.choice(STATUSES), r.choice(engines)) for _ in range(r.choice([0, 1, 2, 4]))])
            for _ in range(r.choice([0, 1, 2, 3]))]
        sessions.append({'turns': turns, 'def': None if r.random() < 0.15 else r.choice(engines), 'delegs': delegs})
    sids = [f's{k}' for k in range(len(sessions))] + ['sx']
    active = [(r.choice(sids), r.choice([None, ''] + TIDS)) for _ in range(r.choice([0, 1, 2, 3, 6]))]
    druns = [(r.choice(DIDS), r.choice(sids)) for _ in range(r.choice([0, 1, 2, 3, 6]))]
    return {'p': 'R', 'e': r.choice(engines), 'sessions': sessions, 'active': active, 'druns': druns}


def r_pins():
    out = []
    # no runs; engine nowhere; every run on the default with no turn; every delegation found without write
    for e in range(10):
        out.append({'p': 'R', 'e': e, 'sessions': [], 'active': [], 'druns': []})
        s = {'turns': [('t1', e), ('t2', None)], 'def': e, 'delegs': [('d1', e, None), ('d2', e, [('running', e)])]}
        other = {'turns': [('t1', (e + 1) % 10)], 'def': (e + 2) % 10, 'delegs': [('d1', (e + 3) % 10, [('preparing', (e + 4) % 10)])]}
        out.append({'p': 'R', 'e': e, 'sessions': [s], 'active': [('s0', None), ('s0', ''), ('sx', 't1')],
                    'druns': [('d1', 's0'), ('d2', 's0'), ('d9', 's0'), ('d1', 'sx')]})
        out.append({'p': 'R', 'e': e, 'sessions': [other], 'active': [('s0', 't1'), ('s0', None)], 'druns': [('d1', 's0')]})
        # first match: a duplicate turn id, the first without an engine (falls back to the default, not the second)
        dup = {'turns': [('t1', 'noexec'), ('t1', e)], 'def': (e + 1) % 10, 'delegs': None}
        out.append({'p': 'R', 'e': e, 'sessions': [dup], 'active': [('s0', 't1')], 'druns': [('d1', 's0')]})
        dup2 = {'turns': [('t1', (e + 1) % 10), ('t1', e)], 'def': e, 'delegs': [('d1', None, None), ('d1', e, None)]}
        out.append({'p': 'R', 'e': e, 'sessions': [dup2], 'active': [('s0', 't1')], 'druns': [('d1', 's0')]})
        # attempts: every status on the engine, then a write delegation with two live attempts (counted once)
        for st in STATUSES:
            w = {'turns': [], 'def': None, 'delegs': [('d1', e, [(st, e)]), ('d2', None, [('completed', e), (st, e), ('running', e)])]}
            out.append({'p': 'R', 'e': e, 'sessions': [w], 'active': [], 'druns': [('d1', 's0'), ('d2', 's0')]})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = l_cases() + b_cases() + r_pins()
    for _ in range(args.random):
        engines = r.choice([list(range(10)), [0, 1], [3, 4, 9], [r.randrange(10)]])
        cases.append(r_case(r, engines))
    return cases


def flatten(cs):
    """the host side of engineRunCount: per-session turn regions, the run rows, the first delegation match and its
    attempt region"""
    sess = {f's{k}': s for k, s in enumerate(cs['sessions'])}
    tids, teng, region = [], [], {}
    for sid, s in sess.items():
        a = len(tids)
        for tid, e in s['turns']:
            tids.append(tid)
            teng.append(e if isinstance(e, int) else -1)
        region[sid] = (a, len(tids))
    runs = []
    for sid, turn_id in cs['active']:
        s = sess.get(sid)
        a, b = region[sid] if s else (0, 0)
        d = -1 if s is None or s['def'] is None else s['def']
        runs.append((turn_id or '', int(bool(turn_id)), a, b, d))
    delegs, attempts = [], []
    for did, sid in cs['druns']:
        s = sess.get(sid)
        match = None
        if s is not None and s['delegs'] is not None:
            match = next((x for x in s['delegs'] if x[0] == did), None)
        a = len(attempts)
        if match is None:
            delegs.append((0, -1, a, a))
        elif match[2] is not None:
            attempts += [(STATUSES.index(st), ae) for st, ae in match[2]]
            delegs.append((2, -1 if match[1] is None else match[1], a, len(attempts)))
        else:
            delegs.append((1, -1 if match[1] is None else match[1], a, a))
    return tids, teng, runs, delegs, attempts


def harness_line(cs):
    """the host side: the flags / codes it passes (has_reported = loginCommand not undefined / null, install_only and
    explicit_unusable truthiness, state codes from exact strings)"""
    p = cs['p']
    if p == 'L':
        return f"L {cs['e']} {has_rep(cs['rep'])} {rep_text(cs['rep'])}"
    if p == 'B':
        unusable = int(bool(cs['locate'] and cs['locate'].get('explicitUnusable')))
        return (f"B {cs['e']} {int(bool(cs['inst']))} {unusable} {STATES.index(cs['state'])} {int(cs['app'])} "
                f"{has_rep(cs['rep'])} {rep_text(cs['rep'])}")
    if p == 'R':
        tids, teng, runs, delegs, attempts = flatten(cs)
        j = lambda xs: '/'.join(xs) or '-'
        return ' '.join(['R', str(cs['e']),
                         j([f'{hd(t)}.{h}.{a}.{b}.{d}' for t, h, a, b, d in runs]),
                         j([f'{hd(t)}:{e}' for t, e in zip(tids, teng)]),
                         j([f'{f}.{e}.{a}.{b}' for f, e, a, b in delegs]),
                         j([f'{s}:{e}' for s, e in attempts])])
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
        extra, err = g.build_llvm_objects(sol['ll'], 'engblock', str(out))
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
MUTANTS = [
    ('acp_table', 'let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];', 'let codes: [i64; 6] = [4, 5, 6, 7, 8, 8];'),
    ('reported_first', '    if has_reported != 0 {\n      return 0;', '    if has_reported == 0 {\n      return 0;'),
    ('codex_claude', '  if engine == CODEX {\n    return 2;', '  if engine == CLAUDE {\n    return 2;'),
    ('install_first', '  if install_only != 0 {\n    return 0;', '  if install_only != 0 && state != ST_MISSING {\n    return 0;'),
    ('missing_login', 'if state == ST_MISSING {\n    return 2;', 'if state == ST_MISSING && app_login == 0 {\n    return 2;'),
    ('grok_verdict', 'if engine == GROK {', 'if engine == CLAUDE {'),
    ('default_engine', 'let mut e: i64 = run_default_engine[i];', 'let mut e: i64 = -1;'),
    ('has_turn', 'if run_has_turn[i] != 0 {', 'if run_has_turn[i] == 0 {'),
    ('turn_eq', 'string_eq(vec_get::<String>(turn_ids, j), vec_get::<String>(run_turn_id, i))',
     'len(vec_get::<String>(turn_ids, j)) == len(vec_get::<String>(run_turn_id, i))'),
    ('turn_fallback', 'if turn_engine[j] >= 0 {', 'if turn_engine[j] >= -1 {'),
    ('first_match', '          break;\n        }\n        j = j + 1;', '        }\n        j = j + 1;'),
    ('preparing', '(s == AT_PREPARING || s == AT_RUNNING)', '(s == AT_RUNNING)'),
    ('running', '(s == AT_PREPARING || s == AT_RUNNING)', '(s == AT_PREPARING)'),
    ('write_found', 'if deleg_found[k] == FOUND_WRITE {', 'if deleg_found[k] == 1 {'),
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
