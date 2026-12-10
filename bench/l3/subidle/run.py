"""Runner: generated cases (fixed + boundaries + random) judged by Node on the Lair lines at LAIR_COMMIT, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; a small perf smoke (M/L) against hand.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-verify]

Judged Lair code (RANGES holds line numbers and sha256 only, no Lair text):
- src/shared/sub-session-types.ts: `SUB_SESSION_LIMITS`
- src/backend/browser-wait.ts: `hasOpenWait`
- src/backend/sub-sessions.ts: `runningLimitOf`, `hasOpenQuestion`, `isIdle` (its deps are `IdleDeps`), `childWait`
  (its deps are `SubSessionDeps`)
"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
spec = importlib.util.spec_from_file_location('llvm_lto', REPO / 'tests/llvm_lto.py')
llvm_lto = importlib.util.module_from_spec(spec); spec.loader.exec_module(llvm_lto)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L')
ap.add_argument('--lair-copy', help='a folder holding the three source files (src/...) at LAIR_COMMIT')
ap.add_argument('--no-verify', action='store_true', help='mutants: pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/subidle.rs'

# (file, first line, last line, sha256 of those lines joined by '\n' with no final newline)
RANGES = [
    ('src/shared/sub-session-types.ts', 9, 9,
     '4be696f52b4dd5a4435235286aa60e6b550837fc8685ad8075a962771a8647b3'),
    ('src/backend/browser-wait.ts', 18, 21,
     '92e33782205bffa977ff1c565e9aac20b710982c2d6b57d9099459f6ee261075'),
    ('src/backend/sub-sessions.ts', 66, 88,
     'ec65616c6b843a8d66d0197007577ba36718fcee238c5318bd68957c37583e29'),
    ('src/backend/sub-sessions.ts', 554, 558,
     '557ba99b638c135acbf74b05855bd08e5e432c0257268f81c35c734114438259'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, total = [], 0
    for path, first, last, digest in RANGES:
        lines = source_text(path).split('\n')[first - 1:last]
        text = '\n'.join(lines)
        assert len(lines) == last - first + 1 and hashlib.sha256(text.encode('utf-8')).hexdigest() == digest, \
            f'{path}:{first}-{last} differs from {LAIR_COMMIT}'
        parts.append(text)
        total += len(lines)
    (dst / 'lair.ts').write_text('\n'.join(parts) + '\n')
    print(f'source: {total} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


# every member of String.prototype.trim's set, and near misses (U+0085 NEL and U+180E are not in it since ES2016 /
# Unicode 6.3; U+200B, U+2060 are not spaces; partial UTF-8 lookalikes share lead bytes)
SPACES = ['\t', '\n', '\v', '\f', '\r', ' ', ' ', ' '] + [chr(x) for x in range(0x2000, 0x200b)] + \
    [' ', ' ', ' ', ' ', '　', '﻿']
NEAR = ['\u0085', '᠎', '​', '‌', '⁠', '‧', '‪', '‰', '⁞', '、', '﻾',
        '¡', 'ᚁ', 'Â', 'x', '가', '😀', '\x00', '\x1f', '\x7f', '\x08', '\x0e']
TITLES = ['', ' ', '  ', 'a', ' a ', 'Parent', '  Parent  ', '\tParent\n', '　부모 대화　', '﻿x﻿',
          '  ', 'a b', ' a b ', '\u0085x\u0085', '᠎x', 'x​', '😀', ' 😀 ', '  ',
          ' x', 'x ', '   x ', ' ', 'é ', ' é', '　']


def r_text(r, k):
    out = []
    for _ in range(k):
        x = r.random()
        out.append(r.choice(SPACES) if x < 0.4 else r.choice(NEAR) if x < 0.55 else r.choice('abc 가😀'))
    return ''.join(out)


def turn(status=3, plan=-1, questions=None, browser=None):
    return {'status': status, 'plan': plan, 'questions': questions, 'browser': browser}


def r_turn(r, last=False):
    q = None if r.random() < 0.5 else r.choice([0, 0, 1, 2])
    b = None if r.random() < 0.4 else {'waits': None} if r.random() < 0.2 else \
        {'waits': [r.choice([0, 1, 1, 2, 2]) for _ in range(r.randint(0, 4))]}
    return turn(r.choice([0, 1, 2, 3, 3, 3, 4, 5, 6]), r.choice([-1, -1, -1, 0, 1, 2, 3]), q, b)


def r_idle(r):
    n = r.randint(0, 5)
    turns = [r_turn(r) for _ in range(n)]
    # bias toward the idle side so each later check is reached
    for t in turns:
        if r.random() < 0.7:
            t['status'] = r.choice([3, 4, 5]); t['plan'] = r.choice([-1, 1, 2, 3])
            if r.random() < 0.7:
                t['questions'] = None if r.random() < 0.5 else 0
                t['browser'] = None
    queue = None if r.random() < 0.3 else [r.choice([1, 1, 1, 0, 2]) for _ in range(r.randint(0, 3))]
    deleg = None if r.random() < 0.3 else [[r.choice([0, 1, 2, 3, 4, 5, 6]), r.choice([-1, 0, 1, 1])] for _ in range(r.randint(0, 3))]
    return {'p': 'I', 'running': int(r.random() < 0.1), 'recovery': int(r.random() < 0.1), 'apply': int(r.random() < 0.1),
            'turns': turns, 'queue': queue, 'deleg': deleg}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'L', 'set': 0, 'n': 0}] + [{'p': 'L', 'set': 1, 'n': n} for n in [0, 1, 3, 8, 9, -1, 2**53 - 1, -(2**53 - 1)]]
    for t in [None, turn(), turn(questions=0), turn(questions=1), turn(questions=5)]:
        cases.append({'p': 'Q', 'turn': t})
    for t in [None, turn(), turn(browser={'waits': None}), turn(browser={'waits': []}), turn(browser={'waits': [0]}),
              turn(browser={'waits': [1, 2]}), turn(browser={'waits': [1, 2, 0]}), turn(browser={'waits': [0, 0]})]:
        cases.append({'p': 'W', 'turn': t})
    base = {'p': 'I', 'running': 0, 'recovery': 0, 'apply': 0, 'turns': [], 'queue': None, 'deleg': None}
    edits = [{}, {'running': 1}, {'recovery': 1}, {'apply': 1}, {'queue': []}, {'deleg': []}]
    edits += [{'turns': [turn(status=s)]} for s in range(7)]
    edits += [{'turns': [turn(plan=p)]} for p in range(-1, 4)]
    edits += [{'turns': [turn(questions=1), turn()]}, {'turns': [turn(), turn(questions=1)]},
              {'turns': [turn(browser={'waits': [0]}), turn()]}, {'turns': [turn(), turn(browser={'waits': [2, 0]})]},
              {'turns': [turn(), turn(browser={'waits': None})]}, {'turns': [turn(status=1), turn()]},
              {'turns': [turn(plan=0), turn(status=4)]}]
    edits += [{'queue': [q]} for q in range(3)] + [{'queue': [1, 1, 2]}]
    edits += [{'deleg': [[s, o]]} for s in range(7) for o in (-1, 0, 1)] + [{'deleg': [[0, 1], [1, 0], [0, 0]]}]
    cases += [{**base, **e} for e in edits]
    for t in TITLES + [s for s in SPACES] + [f'{s}x{s}' for s in SPACES] + [f'{s}x{s}' for s in NEAR] + ['x' + ''.join(SPACES)]:
        for parent in ['p1', '', 'sess-가']:
            cases.append({'p': 'C', 'parent': hx(parent), 'title': hx(t)})
    cases += [{'p': 'C', 'parent': hx(p), 'title': None} for p in ['p1', '', 'sess-가', ' p ']]
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'L', 'set': int(r.random() < 0.7), 'n': r.randint(-5, 20)})
        elif k < 0.2:
            cases.append({'p': r.choice('QW'), 'turn': None if r.random() < 0.15 else r_turn(r)})
        elif k < 0.6:
            cases.append(r_idle(r))
        else:
            cases.append({'p': 'C', 'parent': hx(r_text(r, r.randint(0, 3))),
                          'title': None if r.random() < 0.1 else hx(r_text(r, r.randint(0, 8)))})
    # every C case also as D (the three field entries, both back ends)
    cases += [{**cs, 'p': 'D'} for cs in cases if cs['p'] == 'C']
    return cases


def fixed_cases():
    """Inputs the random generator rarely makes (LMAPWXWY-T1), counted apart."""
    base = {'p': 'I', 'running': 0, 'recovery': 0, 'apply': 0, 'turns': [], 'queue': None, 'deleg': None}
    # no turns, with a non-empty queue / delegation list
    edits = [{'queue': [q]} for q in range(3)] + [{'deleg': [[0, o]]} for o in (-1, 0, 1)]
    # one turn that is both plan-pending and waiting-approval
    edits += [{'turns': [turn(status=1, plan=0)]}]
    # a running delegation with each origin (absent, tool, direct), and a non-blocking approved plan
    edits += [{'turns': [turn()], 'deleg': [[0, o]]} for o in (-1, 0, 1)] + [{'turns': [turn(plan=1)]}]
    # every queue state alone
    edits += [{'turns': [turn()], 'queue': [q]} for q in range(3)]
    # the last turn has (closed) waits, an earlier turn has questions that must not count
    edits += [{'turns': [turn(questions=1), turn(browser={'waits': [1]})]}]
    cases = [{**base, **e} for e in edits]
    # one 3-byte trim member alone; trim members meeting at the cut bounds; near misses ending in a trim lead byte
    titles = ['\u3000', '\ufeff', '\u00a0\u3000', '\u3000\u00a0', '\u2000x\u2000', 'x\u3001', '\u3001', 'x\u00c2', '\u00a1']
    cases += [{'p': 'C', 'parent': hx('p1'), 'title': hx(t)} for t in titles]
    cases += [{'p': 'C', 'parent': hx(''), 'title': None}]
    cases += [{**cs, 'p': 'D'} for cs in cases if cs['p'] == 'C']
    return cases


WAIT = ['Waiting', 'Returned', 'Closed']
QUEUE = ['Pending', 'Held', 'Waiting']
DELEG = ['Running', 'Completed', 'Failed', 'Timeout', 'Stopped', 'Interrupted', 'Unknown']
ORIGIN = ['Tool', 'Direct']
PLAN = ['Pending', 'Approved', 'Dismissed', 'Superseded']
TURN = ['Running', 'WaitingApproval', 'Stopping', 'Completed', 'Failed', 'Interrupted', 'Unknown']


def joined(words):
    return ','.join(words) or '-'


def waits_of(t):
    """the host's read of turn?.browser?.waits: [] when a link is absent"""
    return [] if t is None or t['browser'] is None or t['browser']['waits'] is None else t['browser']['waits']


