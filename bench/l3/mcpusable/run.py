"""LMAP-CB runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from itertools import zip_longest
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='20:100,10000:100000', help='perf cells <servers>:<engine values> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mcpusable.rs'

# The judged lines at LAIR_COMMIT: (path, first line, last line, sha256 of the lines joined by '\n'): ENGINE_IDS,
# RETIRED_ENGINE_IDS, isRetiredEngine, then engineIdOf .. sessionMcpLocked.
RANGES = [
    ('src/shared/contracts.ts', 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
    ('src/shared/contracts.ts', 469, 469, '0cc85816e4bbc7ae4454ea5bbb25c3a6b592aed86460c79923eb35df013ad804'),
    ('src/logic/engines.ts', 4, 6, '6fdc3be5733cd8d8d3d482db1f70ed9dd6789bf7af481fc46c1649d8c78c8d32'),
    ('src/logic/session-mcp-servers.ts', 6, 37, 'b4a8476e0ebaeeb89adfd1e2438713c9d09b8fb21de05e3f734dbe383ec00999'),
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
    texts, blocks, count = {}, [], 0
    for path, first, last, digest in RANGES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        block = '\n'.join(texts[path][first - 1:last])
        assert hashlib.sha256(block.encode()).hexdigest() == digest, (path, first, last)
        blocks.append(block)
        count += last - first + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, hash)')
    (dst / 'lair.ts').write_text('\n\n'.join(blocks) + '\n')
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


def fixed_cases():
    """Inputs the random generator rarely makes (GAPS LMAPWXWY-T1)."""
    on = [1] * 10
    out = []
    for code in range(32):
        ch = chr(code)
        for text in (ch, 'agy' + ch, ch + 'codex'):
            out.append(e_case(('s', text)))
        out.append(s_case(True, False, ('s', 'grok' + ch), 1, 'p1', [row(1, on, 1, '')]))
        for project, scope in (('p' + ch, 'p' + ch), ('p' + ch, 'p'), ('p', 'p' + ch)):
            out.append({'p': 'U', 'engine': 1, 'hasProject': 1, 'project': hd(project), 'servers': [row(1, on, 0, scope)]})
            out.append(s_case(True, False, ('s', 'claude'), 1, project, [row(1, on, 0, scope)]))
        for text in ('running' + ch, ch, 'stopping' + ch):
            out.append(l_case('turns', [text], None))
        for text in ('plan' + ch, ch, 'research' + ch):
            out.append(l_case('turns', ['done'], text))
    for e in range(10):
        out.append({'p': 'U', 'engine': e, 'hasProject': 0, 'project': '-', 'servers': []})
        out.append({'p': 'U', 'engine': e, 'hasProject': 0, 'project': '-', 'servers': [row(0, [0] * 10, 0, '')]})
    for engine in [('s', ''), ('s', 'none'), ('s', 'Agy'), ('s', ' agy'), ('s', 'retired-agy'), ('i',), ('absent',)]:
        if engine[0] != 'absent':
            out.append(e_case(engine))
        out.append(s_case(True, False, engine, 0, '', [row(1, on, 1, '')]))
    for hp, project in ((0, ''), (1, '')):
        for scope in ('', 'p1'):
            out.append({'p': 'U', 'engine': 0, 'hasProject': hp, 'project': hd(project), 'servers': [row(1, on, 0, scope)]})
            out.append(s_case(True, False, ('absent',), hp, project, [row(1, on, 0, scope)]))
    for status in ('running', 'waiting-approval', 'stopping', ''):
        out.append(l_case('turns', [status], None))
    for mode in ('plan', 'research', ''):
        out.append(l_case('turns', [None], mode))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [e_case(('s', s)) for s in E_STRINGS] + [e_case((k,)) for k in E_OTHER]
    cases += u_pins() + s_pins() + l_pins()
    fixed = fixed_cases()
    print(f'fixed cases: {len(fixed)}')
    cases += fixed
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
    ('id_name', 'Engine::Cursor => { return "cursor"; }', 'Engine::Cursor => { return "curser"; }'),
    ('of_fallback', '        None => { return RecordEngine::Live(Engine::Codex); }',
     '        None => { return RecordEngine::Live(Engine::Claude); }'),
    ('of_table_skip', 'if string_eq(id, "opencode") {', 'if string_eq(id, "opencode!") {'),
    ('of_nonstring', '\n    None => { return RecordEngine::Live(Engine::Codex); }',
     '\n    None => { return RecordEngine::Live(Engine::Claude); }'),
    ('agy_code', 'if engine == RecordEngine::Live(Engine::Agy) {\n    return move out;',
     'if engine == RecordEngine::Live(Engine::Grok) {\n    return move out;'),
    ('usable_enabled', 'if s.enabled && engine_on(s.engines, engine) {', 'if engine_on(s.engines, engine) {'),
    ('usable_scope_all', 'let mut ok: bool = s.scope_all;', 'let mut ok: bool = !s.scope_all;'),
    ('usable_boolean', 'if len(p) > 0 && string_eq(q, p)', 'if string_eq(q, p)'),
    ('usable_project_eq', 'string_eq(q, p) { ok = true; }', 'len(q) == len(p) { ok = true; }'),
    ('session_temp', 'if s.temporary {', 'if s.temporary && !s.temporary {'),
    ('locked_stopping', 'string_eq(s, "stopping")', 'string_eq(s, "stopped")'),
    ('locked_no_status', 'let mut replying: bool = false;', 'let mut replying: bool = true;'),
    ('locked_plan', 'string_eq(m, "plan")', 'string_eq(m, "ask")'),
    ('locked_mode_needs_reply', '{ return true; }', '{ return replying; }'),
    ('cursor_to_copilot', 'return Some(Engine::Cursor);', 'return Some(Engine::Copilot);'),
    ('kiro_reads_qwen', 'Engine::Kiro => { return flags.kiro; }', 'Engine::Kiro => { return flags.qwen; }'),
    ('retired_reads_true', 'RecordEngine::Retired(position) => { return false; }',
     'RecordEngine::Retired(position) => { return true; }'),
    ('session_ignores_project', 'engine_id_of(s.engine), s.project_id);', 'engine_id_of(s.engine), None);'),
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
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak']}/{h['peak']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
        if sys.platform == 'linux':
            for cell in args.cells.split(','):
                ns, nv = cell.split(':')
                kb = [subprocess.run([str(exe), 'rss', lane, str(args.rounds), ns, nv], capture_output=True, text=True,
                                     check=True).stdout.strip() for lane in ('pruv', 'hand')]
                print(f'  max RSS cell {cell}: pruv {kb[0]} kB, hand {kb[1]} kB')


def shape(path):
    """(types, fns) in file order: types with members; per fn the signature and its loop / reservation / push counts."""
    src = re.sub(r'//[^\n]*', '', path.read_text())
    src = re.sub(r'(?m)^#!?\[.*\n', '', src)

    def norm(text):
        text = re.sub(r'\s+', ' ', text).strip().replace('pub ', '').replace("&'static ", '&')
        text = re.sub(r'Option<&(\w+)>', lambda m: 'Option<' + {'str': 'String'}.get(m[1], m[1]) + '>', text)
        text = re.sub(r'&\[(\w+)\]', r'Vec<\1>', text)
        text = re.sub(r'&Option<', 'Option<', text)
        return re.sub(r'&(\w+)', r'\1', text).rstrip(',')

    types = []
    for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
        body = re.sub(r'\(\w+: (\w+)\)', r'(\1)', body)
        types.append((kind, name, tuple(norm(m) for m in body.split(',') if m.strip())))
    fns = []
    for m in re.finditer(r'^(?:pub )?fn (\w+)\((.*?)\) -> ([^\n{!]+)', src, re.M | re.S):
        body = src[m.end():src.index('\n}\n', m.end())]
        counts = tuple(len(re.findall(p, body)) for p in
                       (r'\bwhile ', r'Vec::with_capacity\(|vec_reserve::', r'\.push\(|vec_push::'))
        fns.append((m[1], norm(m[2]), norm(m[3]), counts))
    return types, fns


def check_structure():
    """root.pruv against the hand: the same types and the same fns (signature, loops, pushes) in file order."""
    (ht, hf), (pt, pf) = shape(HAND), shape(ROOT)
    diffs = 0
    for h, p in zip_longest(ht + hf, pt + pf):
        if h != p:
            diffs += 1
            print(f'structure mismatch:\n  hand {h}\n  root {p}')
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
