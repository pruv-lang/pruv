"""LMAP-DN / LMAP-ABL runner (Lair dc75b4738): generated and fixed cases judged by Node on the exact Lair lines, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check; a small perf smoke against hand.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--cells M,L,T] [--lair-copy DIR]"""
# Ported names, by judged file:
#   src/backend/requests/common.ts: RUNNING
#   src/backend/pending-approval.ts: livePending, waitingKind
#   src/backend/session-run.ts: ENDING_TEXT, ENDING_WIRE, sessionRunOf
#   src/shared/session-run.ts: ATTACHMENTS_PER_REQUEST, SESSION_RUN_BLOCK_CODES, SessionRun, SessionRunBlock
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
LANES = c.PAIRS   # rs/rust and rs/llvm

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L,T')
ap.add_argument('--lair-copy', help='a folder holding the four source files (src/...) at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sesswait.rs'

# Glue (not judged): the i18n key builder `wire` is host text (not ported); a stub lets the ENDING_WIRE line run.
GLUE = 'const wire = (key: string, args?: unknown) => ({ key, args });\n'
# The judged ranges: (file, first line, last line, sha256 of the lines joined by '\n'), cut from the file at LAIR_COMMIT
# by number and joined after GLUE into the judge's lair.ts (only types erased by Node).
RANGES = [
    ('src/backend/requests/common.ts', 13, 13, '8ddb576739102fbc232dc4b1953bc9a128c343b08d962a734d5ae3e24fd898ab'),
    ('src/shared/session-run.ts', 7, 7, '2683eba66640e3af0faac68cef505c87477ecf4d7b8b486d00d539be7405f06e'),
    ('src/shared/session-run.ts', 15, 15, 'ac5a6c3979b1a7c8fbcb3af1cd5f3ea3253508d7a7dfc52374e20e347eedd52a'),
    ('src/backend/pending-approval.ts', 6, 21, '9a5fc01918f6e6242cd17a82775522042a90838d00a06a13e3987bc5fb445eb3'),
    ('src/backend/session-run.ts', 9, 9, '54971eecf4cde93f527652951c6ed3af5d2aefb26df27cb7a5b97920246a0d2f'),
    ('src/backend/session-run.ts', 12, 12, '160733fa89f8c54fcb187dfa85b2ef24a72f29df3402efd1ab0d2a37147841f3'),
    ('src/backend/session-run.ts', 15, 20, '942a7776be3c64f1c18f1c669194667afb63f7e7c606473a5180f194203b23e9'),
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
    for path, first, last_line, want in RANGES:
        text = '\n'.join(source_text(path).split('\n')[first - 1:last_line])
        got = hashlib.sha256(text.encode()).hexdigest()
        assert got == want, f'{path}:{first}-{last_line} sha256 {got} differs from the judged range'
        parts.append(text + '\n')
        total += last_line - first + 1
    (dst / 'lair.ts').write_text(GLUE + '\n'.join(parts))
    print(f'source: {total} judged lines in {len(RANGES)} ranges match {LAIR_COMMIT} (sha256)')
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
    return cases + fixed_cases()


# inputs the random generator rarely makes (LMAPWXWY-T1), appended after the generated cases
def fixed_cases():
    out = []
    one = [[[s, k]] for s in range(4) for k in range(9)]
    for p in 'PK':
        out.append({'p': p, 'earlier': 0, 'terminal': None, 'last': None})
        for st in range(7):
            for a in [None, []] + one:
                out.append({'p': p, 'earlier': 0, 'terminal': None, 'last': last(st, a)})
        # pending first / last / twice (the first wins), and earlier turns holding pending approvals
        for a in ([[0, 2], [1, 0], [2, 0]], [[1, 0], [2, 0], [0, 3]], [[1, 0], [0, 0], [0, 2]], [[1, 0], [0, 3], [0, 0]]):
            for st in (0, 1, 2, 3):
                for earlier in (0, 3):
                    out.append({'p': p, 'earlier': earlier, 'terminal': None, 'last': last(st, a)})
    for term in [None] + [{'state': s} for s in range(-1, 4)]:
        for lst in (None, last(0, None), last(0, []), last(0, [[0, 2]]), last(2, [[0, 0]])):
            out.append({'p': 'K', 'earlier': 0, 'terminal': term, 'last': lst})
    for locked in range(8):
        for ending in (0, 1):
            for storage in ('', ' ', '0', 'disk full'):
                out.append({'p': 'S', 'locked': locked, 'ending': ending, 'storage': storage, 'steer': 0, 'pending': 0})
    for pending in (0, 15, 16, 17, -1, SAFE, LOW):
        out.append({'p': 'S', 'locked': -1, 'ending': 0, 'storage': '', 'steer': 0, 'pending': pending})
    return out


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
    # terminal: `-` none, `n` no state field, else the state code
    term = cs['terminal']
    t = '-' if term is None else 'n' if term['state'] < 0 else str(term['state'])
    return f'K {t} {status} {st} {kd}'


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
RUNNING_BODY = 'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping;'
MUTANTS = [
    ('running_no_stopping', RUNNING_BODY, 'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval;'),
    ('running_body_only', RUNNING_BODY,
     'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Completed;'),
    ('pending_code', 'if vec_get::<Approval>(approvals, i).status == ApprovalStatus::Pending {',
     'if vec_get::<Approval>(approvals, i).status != ApprovalStatus::Accepted {'),
    ('live_ignore_status', 'if !is_running(s) {\n        return None;\n      }', ''),
    ('live_always_none', 'return Some(i);', 'return None;'),
    ('terminal_not_asking', '        None => {}\n      }\n      return None;',
     '        None => {}\n      }\n      return Some(WaitingKind::Approval);'),
    ('kind_no_elicitation', 'if kind == ApprovalKind::Elicitation || kind == ApprovalKind::Question {',
     'if kind == ApprovalKind::Question {'),
    ('kind_first_only', 'vec_get::<Approval>(approvals, i).kind;', 'vec_get::<Approval>(approvals, 0).kind;'),
    ('block_locked_first', '    Some(b) => {\n      return Some(b);\n    }',
     '    Some(b) => {\n      if b != RunBlock::Foreign {\n        return Some(b);\n      }\n    }'),
    ('block_storage_flag', 'if !storage_error_empty {', 'if storage_error_empty {'),
    ('block_ending_code', 'return Some(RunBlock::Ending);', 'return Some(RunBlock::ResultUnknown);'),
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
        print(f'\nrs/{backend} perf smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round and peak heap bytes Pruv/hand)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<5} {n:<3} calls {j['calls']:<8} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak_bytes']}/{h['peak_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
        for n in args.cells.split(','):
            kib = {}
            for side in ('hand', 'pruv'):
                p = subprocess.run([str(exe), 'rss', n, side], capture_output=True, text=True, timeout=600, check=True)
                kib[side] = int(p.stdout)
            print(f"  max RSS {n:<3} pruv {kib['pruv']} hand {kib['hand']} ratio {kib['pruv'] / kib['hand']:.3f}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same types (members with their types) and the same fns in file order, and per fn
    the same count of while / for / if / match / == and != in the body."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()) for m in body.split(',') if m.strip())))
        return out

    def body(src, name, is_pruv):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        text = src[m.start():src.index('\n}\n', m.start())]
        if is_pruv:   # drop the contracts and loop annotations
            text = text[text.index('\n{\n'):]
            text = re.sub(r'(?m)^\s*(invariant|decreases)\b.*$', '', text)
        return text

    def form(text):
        return tuple(len(re.findall(p, text)) for p in (r'\bwhile\b', r'\bfor\b', r'\bif\b', r'\bmatch\b', r'==|!='))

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
        if name in rf:
            h, r = form(body(hand, name, False)), form(body(root, name, True))
            if h != r:
                diffs += 1
                print(f'  {name}: hand while/for/if/match/eq {h}, root {r}')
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
