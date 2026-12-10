"""LMAP-ABS runner: generated cases (fixed + random) judged by Node on the Lair source lines at LAIR_COMMIT, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against the hand; smoke perf cells
(plan_move M/L, dispatched L, busy_reason tiny) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-verify]
Env: LAIR_REPO (the Lair checkout, default ~/Projects/lair)."""
# Judged: Lair src/backend/session-relocation.ts at LAIR_COMMIT, lines 9-168. Names in that file: RelocationBusy,
# RelocationRequest, RelocationCaller, AiRelocationResult, ScheduledRelocationResult, SessionRelocationDeps,
# sessionRelocatable, projectAfterMove, dispatchedTurn, sessionBusyReason, relocateSessionTo, applyScheduledRelocation.
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, platform, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
FILE = 'src/backend/session-relocation.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {FILE} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/relocate.rs'

# The judged source: (file, first line, last line, sha256 of the lines joined by '\n'). The import lines above the range
# are replaced by PREAMBLE (host stand-ins). The undoOf condition is cut out of line UNDO_LINE by number and judged on
# its own as undoRefused.
RANGES = [(FILE, 9, 168, '724336eff3586b2fd3f72ad2f951c7093bef31d3ad209236fe34a921abf09782')]
UNDO_LINE = 133
PREAMBLE = '''type Project = any; type Relocation = any; type Session = any; type Snapshot = any; type WireText = any;
const C = () => (globalThis as any).__case;
const randomUUID = () => `rid-${Math.random()}`;
const wire = (key: string, _vars?: unknown) => key;
const wireLocal = wire;
class WireError extends Error { key: string; constructor(key: string, message: string) { super(message); this.key = key; } }
const policyProject = (s: { projectPath: string }, _p: unknown) => {
  const id = C().policy[s.projectPath]; return id === undefined ? undefined : { id };
};
const wireReason = (e: unknown) => String(e);
const sessionFolderProblem = (e: any) => e?.folderProblem === true;
const validateWorkspace = (p: string, _a?: unknown, _b?: string) => {
  const v = C().validate[p]; if (typeof v !== 'string') throw new Error('invalid workspace'); return v;
};
const within = (a: string, b: string) => b === a || b.startsWith(a + '/');
'''
def tail(condition):
    return ('\nexport { planMove, commitMove, folderLocked, WireError };\n'
            'export function undoRefused(deps: any, session: any, request: any, target: string, noFolder: boolean) {\n'
            '  const last = session.relocations?.at(-1);\n'
            f'  return {condition};\n'
            '}\n')


SPEC_EDITS = []   # README.md "Intent / bug / accident": every KD row keeps the TS behaviour


def within(a, b):
    return b == a or b.startswith(a + '/')


# ---------------------------------------------------------------- lair copy
def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / FILE).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{FILE}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    (_, first, end, sha), = RANGES
    block = '\n'.join(lines[first - 1:end])
    assert hashlib.sha256(block.encode()).hexdigest() == sha, 'judged lines changed'
    print(f'source: {end - first + 1} lines in {len(RANGES)} range of {FILE} match {LAIR_COMMIT} (number, hash)')
    block += '\n'
    line = lines[UNDO_LINE - 1]
    condition = line[line.index('if (') + 4:line.rindex(') {')]
    (dst / 'relocation.ts').write_text(PREAMBLE + block + tail(condition))
    s = block
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec_relocation.ts').write_text(PREAMBLE + s + tail(condition))
    return dst


# ---------------------------------------------------------------- cases
PATHS = ['/w', '/w/a', '/w/a/b', '/w/b', '/p', '/p/x', '/o', '/o/y', '/nf/s1', '/nf/old', '/wa', 'rel', '', '/w/é']
IDS = ['r1', 'r2', 'u', '', 'é']
TURN_IDS = ['t1', 't2', 't3', '', 'T1']
PROJECT_IDS = ['P1', 'P2', 'P3', '']


def maybe(r, p):
    return r.random() < p