def questions_of(t):
    return 0 if t is None or t['questions'] is None else t['questions']


def harness_line(cs):
    p = cs['p']
    if p == 'L':
        return f"L {cs['set']} {cs['n']}"
    if p == 'Q':
        return f"Q {int(cs['turn'] is not None)} {questions_of(cs['turn'])}"
    if p == 'W':
        return f"W {joined(WAIT[w] for w in waits_of(cs['turn']))}"
    if p == 'I':
        last = cs['turns'][-1] if cs['turns'] else None
        deleg = cs['deleg'] or []
        delegs = (DELEG[st] + ':' + ('-' if o < 0 else ORIGIN[o]) for st, o in deleg)
        turns = (('-' if t['plan'] < 0 else PLAN[t['plan']]) + ':' + TURN[t['status']] for t in cs['turns'])
        return ' '.join(['I', str(cs['running']), str(questions_of(last)), joined(WAIT[w] for w in waits_of(last)),
                         joined(QUEUE[q] for q in cs['queue'] or []), joined(delegs), joined(turns),
                         str(cs['recovery']), str(cs['apply'])])
    return f"{p} {cs['parent']} {'N' if cs['title'] is None else 'S' + cs['title']}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes_of(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None, verify=True):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + ([] if verify else ['--no-verify'])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-C', 'opt-level=3', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    generated, fixed = gen_cases(), fixed_cases()
    print(f'cases: {len(generated)} generated + {len(fixed)} fixed')
    cases = generated + fixed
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
    for _, backend in LANES:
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
    ('limit_default', 'ensures result == 3\n{\n  return 3;', 'ensures result == 4\n{\n  return 4;'),
    ('question_turn', 'return has_turn && async_questions > 0;', 'return async_questions > 0;'),
    ('idle_last_turn', 'has_open_question(len(turns) > 0, last_questions)', 'has_open_question(true, last_questions)'),
    ('queue_held', 'if q.state == QueueState::Pending || q.state == QueueState::Waiting {',
     'if q.state == QueueState::Pending || q.state == QueueState::Waiting || q.state == QueueState::Held {'),
    ('deleg_direct', 'if d.status == DelegStatus::Running && !direct {', 'if d.status == DelegStatus::Running {'),
    ('idle_apply', 'return !recovery_reserved && !main_apply_reserved;', 'return !recovery_reserved;'),
    ('nbsp', 'if k + 1 < len(s) && s[k + 1] == 160 {', 'if k + 1 < len(s) && s[k + 1] == 161 {'),
    ('en_quad_range', '((d >= 128 && d <= 138) || d == 168', '((d >= 128 && d <= 139) || d == 168'),
    ('nel_in_set', '  if b == 194 {\n    if k + 1 < len(s) && s[k + 1] == 160 {',
     '  if b == 194 {\n    if k + 1 < len(s) && (s[k + 1] == 160 || s[k + 1] == 133) {'),
    ('bom', 'if c == 187 && d == 191 {', 'if c == 187 && d == 190 {'),
    ('trail_nbsp', 'if k >= lo + 2 && b == 160 && s[k - 2] == 194 {', 'if k >= lo + 2 && b == 160 {'),
    ('trail_3', 'space_at(s, k - 3) == Some(3) {', 'space_at(s, k - 3) == Some(2) {'),
    ('blank_title', 'if hi > lo && is_char_boundary(t, i64(lo))', 'if hi >= lo && is_char_boundary(t, i64(lo))'),
    ('origin-absent-direct', 'Some(o) => { direct = o == Origin::Direct; },\n      None => { }',
     'Some(o) => { direct = o == Origin::Direct; },\n      None => { direct = true; }'),
    ('plan-approved-blocks', 'pending = p == PlanStatus::Pending;',
     'pending = p == PlanStatus::Pending || p == PlanStatus::Approved;'),
]


