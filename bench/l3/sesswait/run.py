"""LMAP-DN runner: generated cases (boundaries + random) judged by Node on the exact Lair 2b94c19e lines, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (M/L) against hand.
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
LANES = c.PAIRS   # rs/rust and rs/llvm

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L')
ap.add_argument('--lair-copy', help='a folder holding the four source files (src/...) at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sesswait.rs'

# Glue (not judged): the i18n key builder `wire` is host text (not ported); a stub lets the ENDING_WIRE line run.
GLUE = 'const wire = (key: string, args?: unknown) => ({ key, args });\n'
# The judged lines: (file, first line, text). Each is asserted equal to those lines of the file at LAIR_COMMIT, then they
# are joined after GLUE into the judge's lair.ts (only types erased by Node).
EXCERPTS = [
    ('src/backend/requests/common.ts', 13, r'''export const RUNNING = new Set<TurnStatus>(['running', 'waiting-approval', 'stopping']);
'''),
    ('src/shared/session-run.ts', 7, r'''export const ATTACHMENTS_PER_REQUEST = 16;
'''),
    ('src/shared/session-run.ts', 15, r'''export const SESSION_RUN_BLOCK_CODES = ['foreign', 'restart-required', 'folder', 'engine-retired', 'engine-unknown', 'result-unknown', 'ending', 'storage'] as const;
'''),
    ('src/backend/pending-approval.ts', 6, r'''type Approval = NonNullable<Turn['approvals']>[number];

/** 지금 요청(마지막 턴)과, 그 요청이 도는 중일 때 가장 오래 기다린 승인·질문. */
export function livePending(session: Session): { last: Turn | undefined; approval: Approval | undefined } {
  const last = session.turns.at(-1);
  const approval = last && RUNNING.has(last.status) ? last.approvals?.find(item => item.status === 'pending') : undefined;
  return { last, approval };
}

/** 이 대화의 확인할 일 중 승인·질문 항목 종류. 엔진 터미널은 승인 대기만, 그 밖은 지금 요청의 대기 승인(도구 질문·질문 카드는 question)이다. */
export function waitingKind(session: Session): 'approval' | 'question' | undefined {
  if (session.terminal) return session.terminal.state === 'asking' ? 'approval' : undefined;
  const { approval } = livePending(session);
  if (!approval) return undefined;
  return approval.kind === 'elicitation' || approval.kind === 'question' ? 'question' : 'approval';
}
'''),
    ('src/backend/session-run.ts', 9, r'''export const ENDING_TEXT = '임시 대화를 끝내는 중이야.';
'''),
    ('src/backend/session-run.ts', 12, r'''export const ENDING_WIRE: WireText = wire('wireExtra.session.ending');
'''),
    ('src/backend/session-run.ts', 15, r'''export function sessionRunOf(input: { locked?: SessionRunBlock; ending: boolean; storageError: string; steerFiles: boolean; pending: number }): SessionRun {
  const block = input.locked
    ?? (input.ending ? { code: 'ending' as const, text: ENDING_TEXT, i18n: ENDING_WIRE } : undefined)
    ?? (input.storageError ? { code: 'storage' as const, text: input.storageError } : undefined);
  return { ...(block ? { block } : {}), steerFiles: input.steerFiles, attachSlots: Math.max(0, ATTACHMENTS_PER_REQUEST - input.pending) };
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
    (dst / 'lair.ts').write_text(GLUE + '\n'.join(text for _, _, text in EXCERPTS))
    print(f'source: {total} judged lines in {len(EXCERPTS)} excerpts match {LAIR_COMMIT} line by line')
    return dst


# ---------------------------------------------------------------- cases
SAFE = 2**53 - 1
LOW = -SAFE + 16   # attach_slots' lowest pending: 16 - pending stays a JS safe integer (KD-1 below that)


def last(status, approvals):
    return {'status': status, 'approvals': approvals}


def r_approvals(r):
    if r.random() < 0.15:
        return None
    n = r.randint(0, 6)
    # bias away from pending so the walk goes past the first item
    return [[r.choice([0, 1, 1, 2, 2, 3]), r.randint(0, 8)] for _ in range(n)]


def r_session(r, p):
    cs = {'p': p, 'earlier': r.randint(0, 3), 'terminal': None,
          'last': None if r.random() < 0.1 else last(r.randint(0, 6), r_approvals(r))}
    if p == 'K' and r.random() < 0.25:
        cs['terminal'] = {'state': r.randint(-1, 3)}
    return cs


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}] + [{'p': 'R', 'status': s} for s in range(-1, 7)]
    # sessions: every last status x approval shapes, with and without earlier turns (their pending must not count)
    shapes = [None, [], [[0, 0]], [[1, 0]], [[1, 2], [0, 3]], [[2, 0], [3, 1], [0, 2], [0, 4]], [[1, 0], [2, 0], [3, 0]]]
    shapes += [[[0, k]] for k in range(9)] + [[[1, 2], [0, k]] for k in range(9)]
    for p in 'PK':
        for earlier in (0, 2):
            cases.append({'p': p, 'earlier': earlier, 'terminal': None, 'last': None})
            for st in range(7):
                for a in shapes:
                    cases.append({'p': p, 'earlier': earlier, 'terminal': None, 'last': last(st, a)})
    # the terminal wins over any approval
    for term in range(-1, 4):
        for lst in (None, last(0, [[0, 0]]), last(1, [[0, 3]]), last(3, None)):
            cases.append({'p': 'K', 'earlier': 1, 'terminal': {'state': term}, 'last': lst})
    # sessionRunOf: every locked code x ending x storage text, pending boundaries
    for locked in range(-1, 8):
        for ending in (0, 1):
            for storage in ('', 'disk full', ' ', '0'):
                cases.append({'p': 'S', 'locked': locked, 'ending': ending, 'storage': storage, 'steer': locked % 2 == 0, 'pending': 3})
    for pending in [0, 1, 15, 16, 17, 100, -1, -16, SAFE, LOW, LOW + 1, 2**31, -(2**31)]:
        for steer in (0, 1):
            cases.append({'p': 'S', 'locked': -1, 'ending': 0, 'storage': '', 'steer': steer, 'pending': pending})
    for _ in range(args.random):
        k = r.random()
        if k < 0.05:
            cases.append({'p': 'R', 'status': r.randint(-1, 6)})
        elif k < 0.4:
            cases.append(r_session(r, 'P'))
        elif k < 0.75:
            cases.append(r_session(r, 'K'))
        else:
            pending = r.randint(-20, 40) if r.random() < 0.8 else r.randint(LOW, SAFE)
            cases.append({'p': 'S', 'locked': r.randint(-1, 7) if r.random() < 0.4 else -1, 'ending': int(r.random() < 0.3),
                          'storage': r.choice(['', '', 'x', 'storage failed']), 'steer': int(r.random() < 0.5), 'pending': pending})
    return cases


def cs_codes(v):
    return ','.join(str(x) for x in v) if v else '-'


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'R':
        return f"R {cs['status']}"
    if p == 'S':
        return f"S {cs['locked']} {cs['ending']} {int(cs['storage'] == '')} {cs['pending']}"
    # the host's read of the session: last status (-1 no turn), approvals [] when absent, terminal flags
    lt = cs['last']
    status = -1 if lt is None else lt['status']
    ap_ = [] if lt is None or lt['approvals'] is None else lt['approvals']
    st, kd = cs_codes([a[0] for a in ap_]), cs_codes([a[1] for a in ap_])
    if p == 'P':
        return f'P {status} {st}'
    term = cs['terminal']
    return f"K {int(term is not None)} {int(term is not None and term['state'] == 2)} {status} {st} {kd}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'sesswait', str(out))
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
    ('running_no_stopping', 'return status == turn_running() || status == turn_waiting_approval() || status == turn_stopping();',
     'return status == turn_running() || status == turn_waiting_approval();'),
    ('running_body_only', 'return status == turn_running() || status == turn_waiting_approval() || status == turn_stopping();',
     'return status == turn_running() || status == turn_waiting_approval() || status == 3;'),
    ('pending_code', 'if approval_status[k] == approval_pending() {', 'if approval_status[k] != 1 {'),
    ('live_ignore_status', 'if last_status < 0 || !is_running(last_status) {\n    return -1;',
     'if last_status < 0 {\n    return -1;'),
    ('live_always_none', '      return k;\n', '      return -1;\n'),
    ('terminal_not_asking', '      return wait_approval();\n    }\n    return wait_none();',
     '      return wait_approval();\n    }\n    return wait_approval();'),
    ('kind_no_elicitation', 'if kind == kind_elicitation() || kind == kind_question() {', 'if kind == kind_question() {'),
    ('kind_first_only', 'let kind: i64 = approval_kind[i];', 'let kind: i64 = approval_kind[0];'),
    ('block_locked_first', 'if locked_code >= 0 {\n    return locked_code;\n  }\n  if ending != 0 {',
     'if locked_code > 0 {\n    return locked_code;\n  }\n  if ending != 0 {'),
    ('block_storage_flag', 'if storage_error_empty == 0 {', 'if storage_error_empty != 0 {'),
    ('block_ending_code', 'ensures result == 6\n{\n  return 6;', 'ensures result == 5\n{\n  return 5;'),
    ('slots_limit', 'ensures result == 16\n{\n  return 16;', 'ensures result == 15\n{\n  return 15;'),
    ('slots_floor', 'if left < 0 {\n    return 0;', 'if left < -1 {\n    return 0;'),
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
                print(f"  {lane[:-5]:<5} {n:<3} calls {j['calls']:<8} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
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