def gen_case(r):
    pp = r.choice(PATHS)
    sess = {'id': 's1', 'projectPath': pp}
    if maybe(r, 0.2):
        sess['noFolder'] = True
    if maybe(r, 0.2):
        sess['worktreeId'] = r.choice(['wt1', ''])
    if maybe(r, 0.6):
        sess['projectId'] = r.choice(PROJECT_IDS)
    if maybe(r, 0.15):
        sess['terminal'] = r.choice([{}, {'state': 'ended'}, {'state': 'running'}, {'state': 'starting'}])
    if maybe(r, 0.3):
        ds = []
        for _ in range(r.choice([0, 1, 2, 3])):
            dl = {'id': r.choice(['d1', 'd2', 'd3']), 'status': r.choice(['done', 'failed', 'running', 'done', 'done'])}
            if maybe(r, 0.3):
                dl['mainApply'] = {'state': r.choice(['scheduled', 'applied', 'running'])}
            ds.append(dl)
        sess['delegations'] = ds
    req = {'sessionId': 's1'}
    has_path = maybe(r, 0.8)
    if has_path:
        req['projectPath'] = r.choice(PATHS)
    if maybe(r, 0.15):
        req['noFolder'] = r.choice([True, False])
    if maybe(r, 0.3):
        req['expectFrom'] = pp if maybe(r, 0.6) else r.choice(PATHS)
    if maybe(r, 0.25):
        req['projectId'] = r.choice([None, 'P1', 'P2', 'P9', ''])
    validate = {p: (p if maybe(r, 0.8) else r.choice(PATHS)) for p in PATHS if maybe(r, 0.85)}
    nf_paths = [p for p in ['/nf/s1', '/nf/old', '/nf'] if maybe(r, 0.7)]
    nf_path = '/nf/s1' if maybe(r, 0.8) else r.choice(PATHS)
    nf = req.get('noFolder') is True or (has_path and req['projectPath'] in nf_paths)
    if nf:
        target = nf_path
    elif has_path and isinstance(validate.get(req['projectPath']), str):
        target = validate[req['projectPath']]
    else:
        target = req.get('projectPath', '')
    if maybe(r, 0.6):
        n = r.choice([0, 1, 2, 5, 19, 20, 21, 25])
        rel = [{'id': r.choice(IDS) if maybe(r, 0.5) else f'rel-{i}', 'from': r.choice(PATHS), 'to': r.choice(PATHS),
                'at': '2026-12-05T00:00:00.000Z'} for i in range(n)]
        if rel and maybe(r, 0.6):
            rel[-1]['to'] = pp
        if rel and maybe(r, 0.5):
            rel[-1]['from'] = target if maybe(r, 0.7) else r.choice(nf_paths or ['/nf/old'])
        sess['relocations'] = rel
    if maybe(r, 0.35):
        last = (sess.get('relocations') or [None])[-1]
        req['undoOf'] = last['id'] if last and maybe(r, 0.7) else r.choice(IDS)
    turns = []
    for _ in range(r.choice([0, 0, 1, 2, 3, 5])):
        t = {'id': r.choice(TURN_IDS)}
        if maybe(r, 0.7):
            t['dispatch'] = r.choice(['pending', 'sent', 'queued'])
        turns.append(t)
    case = {
        'present': maybe(r, 0.9), 'session': sess, 'turns': turns, 'request': req,
        'workspace': r.choice(['/w', '/w', '/w', '', '/']), 'restart': maybe(r, 0.1), 'active': maybe(r, 0.1),
        'preparing': maybe(r, 0.1),
        'checked': {p: r.choice([1, 2]) for p in PATHS if maybe(r, 0.12)},
        'noFolderPaths': nf_paths, 'noFolderPath': nf_path, 'validate': validate,
        'policy': {p: r.choice(PROJECT_IDS) for p in PATHS if maybe(r, 0.25)},
        'projects': [p for p in PROJECT_IDS if maybe(r, 0.6)],
        'runs': [s for s in ['s1', 's2'] if maybe(r, 0.1)], 'mainApplying': maybe(r, 0.05),
        'writeLocks': [d for d in ['d1', 'd9'] if maybe(r, 0.1)],
        'holds': [{'kind': r.choice(['admin', 'admin', 'user']), 'key': r.choice(PATHS)}
                  for _ in range(r.choice([0, 0, 0, 1, 2, 4]))],
        'calc': {'target': target, 'noFolder': nf},
    }
    if maybe(r, 0.6):
        case['turnQuery'] = r.choice(TURN_IDS + ['t9'])
    return case


