"""LMAP-CZ runner: generated cases (boundaries + random) judged by Node on the exact Lair a5814a70 lines, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'a5814a70'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS   # rs/rust and rs/llvm; on rs/llvm the `C` cell (struct-with-String entry result) is off, LGRECOUT-L1

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L')
ap.add_argument('--lair-copy', help='a folder holding the three source files (src/...) at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/subidle.rs'

# The judged lines: (file, first line, text). Each is asserted equal to those lines of the file at LAIR_COMMIT, then they
# are joined into the judge's lair.ts (only types erased by Node). Kept here so a changed source is caught with --lair-copy.
EXCERPTS = [
    ('src/shared/sub-session-types.ts', 9, r'''export const SUB_SESSION_LIMITS = { running: 3, runningMin: 1, runningMax: 8 } as const;
'''),
    ('src/backend/browser-wait.ts', 18, r'''/** 열린 기다림이 하나라도 있는가(하위 대화 한가함 판정이 쓴다). */
export function hasOpenWait(turn: Turn | undefined): boolean {
  return turn?.browser?.waits?.some(item => item.state === 'waiting') ?? false;
}
'''),
    ('src/backend/sub-sessions.ts', 62, r'''/** 지금 동시 상한: 설정 값이 있으면 그 값, 없으면 기본값. 스냅숏 칸과 claim 이 같은 식을 쓴다. */
export function runningLimitOf(settings: Readonly<Pick<AppSettings, 'subSessionRunning'>>): number {
  return settings.subSessionRunning ?? SUB_SESSION_LIMITS.running;
}

/**
 * 마지막 요청에 Codex 비동기 질문이 있는가. 있으면 사람이 답할 일로 보고 보고하지 않는다(질문마다 답이 왔는지는 백엔드가 알 수 없어 보수적으로).
 * 사람이 답하면 새 요청이 생겨 마지막 요청이 바뀌므로 그 요청이 끝날 때 보고된다(docs/notes/codex-async-question-2026-10-14.md).
 */
export function hasOpenQuestion(turn: Turn | undefined): boolean {
  return (turn?.asyncQuestions?.length ?? 0) > 0;
}

/** 하위 대화가 한가한가: 보낼 일도 기다리는 일도 없다. 멈춰 둔(held) 대기는 사람 몫이라 한가함으로 본다. 사람이 돌려주길 기다리는 브라우저 탭(B-617)이 있으면 한가하지 않다. */
export function isIdle(session: Session, deps: IdleDeps): boolean {
  if (deps.isRunning(session.id) || hasOpenQuestion(session.turns.at(-1)) || hasOpenWait(session.turns.at(-1))) return false;
  if (session.queue?.some(item => item.state === 'pending' || item.state === 'waiting')) return false;
  // 직접 위임은 요청과 따로 도는 사람의 일이라 세지 않는다.
  if (session.delegations?.some(item => item.status === 'running' && item.origin !== 'direct')) return false;
  // 계획 승인 대기, 답 안 한 질문(승인 대기 요청)
  if (session.turns.some(turn => turn.plan?.status === 'pending' || turn.status === 'waiting-approval')) return false;
  return !deps.recoveryReserved(session) && !deps.mainApplyReserved(session);
}
'''),
    ('src/backend/sub-sessions.ts', 548, r'''/** 동시 상한에 막힌 하위 대화의 요청이 기다릴 곳: 부모(번호·제목)와 children 표시. */
export function childWait(child: Session, deps: SubSessionDeps): NonNullable<QueuedRequest['waitingFor']> {
  const parentId = child.parent!.sessionId;
  return { sessionId: parentId, title: deps.session(parentId)?.title.trim() || parentId, children: true };
}
'''),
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
    total = 0
    for path, first, text in EXCERPTS:
        want = text.split('\n')[:-1]
        got = source_text(path).split('\n')[first - 1:first - 1 + len(want)]
        for k, (w, h) in enumerate(zip(want, got)):
            assert w == h, f'{path}:{first + k} differs from the judged line\n  judged {w}\n  source {h}'
        assert len(got) == len(want), path
        total += len(want)
    (dst / 'lair.ts').write_text('\n'.join(text for _, _, text in EXCERPTS))
    print(f'source: {total} judged lines in {len(EXCERPTS)} excerpts match {LAIR_COMMIT} line by line')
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


def cs_codes(v):
    return ','.join(str(x) for x in v) if v else '-'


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
        return f"W {cs_codes(waits_of(cs['turn']))}"
    if p == 'I':
        last = cs['turns'][-1] if cs['turns'] else None
        deleg = cs['deleg'] or []
        return ' '.join(['I', str(cs['running']), str(questions_of(last)), cs_codes(waits_of(last)), cs_codes(cs['queue'] or []),
                         cs_codes([d[0] for d in deleg]), cs_codes([d[1] for d in deleg]),
                         cs_codes([t['plan'] for t in cs['turns']]), cs_codes([t['status'] for t in cs['turns']]),
                         str(cs['recovery']), str(cs['apply'])])
    return f"{p} {cs['parent']} {'N' if cs['title'] is None else 'S' + cs['title']}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


CW_RUST = ('{ let w = $m::child_wait(&parent, &ttl); format!("{}|{}|{}", hex_b(w.session_id.bytes_of()), '
           'hex_b(w.title.bytes_of()), w.children as i64) }')
CW_LLVM = '"skip".to_string()'
OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes_of(&self) -> &[u8] { self.as_slice() } }'
# rs/llvm: no struct-with-String entry result (LGRECOUT-L1), so its build drops that one fn (the struct stays)
CW_FN = re.compile(r'// childWait\(child, deps\) as one record.*?\n}\n', re.S)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if backend == 'llvm':
        cut, k = CW_FN.subn('', root.read_text())
        assert k == 1
        lroot = out / 'root.pruv'
        lroot.write_text(cut)
        root = lroot
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'subidle', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@CW@', CW_LLVM if sol['ll'] else CW_RUST)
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
    diffs, skipped = [], 0
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        if s == 'skip':
            skipped += 1
            continue
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, skipped), None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, skipped = res
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'C cells off (LGRECOUT-L1): {skipped}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('limit_default', 'ensures result == 3\n{\n  return 3;', 'ensures result == 4\n{\n  return 4;'),
    ('question_turn', 'return has_turn && async_questions > 0;', 'return async_questions > 0;'),
    ('idle_last_turn', 'has_open_question(len(turn_status) > 0, last_questions)', 'has_open_question(true, last_questions)'),
    ('queue_held', 'if queue[k] == queue_pending() || queue[k] == queue_waiting() {', 'if queue[k] != 1 {'),
    ('deleg_direct', 'if status[k] == delegation_running() && origin[k] != origin_direct() {',
     'if status[k] == delegation_running() {'),
    ('idle_apply', 'return !recovery_reserved && !main_apply_reserved;', 'return !recovery_reserved;'),
    ('nbsp', 'if k + 1 < len(s) && s[k + 1] == 160 {', 'if k + 1 < len(s) && s[k + 1] == 161 {'),
    ('en_quad_range', '((d >= 128 && d <= 138) || d == 168', '((d >= 128 && d <= 139) || d == 168'),
    ('nel_in_set', '  if b == 194 {\n    if k + 1 < len(s) && s[k + 1] == 160 {',
     '  if b == 194 {\n    if k + 1 < len(s) && (s[k + 1] == 160 || s[k + 1] == 133) {'),
    ('bom', 'if c == 187 && d == 191 {', 'if c == 187 && d == 190 {'),
    ('trail_nbsp', 'if k - 2 >= lo && b == 160 && s[k - 2] == 194 {', 'if k - 2 >= lo && b == 160 {'),
    ('trail_3', 'if k - 3 >= lo && space_at(s, k - 3) == 3 {', 'if k - 3 >= lo && space_at(s, k - 3) == 4 {'),
    ('blank_title', 'if hi > lo && is_char_boundary(t, lo)', 'if hi >= lo && is_char_boundary(t, lo)'),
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
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only; counted numbers are REMEAS-n's)
def run_perf():
    for _, backend in LANES:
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
        print(f'\nrs/{backend} perf smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<5} {n:<3} calls {j['calls']:<8} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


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