def run_mutants(cases, expect):
    verify = not args.no_verify
    mdir = WORK / ('mutants' if verify else 'mutants_noverify')
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'{mdir.name}_{name}', d / 'root.pruv', verify)
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    rejected = sum(r['status'].startswith('rejected') for r in results)
    survived = [r['mutant'] for r in results if r['status'] == 'SURVIVED']
    print(f'mutants ({"verified" if verify else "--no-verify"}): {len(results)} total, {rejected} rejected by pruvc, '
          f'{len(results) - rejected - len(survived)} killed by cases, {len(survived)} survived {survived}')
    return bool(survived)


# ---------------------------------------------------------------- perf (smoke only; counted numbers are REMEAS-n's)
def memory(exe, cell, lane):
    """Max RSS (KB) of a process that runs one lane once."""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    return usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss


def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand '
              'allocations per round, peak heap bytes, max RSS KB)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                print(f"  {name:<5} {n} pruv {j['per_call_ns']} hand {h['per_call_ns']} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak_bytes']}/{h['peak_bytes']} rss {memory(exe, n, lane)}/{memory(exe, n, name + '_hand')}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)
                failed |= j['check'] != h['check']
    return failed


def check_structure():
    """root.pruv against the hand: the same fns and types (with member names) in file order, and per fn the same count
    of loops, ifs, matches and `==` comparisons."""
    def clean(path):
        return re.sub(r'//[^\n]*', '', path.read_text())

    hand, pruv = clean(HAND), clean(ROOT)
    fn = r'^(?:pub )?fn (\w+)'

    def types(src):
        found = re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)
        return [(kind, name, tuple(m.strip().removeprefix('pub ').split(':')[0] for m in body.split(',') if m.strip()))
                for kind, name, body in found]

    def form(src, name, is_pruv):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        body = src[start:src.index('\n}\n', start)]
        if is_pruv:
            # contracts, invariants and proof statements have no hand counterpart
            body = body[body.index('\n{\n'):]
            body = re.sub(r'(?m)^\s*(?:invariant|decreases|assert|ghost)\b.*$', '', body)
        else:
            body = body[body.index('{'):]
        return tuple(len(re.findall(p, body)) for p in (r'\b(?:while|for) ', r'\bif ', r'\bmatch ', r' == '))

    diffs = 0
    hand_fns, pruv_fns = re.findall(fn, hand, re.M), re.findall(fn, pruv, re.M)
    if hand_fns != pruv_fns:
        diffs += 1
        print(f'fns differ: hand {hand_fns}\n  root {pruv_fns}')
    if types(hand) != types(pruv):
        diffs += 1
        print(f'types differ: hand {types(hand)}\n  root {types(pruv)}')
    for name in hand_fns:
        if name not in pruv_fns:
            continue
        h, p = form(hand, name, False), form(pruv, name, True)
        if h != p:
            diffs += 1
            print(f'  {name}: hand loops/if/match/== {h}, root {p}')
    print(f'structure diff vs hand: {diffs} ({len(hand_fns)} fns, {len(types(hand))} types)')
    return bool(diffs)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