def gen_cases():
    r = random.Random(args.seed)
    cases = [gen_case(r) for _ in range(args.random)]
    # boundaries: a clean ok move, then one switch per refusal step in TS order, and the relocation / turn edges
    base = {'present': True, 'session': {'id': 's1', 'projectPath': '/w/a', 'projectId': 'P1'}, 'turns': [],
            'request': {'sessionId': 's1', 'projectPath': '/w/b'}, 'workspace': '/w', 'restart': False,
            'active': False, 'preparing': False, 'checked': {}, 'noFolderPaths': ['/nf/s1'], 'noFolderPath': '/nf/s1',
            'validate': {p: p for p in PATHS}, 'policy': {'/p': 'P2'}, 'projects': ['P1', 'P2'], 'runs': [],
            'mainApplying': False, 'writeLocks': [], 'holds': [], 'calc': {'target': '/w/b', 'noFolder': False}}

    def v(**edits):
        cs = json.loads(json.dumps(base))
        for k, val in edits.items():
            path = k.split('__')
            d = cs
            for p in path[:-1]:
                d = d[p]
            if val is KeyError:
                d.pop(path[-1], None)
            else:
                d[path[-1]] = val
        return cs
    rel = lambda n, last_from='/w/b', last_id='u', last_to='/w/a': [
        {'id': f'rel-{i}', 'from': '/o', 'to': '/w/a', 'at': 't'} for i in range(n - 1)] + [
        {'id': last_id, 'from': last_from, 'to': last_to, 'at': 't'}] if n else []
    cases += [
        v(), v(present=False), v(session__terminal={'state': 'running'}), v(session__terminal={'state': 'ended'}),
        v(session__terminal={}), v(runs=['s1']), v(runs=['s2']),
        v(session__delegations=[{'id': 'd1', 'status': 'running'}]), v(mainApplying=True),
        v(session__delegations=[{'id': 'd1', 'status': 'done'}], writeLocks=['d1']),
        v(session__delegations=[{'id': 'd1', 'status': 'done', 'mainApply': {'state': 'scheduled'}}]),
        v(holds=[{'kind': 'admin', 'key': '/w'}]), v(holds=[{'kind': 'admin', 'key': '/w/a/b'}]),
        v(holds=[{'kind': 'user', 'key': '/w/a'}]), v(holds=[{'kind': 'admin', 'key': '/wa'}]),
        v(session__worktreeId='wt1'), v(session__worktreeId=''), v(session__worktreeId='wt1', checked={'/w/a': 1}),
        v(session__worktreeId='wt1', checked={'/w/a': 2}),
        v(session__worktreeId='wt1', checked={'/w/a': 1}, session__noFolder=True),
        v(request__projectPath=KeyError, calc={'target': '', 'noFolder': False}),
        v(request__projectPath=KeyError, request__noFolder=True, calc={'target': '/nf/s1', 'noFolder': True}),
        v(request__projectPath=KeyError, request__noFolder=False, calc={'target': '', 'noFolder': False}),
        v(request__projectPath='/nf/s1', calc={'target': '/nf/s1', 'noFolder': True}),
        v(validate={}, calc={'target': '/w/b', 'noFolder': False}),
        v(request__projectPath='/w/a', calc={'target': '/w/a', 'noFolder': False}),
        v(request__expectFrom='/w/a'), v(request__expectFrom='/w/x'), v(request__expectFrom=''),
        v(request__undoOf='u', session__relocations=rel(1)), v(request__undoOf='u', session__relocations=rel(3)),
        v(request__undoOf='x', session__relocations=rel(1)), v(request__undoOf='u'),
        v(request__undoOf='u', session__relocations=rel(1, last_to='/w')),
        v(request__undoOf='u', session__relocations=rel(1, last_from='/w/x')),
        v(request__undoOf='u', session__relocations=rel(1, last_from='/nf/old'), noFolderPaths=['/nf/s1', '/nf/old'],
          request__noFolder=True, calc={'target': '/nf/s1', 'noFolder': True}),
        v(request__undoOf='u', session__relocations=rel(1, last_from='/nf/old'), request__noFolder=True,
          calc={'target': '/nf/s1', 'noFolder': True}),
        v(request__projectPath='/o', calc={'target': '/o', 'noFolder': False}),
        v(request__projectPath='/p', calc={'target': '/p', 'noFolder': False}),
        v(request__projectPath='/p/x', calc={'target': '/p/x', 'noFolder': False}),
        v(request__projectPath='/wa', calc={'target': '/wa', 'noFolder': False}),
        v(checked={'/w/b': 1}), v(checked={'/w/b': 2}), v(request__projectId='P9'), v(request__projectId='P2'),
        v(request__projectId=None), v(request__projectId=''), v(request__projectId='', projects=['']),
        v(policy={'/w/b': 'P1'}), v(policy={'/w/b': 'P2'}), v(policy={'/w/b': ''}), v(session__projectId=KeyError),
        v(session__projectId=KeyError, policy={'/w/b': 'P2'}),
        v(session__relocations=rel(19)), v(session__relocations=rel(20)), v(session__relocations=rel(21)),
        v(session__relocations=rel(40)), v(turns=[{'id': 't1'}]), v(turns=[{'id': 't1'}, {'id': ''}]),
        v(turns=[{'id': 't1', 'dispatch': 'pending'}], turnQuery='t1'), v(turns=[{'id': 't1'}], turnQuery='t1'),
        v(turns=[{'id': '', 'dispatch': 'sent'}], turnQuery=''),
        v(turns=[{'id': 't1', 'dispatch': 'pending'}, {'id': 't1', 'dispatch': 'sent'}], turnQuery='t1'),
        v(turns=[{'id': 't1', 'dispatch': 'sent'}, {'id': 't1', 'dispatch': 'pending'}], turnQuery='t1'),
        v(workspace='', restart=False), v(restart=True), v(active=True), v(preparing=True),
        v(checked={'/w/a': 1}), v(checked={'/w/a': 2}), v(checked={'/w/a': 1}, session__noFolder=True),
    ]
    old = len(cases) - args.random
    cases += [
        v(session__relocations=[]), v(session__relocations=rel(18)), v(session__terminal={'state': 'starting'}),
        v(request__undoOf='', session__relocations=rel(1)), v(request__undoOf='', session__relocations=rel(1, last_id='')),
        v(holds=[{'kind': 'admin', 'key': '/w/a'}]), v(request__undoOf='u', session__relocations=[]),
        v(turns=[], turnQuery='t1'),
    ]
    print(f'fixed cases: {len(cases) - args.random} ({old} kept, {len(cases) - args.random - old} new), random: {args.random}')
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def b(x):
    return '1' if x else '0'


