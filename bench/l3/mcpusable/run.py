"""LMAP-CB runner: generated cases (boundaries + random) judged by Node on the Lair source at 653ace14, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '653ace14'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='20:100,10000:100000', help='perf cells <servers>:<engine values> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mcpusable.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# contracts.ts 472 (ENGINE_IDS) and 475 (RETIRED_ENGINE_IDS), engines.ts 4-6 (isRetiredEngine), session-mcp-servers.ts
# 6-37 (engineIdOf, usableMcpServers, sessionMcpServersOf, sessionMcpLocked). The types they name sit in type
# positions only and are stripped.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
SMS = 'src/logic/session-mcp-servers.ts'
PIECES = [
    (CONTRACTS, "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (CONTRACTS, 'export const RETIRED_ENGINE_IDS: readonly RetiredEngineId[] = [];'),
    (ENGINES, '''export function isRetiredEngine(id: unknown): id is RetiredEngineId {
  return typeof id === 'string' && (RETIRED_ENGINE_IDS as readonly string[]).includes(id);
}'''),
    (SMS, '''/**
 * 기록의 엔진. 엔진 필드가 없던 옛 기록은 Codex다. 이 버전이 모르는 엔진도 Codex로 보이고 보내기는 실행부가 막는다.
 * 은퇴 엔진은 Codex 로 바꾸지 않고 그대로 돌려준다(타입은 EngineId 로 맞춘 은퇴 id 라, 엔진별 표를 찾는 곳은 isRetiredEngine 으로 먼저 거른다).
 */
export function engineIdOf(value: unknown): EngineId {
  if (isRetiredEngine(value)) return value as unknown as EngineId;
  return typeof value === 'string' && (ENGINE_IDS as readonly string[]).includes(value) ? value as EngineId : 'codex';
}

/** 엔진·프로젝트로 쓸 수 있는 서버(켜짐, 그 엔진 칸이 켜짐, 범위가 전체이거나 그 프로젝트). */
export function usableMcpServers(servers: readonly McpServerSummary[], engine: EngineId, projectId: string | undefined): McpServerSummary[] {
  // 앱 도구가 붙는 엔진은 모두 관문(mcp_find·mcp_call)으로 쓴다. agy 만 앱 도구가 없다(B-749).
  if (engine === 'agy') return [];
  return servers.filter(server => server.enabled && server.engines[engine]
    && (server.scope.kind === 'all' || (Boolean(projectId) && server.scope.projectId === projectId)));
}

/** 이 대화에 쓸 수 있는 앱 MCP 서버. 대화가 없거나 임시 대화면 비운다(임시 대화에는 앱 MCP 를 주지 않는다, 백엔드 관문과 같다). 이 대화 금지(mcpOff)는 거르지 않는다. */
export function sessionMcpServersOf(servers: readonly McpServerSummary[], session: { engine?: unknown; projectId?: string; temporary?: boolean } | null): McpServerSummary[] {
  if (!session || session.temporary === true) return [];
  return usableMcpServers(servers, engineIdOf(session.engine), session.projectId);
}

/**
 * 모델 고르기 창이 MCP 스위치를 잠그는지: 조사·계획 모드이거나 요청이 도는 중이면 참이다(서버 줄은 그대로 보인다).
 * mode 는 화면이 고른(아직 저장 전일 수 있는) 모드이고 폰은 대화의 모드를 넘긴다.
 */
export function sessionMcpLocked(session: { turns?: ReadonlyArray<{ status?: string }> } | null, mode: string | undefined): boolean {
  const status = session?.turns?.at(-1)?.status;
  const replying = status === 'running' || status === 'waiting-approval' || status === 'stopping';
  return mode === 'research' || mode === 'plan' || replying;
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
ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']


def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


# engine values: every id, case / space / prefix near misses, the RetiredEngineId placeholder 'none', '', non-ASCII
E_STRINGS = ENGINE_IDS + ['Codex', 'CODEX', 'codex ', ' codex', 'code', 'codexx', 'ag', 'agyy', 'Agy', 'none', '',
                          'cursor-agent', 'claude-code', 'gemini-cli', 'grok\n', 'kiro\x00', '코덱스', 'géminí', 'q',
                          'opencod', 'copilot\t', 'undefined', 'null', '0']
E_OTHER = ['u', 'n', 'i', 'o', 't']   # undefined, null, 7, an object, true


def e_case(value):
    """value: ('s', text) or (kind,)"""
    return {'p': 'E', 'value': {'k': 's', 'v': hd(value[1])} if value[0] == 's' else {'k': value[0]}}


# a server row: [id hex, enabled, 10 flags, scope all, scope project hex]
def row(enabled, flags, all_, sp, id='srv'):
    return [hd(id), enabled, ''.join(str(f) for f in flags), all_, hd(sp)]


def r_rows(r, n=None):
    n = r.choice([0, 1, 2, 3, 5, 8, 13]) if n is None else n
    return [row(int(r.random() < 0.8), [int(r.random() < 0.75) for _ in range(10)], int(r.random() < 0.4),
                r.choice(['', 'p1', 'p2', 'P1', 'p1 ', '프로젝트']), id=f'srv-{k}') for k in range(n)]


PROJECTS = [(0, ''), (1, ''), (1, 'p1'), (1, 'p2'), (1, 'P1'), (1, '프로젝트'), (0, 'p1')]


def u_pins():
    out = []
    one_on = [[int(k == e) for k in range(10)] for e in range(10)]
    for e in range(10):
        # each engine's slot alone on, alone off; all on with each scope
        out.append({'p': 'U', 'engine': e, 'hasProject': 0, 'project': '-', 'servers': [row(1, one_on[e], 1, '')]})
        out.append({'p': 'U', 'engine': e, 'hasProject': 0, 'project': '-',
                    'servers': [row(1, [1 - x for x in one_on[e]], 1, '')]})
        for hp, pj in PROJECTS:
            out.append({'p': 'U', 'engine': e, 'hasProject': hp, 'project': hd(pj),
                        'servers': [row(en, [1] * 10, al, sp) for en in (0, 1) for al in (0, 1) for sp in ('', 'p1', '프로젝트')]})
    out.append({'p': 'U', 'engine': 1, 'hasProject': 1, 'project': hd('p1'), 'servers': []})
    out.append({'p': 'U', 'engine': 2, 'hasProject': 1, 'project': hd('p1'), 'servers': [row(1, [1] * 10, 1, 'p1')] * 3})
    return out


def r_usable(r):
    hp, pj = r.choice(PROJECTS + [(1, 'p1')] * 3)
    return {'p': 'U', 'engine': r.randrange(10), 'hasProject': hp, 'project': hd(pj), 'servers': r_rows(r)}


def s_case(session, temporary, engine, hp, project, servers):
    """engine: ('absent',) / ('s', text) / (kind,); temporary: 'absent', True, False or 1"""
    ek = {'k': 'absent'} if engine[0] == 'absent' else {'k': 's', 'v': hd(engine[1])} if engine[0] == 's' else {'k': engine[0]}
    return {'p': 'S', 'session': session, 'temporary': temporary, 'engine': ek, 'hasProject': hp, 'project': hd(project),
            'servers': servers}


S_ENGINES = [('absent',), ('s', 'codex'), ('s', 'claude'), ('s', 'agy'), ('s', 'grok'), ('s', 'cursor'), ('s', 'Agy'),
             ('s', ''), ('s', 'none'), ('s', 'unknown'), ('n',), ('u',), ('i',), ('o',), ('t',)]
S_TEMPS = ['absent', True, False, 1]


def s_pins():
    r = random.Random(7)
    base = [row(en, [1 if (k + en) % 3 else 0 for k in range(10)], al, sp)
            for en in (0, 1) for al in (0, 1) for sp in ('', 'p1')] + [row(1, [1] * 10, 0, 'p1'), row(1, [1] * 10, 1, '')]
    out = [s_case(False, 'absent', ('absent',), 0, '', base)]
    for t in S_TEMPS:
        for e in S_ENGINES:
            for hp, pj in ((0, ''), (1, ''), (1, 'p1'), (1, 'p2')):
                out.append(s_case(True, t, e, hp, pj, base))
    out.append(s_case(True, False, ('s', 'grok'), 1, 'p1', []))
    out.append(s_case(True, 'absent', ('absent',), 1, 'p1', r_rows(r, 20)))
    return out


def r_session(r):
    e = r.choice(S_ENGINES + [('s', x) for x in ENGINE_IDS])
    hp, pj = r.choice(PROJECTS)
    return s_case(r.random() < 0.9, r.choice(S_TEMPS + ['absent', False]), e, hp, pj, r_rows(r))


L_STATUSES = ['running', 'waiting-approval', 'stopping', 'done', 'failed', 'stopped', 'queued', '', 'Running',
              'running ', 'waiting', 'stop', 'waiting-approvals', '실행']
L_MODES = ['research', 'plan', 'ask', 'agent', '', 'Plan', 'PLAN', 'plans', 'researc', 'research ', '계획']


def l_case(session, turns, mode):
    """session: 'null' / 'noturns' / 'turns'; turns: statuses (None = no status); mode: None = undefined"""
    return {'p': 'L', 'session': session, 'turns': [None if t is None else hd(t) for t in turns],
            'hasMode': int(mode is not None), 'mode': hd(mode or '')}


def l_pins():
    out = []
    for mode in [None] + L_MODES:
        out.append(l_case('null', [], mode))
        out.append(l_case('noturns', [], mode))
        out.append(l_case('turns', [], mode))
        out.append(l_case('turns', [None], mode))
        for st in L_STATUSES:
            out.append(l_case('turns', [st], mode))
            out.append(l_case('turns', [st, None], mode))      # only the last turn counts
            out.append(l_case('turns', ['done', st], mode))
            out.append(l_case('turns', [st, 'done'], mode))
    return out


def r_locked(r):
    s = r.choice(['null', 'noturns', 'turns', 'turns', 'turns'])
    turns = [r.choice(L_STATUSES + [None]) for _ in range(r.choice([0, 1, 2, 4]))]
    return l_case(s, turns, r.choice([None, None] + L_MODES))


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [e_case(('s', s)) for s in E_STRINGS] + [e_case((k,)) for k in E_OTHER]
    cases += u_pins() + s_pins() + l_pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            v = r.choice(E_STRINGS)
            if r.random() < 0.3 and v:
                a = r.randrange(len(v))
                v = v[a:r.randint(a + 1, len(v))]
            cases.append(e_case(('s', v)) if r.random() < 0.9 else e_case((r.choice(E_OTHER),)))
        elif k < 0.5:
            cases.append(r_usable(r))
        elif k < 0.8:
            cases.append(r_session(r))
        else:
            cases.append(r_locked(r))
    return cases


def srv_text(rows):
    return '/'.join(f'{en}:{fl}:{al}:{sp}' for _, en, fl, al, sp in rows) or '-'


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'E':
        v = cs['value']
        return f"E {int(v['k'] == 's')} {v['v'] if v['k'] == 's' else '-'}"
    if p == 'U':
        return f"U {cs['engine']} {cs['hasProject']} {cs['project']} {srv_text(cs['servers'])}"
    if p == 'S':
        e = cs['engine']
        temporary = int(cs['temporary'] is True)
        return (f"S {int(cs['session'])} {temporary} {int(e['k'] == 's')} {e['v'] if e['k'] == 's' else '-'} "
                f"{cs['hasProject']} {cs['project']} {srv_text(cs['servers'])}")
    if p == 'L':
        last = cs['turns'][-1] if cs['session'] == 'turns' and cs['turns'] else None
        return f"L {int(last is not None)} {last or '-'} {cs['hasMode']} {cs['mode']}"
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = ('impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }\n'
           'impl Text for sol::pruv_owned::PruvOwned<u8> { fn utf8(&self) -> &[u8] { self.as_slice() } }')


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
        extra, err = g.build_llvm_objects(sol['ll'], 'mcpusable', str(out))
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
    ('id_name', '"opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];\n  return string_from',
     '"opencode", "kiro", "qwen", "gemini", "copilot", "curser"];\n  return string_from'),
    ('of_fallback', '    k = k + 1;\n  }\n  return 0;\n}', '    k = k + 1;\n  }\n  return 1;\n}'),
    ('of_table_skip', 'while k < 10\n    invariant 0 <= k && k <= 10\n    invariant (len(value)',
     'while k < 9\n    invariant 0 <= k && k <= 10\n    invariant (len(value)'),
    ('of_nonstring', 'if !is_string {\n    return 0;\n  }', 'if !is_string {\n    return 1;\n  }'),
    ('agy_code', 'const AGY: i64 = 2;', 'const AGY: i64 = 3;'),
    ('usable_enabled', 'if enabled[i] != 0 && engine_on[i] != 0 && (', 'if engine_on[i] != 0 && ('),
    ('usable_scope_all', '(scope_all[i] != 0 || (with_project && string_eq', '(scope_all[i] == 0 || (with_project && string_eq'),
    ('usable_boolean', 'let with_project: bool = has_project && len(project) > 0;', 'let with_project: bool = has_project;'),
    ('usable_project_eq', 'string_eq(vec_get::<String>(scope_project, i), project)', 'len(vec_get::<String>(scope_project, i)) == len(project)'),
    ('session_temp', 'if !has_session || temporary {', 'if !has_session {'),
    ('locked_stopping', 'string_eq(status, "stopping")', 'string_eq(status, "stopped")'),
    ('locked_has_last', 'let replying: bool = has_last && (', 'let replying: bool = ('),
    ('locked_plan', 'string_eq(mode, "plan")', 'string_eq(mode, "ask")'),
    ('locked_and', '(has_mode && (string_eq(mode, "research") || string_eq(mode, "plan"))) || replying',
     '(has_mode && (string_eq(mode, "research") || string_eq(mode, "plan"))) && replying'),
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


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            ns, nv = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), ns, nv], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (hand and Pruv alternating, median ns per call over {args.rounds} rounds; '
              f'ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<13} n={n:<7} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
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