def opt(s):
    return '~' if s is None else hx(s)


def harness_line(cs):
    s, req, calc = cs['session'], cs['request'], cs['calc']
    pp = s['projectPath']
    term = s.get('terminal')
    term_state = 0 if term is None or 'state' not in term else 1 if term['state'] == 'ended' else 2
    ds = s.get('delegations', [])
    holds = cs['holds']
    rel = s.get('relocations', [])
    last = rel[-1] if rel else {'id': '', 'to': '', 'from': ''}
    pid = req.get('projectId', KeyError)
    target = calc['target']
    nf_paths = cs['noFolderPaths']
    if 'projectPath' not in req:
        path = 0
    elif req['projectPath'] in nf_paths:
        path = 1
    else:
        path = 3 if isinstance(cs['validate'].get(req['projectPath']), str) else 2
    project = 0 if pid is KeyError else 1 if pid is None else 2 if pid in cs['projects'] else 3
    toks = [
        b(cs['workspace']), b(cs['restart']), b(cs['active']), b(cs['preparing']), b(s.get('noFolder')),
        str(cs['checked'].get(pp, 0)),
        b(cs['present']), str(term_state), b(any(d['status'] == 'running' for d in ds)), b(s['id'] in cs['runs']),
        b(cs['mainApplying']), b(any(d['id'] in cs['writeLocks'] for d in ds)),
        b(any(d.get('mainApply', {}).get('state') == 'scheduled' for d in ds)),
        lst([b(h['kind'] == 'admin') + b(within(h['key'], pp)) + b(within(pp, h['key'])) for h in holds]),
        b(s.get('worktreeId')), b(req.get('noFolder') is True), str(path), hx(target), hx(pp), opt(req.get('expectFrom')),
        opt(req.get('undoOf')), b(rel), hx(last['id']), hx(last['to']), hx(last['from']), b(last['from'] in nf_paths),
        b(within(cs['workspace'], target)), b(target in cs['policy']), str(cs['checked'].get(target, 0)), str(project),
        hx(pid if isinstance(pid, str) else ''), opt(cs['policy'].get(target)), opt(s.get('projectId')),
        str(len(rel)), str(len(cs['turns'])),
        lst([hx(t['id']) + ':' + b(t.get('dispatch') == 'pending') for t in cs['turns']]), hx(cs.get('turnQuery', '')),
    ]
    return ' '.join(['C'] + toks)


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'relocate', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HAND)))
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
    bad = [e for e in expect if not e[:2] in ('0|', '1|')]
    assert not bad, f'judge self-check failed: {bad[:3]}'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    plans = {}
    for e in expect:
        k = e.split('\t')[0].split('|')[2]
        plans[k] = plans.get(k, 0) + 1
    print(f'judged: {len(cases)} cases, plan answers {dict(sorted(plans.items()))}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, row = e.split('\t')
        if ts != want:
            assert row != '-', ('ts/spec differ outside a KD row', cs)
            kd[row] = kd.get(row, 0) + 1
        for lane, val in (('hand', h), ('pruv', s)):
            if lane in lanes and val != want:
                diffs.append((lane, want, val, cs))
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
            print('  DIFF', str(d)[:700])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('run_ignored', '  if s.any_running || s.has_run {', '  if s.any_running {'),
    ('hold_any_kind', '    if h.admin && (h.key_holds_path || h.path_holds_key) {', '    if h.key_holds_path || h.path_holds_key {'),
    ('apply_no_lock', '  if s.main_applying || s.any_lock || s.any_scheduled {', '  if s.main_applying || s.any_scheduled {'),
    # without expectFrom the old code compared with the empty text
    ('same_vs_expect', '  if string_eq(target, project_path) {\n    return Err(Refusal::Same);\n  }\n',
     '  match expect_from {\n    Some(other) => {\n      if string_eq(target, other) {\n        return Err(Refusal::Same);\n      }\n'
     '    }\n    None => {\n      if len(target) == 0 {\n        return Err(Refusal::Same);\n      }\n    }\n  }\n'),
    ('expect_unset', '        return Err(Refusal::Changed);\n      }\n    }\n    None => {}\n',
     '        return Err(Refusal::Changed);\n      }\n    }\n    None => {\n      if len(project_path) != 0 {\n'
     '        return Err(Refusal::Changed);\n      }\n    }\n'),
    ('undo_no_alias', ' || (no_folder && from_no_folder));', ');'),
    ('outside_no_policy', '  if !no_folder && !root_within && !policy_found {', '  if !no_folder && !root_within {'),
    ('checked_no_folder', '  if !no_folder && checked != FolderCheck::Ok {', '  if checked != FolderCheck::Ok {'),
    # a missing found project answered as a found one
    ('after_found_ignored', '      return ProjectAfter::Found;\n    }\n    None => {}\n',
     '      return ProjectAfter::Found;\n    }\n    None => {\n      return ProjectAfter::Found;\n    }\n'),
    ('after_null_arg', '    return ProjectAfter::Clear;\n  }\n  if project != ProjectArg::Absent {',
     '    return ProjectAfter::Request;\n  }\n  if project != ProjectArg::Absent {'),
    ('disp_any', '      return !t.pending;', '      return true;'),
    ('keep_off_by_one', '    return total - relocation_limit();', '    return total - relocation_limit() + 1;'),
    ('worktree_locked_ignored', '  if has_worktree && !folder_locked(sess_no_folder, folder) {', '  if has_worktree {'),
    ('hold_one_way', '    if h.admin && (h.key_holds_path || h.path_holds_key) {', '    if h.admin && h.key_holds_path {'),
    ('busy_order_swap',
     '  if s.any_running || s.has_run {\n    return Some(Busy::Delegation);\n  }\n  if s.main_applying || s.any_lock || s.any_scheduled {\n    return Some(Busy::Apply);\n  }\n',
     '  if s.main_applying || s.any_lock || s.any_scheduled {\n    return Some(Busy::Apply);\n  }\n  if s.any_running || s.has_run {\n    return Some(Busy::Delegation);\n  }\n'),
    ('term_ended_live', '  if s.term == Some(TermState::Live) {',
     '  if s.term == Some(TermState::Live) || s.term == Some(TermState::Ended) {'),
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
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    n = lambda p: sum(r['status'].startswith(p) for r in results)
    print(f"mutants: {len(results)}, rejected by the compiler {n('rejected')}, detected by cases {n('detected')}, survived {n('SURVIVED')}")
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (root.pruv against the hand)
def types_of(source):
    out = []
    for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', source, re.M | re.S):
        members = [m.strip().removeprefix('pub ') for m in body.split(',') if m.strip()]
        if kind == 'enum':
            members = [re.sub(r'\b\w+: ', '', m) for m in members]
        out.append((kind, name, tuple(members)))
    return out


def fns_of(source, pruv):
    """(name, params, result, body form) per fn; contracts are Pruv-only lines; `&x` and `&[T]` read as the Pruv form."""
    if pruv:
        source = re.sub(r'^ +(?:ensures|requires|invariant|decreases) .*\n', '', source, flags=re.M)
    out = []
    for name, params, result, body in re.findall(
            r'^(?:pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*\{(.*?)^\}$', source, re.M | re.S):
        params = re.sub(r'&\[(\w+)\]', r'Vec<\1>', params).replace('&', '')
        form = [len(re.findall(p, body)) for p in (r'\bwhile\b', r'\bif\b', r'\bmatch\b', r'=>', r'&&', r'\|\|',
                                                  r'==|!=|string_eq\(|\.is_empty\(\)')]
        out.append((name, params, result.strip(), tuple(form)))
    return out


def check_structure():
    """The same types (fields, variants and payload types) and fns (signatures) in file order, and per fn the same count
    of loops, ifs, matches, arms, &&, || and comparisons."""
    hand = re.sub(r'(?m)^[ \t]*//.*\n', '', HAND.read_text())
    root = re.sub(r'(?m)^[ \t]*//.*\n', '', ROOT.read_text())
    differences, counts = 0, []
    for label, h, p in (('types', types_of(hand), types_of(root)), ('fns', fns_of(hand, False), fns_of(root, True))):
        counts.append(len(h))
        for k in range(max(len(h), len(p))):
            a = h[k] if k < len(h) else None
            x = p[k] if k < len(p) else None
            if a != x:
                differences += 1
                print(f'{label} differ: hand {a}\n  root {x}')
    for label, text, got in (('types', hand, counts[0]), ('fns', hand, counts[1])):
        pat = r'^(?:pub )?(?:struct|enum) ' if label == 'types' else r'^(?:pub )?fn '
        declared = len(re.findall(pat, text, re.M))
        if got != declared:
            differences += 1
            print(f'{label}: parser read {got} of {declared}')
    print(f'structure diff vs hand: {differences} ({counts[0]} types, {counts[1]} fns)', flush=True)
    return bool(differences)


# ---------------------------------------------------------------- perf (smoke)
CELLS = [('plan_move', 1000, 'M'), ('plan_move', 100000, 'L'), ('dispatched', 10000, 'L'), ('busy_reason', 1000000, 'tiny')]


def max_rss(exe, cell, n, lane):
    """Max RSS of one process running one lane once (ru_maxrss: KiB on Linux, bytes on macOS)."""
    p = subprocess.Popen([str(exe), 'rss', cell, str(n), lane])
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    return usage.ru_maxrss * (1 if platform.system() == 'Darwin' else 1024)


def run_perf():
    print(f'machine: {platform.system()} {platform.node()}, load {os.getloadavg()[0]:.2f}')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand)')
        for cell, n, size in CELLS:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, str(n)], capture_output=True, text=True,
                               timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {json.loads(x)['lane']: json.loads(x) for x in p.stdout.splitlines()}
            h, s = rows['hand'], rows['pruv']
            hr, sr = max_rss(exe, cell, n, 'hand'), max_rss(exe, cell, n, 'pruv')
            print(f"  {cell:<11} {size:<4} n={n:<7} ns {s['median_ns']}/{h['median_ns']} = "
                  f"{s['median_ns'] / max(h['median_ns'], 1):.3f}x  allocs {s['allocs_per_round']}/{h['allocs_per_round']}  "
                  f"peak heap {s['peak_bytes']}/{h['peak_bytes']}  max RSS {sr}/{hr} = {sr / hr:.3f}x"
                  f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


failed = False
if args.only in (None, 'structure'):
    failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
