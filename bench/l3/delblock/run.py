"""LMAP-DT / LMAP-ABM runner (Lair dc75b4738): generated and fixed cases judged by Node on the exact Lair lines, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check; a small perf smoke against hand.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--cells M,L,T] [--lair-copy DIR]"""
# Ported names, by judged file:
#   src/backend/requests/common.ts: RUNNING
#   src/backend/session-delete-block.ts: deleteBlocker, keptFilesOf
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
ap.add_argument('--lair-copy', help='a folder holding the two source files (src/...) at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/delblock.rs'

# Glue (not judged): the i18n key builder `wire` and the error type `WireError` are host side (not ported); stubs let
# the deleteBlocker lines run and let the judge read the key back.
GLUE = ('const wire = (key: string, args?: unknown) => ({ key, args });\n'
        'export class WireError { wire: { key: string }; text: string; constructor(wire: { key: string }, text: string) '
        '{ this.wire = wire; this.text = text; } }\n')
# The judged ranges: (file, first line, last line, sha256 of the lines joined by '\n'), cut from the file at LAIR_COMMIT
# by number and joined after GLUE into the judge's lair.ts (only types erased by Node).
RANGES = [
    ('src/backend/requests/common.ts', 13, 13, '8ddb576739102fbc232dc4b1953bc9a128c343b08d962a734d5ae3e24fd898ab'),
    ('src/backend/session-delete-block.ts', 6, 21, '031087be0772e49afee14a2541aef0dd13ed85b558cb5865228fe6cc087fb82e'),
    ('src/backend/session-delete-block.ts', 40, 51, '3fda96deeb25d7e8f10c0b01e24cbcf790877732d798bb94e16dd246ab3d2745'),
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
# ids: case variants (one key), non-ASCII whose toLowerCase differs from the ASCII fold (KD-1), empty
IDS = ['abc', 'ABC', 'aBc', 'abd', '', 'a', 'A', 'Z', 'z', '@', '[', '`', '{', 'file-1.PNG', 'FILE-1.png',
       'Ä', 'ä', 'İ', 'i̇', 'i', 'I', 'K', 'k', 'ẞ', 'ß', 'Σ', 'σ', 'ς', 'ÀB', 'àb', 'Àb', '한글A', '한글a', '😀X', '😀x']


def r_att(r, n):
    return [[r.choice(IDS) if r.random() < 0.7 else ''.join(r.choice('aAbB.-é') for _ in range(r.randint(0, 4))),
             int(r.random() < 0.7)] for _ in range(n)]


def r_list(r, n):
    return None if r.random() < 0.15 else r_att(r, r.randint(0, n))


def r_kept(r):
    return {'p': 'F', 'turns': [r_list(r, 4) for _ in range(r.randint(0, 4))],
            'queue': None if r.random() < 0.3 else [r_list(r, 3) for _ in range(r.randint(0, 3))],
            'pending': r_list(r, 3), 'excluded': r_list(r, 3)}


def blk(flags=(0, 0, 0), comps=None, active=0, turns=(), delegs=None, host=0, pending=0):
    return {'p': 'D', 'backup': flags[0], 'importing': flags[1], 'preparing': flags[2], 'comps': comps, 'active': active,
            'turns': list(turns), 'delegs': delegs, 'host': host, 'pending': pending}


def r_block(r):
    f = lambda q: int(r.random() < q)
    comps = None if r.random() < 0.2 else [[r.choice([0, 1, 1, 2, 3, 4]), f(0.4), f(0.4)] for _ in range(r.randint(0, 5))]
    delegs = None if r.random() < 0.2 else [r.choice([0, 1, 2, 3, 4, 5, 6]) for _ in range(r.randint(0, 4))]
    return blk((f(0.1), f(0.1), f(0.1)), comps, f(0.2), [r.choice([0, 1, 2, 3, 3, 4, 5, 6]) for _ in range(r.randint(0, 5))],
               delegs, f(0.3), f(0.4))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # deleteBlocker: every flag combination x compaction shapes x turn / delegation shapes
    comp_shapes = [None, [], [[1, 1, 1]], [[0, 0, 0]], [[0, 1, 0]], [[0, 0, 1]], [[0, 1, 1]],
                   [[1, 1, 1], [0, 0, 1], [0, 1, 0]], [[2, 1, 1], [3, 0, 0], [4, 1, 1], [0, 0, 0]]]
    for b in range(8):
        flags = ((b >> 2) & 1, (b >> 1) & 1, b & 1)
        for comps in comp_shapes:
            cases.append(blk(flags, comps, 1, [0], [0], 1, 1))
            cases.append(blk(flags, comps))
    for st in range(7):
        for active in (0, 1):
            cases.append(blk(turns=[3, st], active=active, delegs=[0], host=1, pending=1))
            cases.append(blk(turns=[st], active=active))
    for delegs in (None, [], [0], [1, 2, 3, 4, 5, 6], [6, 5, 0], [1, 1]):
        for host in (0, 1):
            for pending in (0, 1):
                cases.append(blk(turns=[3, 4, 5, 6], delegs=delegs, host=host, pending=pending))
    # keptFilesOf: each source alone, absent / empty lists, repeats across sources, case-only repeats, KD-1 ids
    one = [['abc', 1]]
    for src in range(4):
        cs = {'p': 'F', 'turns': [], 'queue': None, 'pending': None, 'excluded': None}
        key = ('turns', 'queue', 'pending', 'excluded')[src]
        cs[key] = [one] if key in ('turns', 'queue') else one
        cases.append(cs)
    cases.append({'p': 'F', 'turns': [], 'queue': None, 'pending': None, 'excluded': None})
    cases.append({'p': 'F', 'turns': [None, []], 'queue': [None, []], 'pending': [], 'excluded': []})
    cases.append({'p': 'F', 'turns': [[['ABC', 0], ['abc', 1]], [['aBc', 1]]], 'queue': [[['AbC', 1]]],
                  'pending': [['abc', 1]], 'excluded': [['x', 1], ['X', 1]]})
    cases.append({'p': 'F', 'turns': [[['x', 0], ['y', 0]]], 'queue': [[['x', 0]]], 'pending': [['y', 1]], 'excluded': [['x', 1]]})
    for a, b in [('Ä', 'ä'), ('İ', 'i̇'), ('K', 'k'), ('ẞ', 'ß'), ('Σ', 'σ'), ('Σ', 'ς'), ('İ', 'i'), ('I', 'i'), ('', ''),
                 ('ÀB', 'àb'), ('한글A', '한글a'), ('😀X', '😀x'), ('@', '`'), ('[', '{')]:
        cases.append({'p': 'F', 'turns': [[[a, 1]]], 'queue': None, 'pending': [[b, 1]], 'excluded': None})
    for _ in range(args.random):
        cases.append(r_block(r) if r.random() < 0.4 else r_kept(r))
    return cases + fixed_cases()


# inputs the random generator rarely makes (LMAPWXWY-T1), appended after the generated cases
def fixed_cases():
    out = []
    # every flag alone, and all on
    for k in range(6):
        on = [int(j == k) for j in range(6)]
        out.append(blk(tuple(on[:3]), None, on[3], [], None, on[4], on[5]))
    out.append(blk((1, 1, 1), None, 1, [], None, 1, 1))
    # compactions absent / empty / one running of each restart x kind / after a completed one / two running (first wins)
    comps = [None, []]
    for restart in (0, 1):
        for kind in (0, 1):
            comps.append([[0, restart, kind]])
            comps.append([[1, 1 - restart, 1 - kind], [0, restart, kind]])
            comps.append([[0, restart, kind], [0, 1 - restart, 1 - kind]])
    out += [blk(comps=x) for x in comps]
    # turns of each status with active false
    out += [blk(turns=[st]) for st in range(7)]
    # delegations absent / empty / each status / a running record with the host flag
    out += [blk(delegs=x) for x in [None, []] + [[st] for st in range(7)]]
    out.append(blk(delegs=[0], host=1))

    def kept(turns=(), queue=None, pending=None, excluded=None):
        return {'p': 'F', 'turns': list(turns), 'queue': queue, 'pending': pending, 'excluded': excluded}

    out.append(kept())
    out.append(kept([[]], [[]], [], []))
    out.append(kept([[['a', 0], ['b', 0]]], [[['A', 0]]], [['b', 0]], [['a', 0]]))
    out.append(kept([[['A', 1]]], [[['a', 1]]], [['A', 1]], [['a', 1]]))
    out.append(kept([[['a', 0]]], [[['A', 1]]], [['a', 1]]))
    out.append(kept(pending=[['one', 1]]))
    controls = [chr(k) for k in range(32)]
    out.append(kept([[[ch, 1] for ch in controls]], pending=[[ch, 1] for ch in controls]))
    out += [kept([[['X' + ch, 1], ['x' + ch, 1]]]) for ch in controls]
    for a, b in [('Ä', 'ä'), ('İ', 'i̇'), ('K', 'k'), ('ẞ', 'ß'), ('Σ', 'σ'), ('Σ', 'ς'), ('\u212a', 'k')]:
        out.append(kept([[[a, 1], [b, 1], [a, 1]]], excluded=[[b, 1]]))
    return out


def cs_codes(v):
    return ','.join(str(x) for x in v) if v else '-'


def flat_atts(cs):
    out = []
    for lst in cs['turns']:
        out += lst or []
    for lst in cs['queue'] or []:
        out += lst or []
    out += cs['pending'] or []
    out += cs['excluded'] or []
    return out


def harness_line(cs):
    if cs['p'] == 'D':
        comps = cs['comps'] or []
        return ' '.join(str(x) for x in ['D', cs['backup'], cs['importing'], cs['preparing'], cs_codes([k[0] for k in comps]),
                                          cs_codes([k[1] for k in comps]), cs_codes([k[2] for k in comps]), cs['active'],
                                          cs_codes(cs['turns']), cs_codes(cs['delegs'] or []), cs['host'], cs['pending']])
    atts = flat_atts(cs)
    if not atts:
        return 'F - -'
    return 'F ' + ','.join(a[0].encode().hex() or '_' for a in atts) + ' ' + cs_codes([a[1] for a in atts])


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
        extra, err = g.build_llvm_objects(sol['ll'], 'delblock', str(out))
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
    """expect: (lair, spec) per case. KD-1: `F` cases where Lair's Unicode toLowerCase and the ASCII fold disagree."""
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [tuple(line.split('\t')) for line in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    kd = sum(1 for cs, (l, s) in zip(cases, expect) if l != s)
    assert all(cs['p'] == 'F' for cs, (l, s) in zip(cases, expect) if l != s)
    print(f'judge: {len(cases)} cases, {kd} where Lair differs from the spec (all KD-1, `F` with non-ASCII case pairs)')
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, (_, want), line in zip(cases, expect, got):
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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by} (vs the spec column)')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
RUNNING_BODY = 'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping;'
RESTART = '      if vec_get::<Compaction>(compactions, r).restart {\n        return Some(DeleteBlock::RestartSummary);\n      }\n'
KIND = ('      match vec_get::<Compaction>(compactions, r).kind {\n        Some(k) => {\n          if k == CompKind::Summary {\n'
        '            return Some(DeleteBlock::HandoffSummary);\n          }\n        }\n        None => {}\n      }\n')
MUTANTS = [
    ('running_no_stopping', RUNNING_BODY, 'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval;'),
    ('flag_order', 'return Some(DeleteBlock::Importing);', 'return Some(DeleteBlock::Preparing);'),
    ('comp_completed_too', 'if vec_get::<Compaction>(compactions, i).status == CompStatus::Running {',
     'if vec_get::<Compaction>(compactions, i).status != CompStatus::Failed {'),
    ('restart_before_kind', RESTART + KIND, KIND + RESTART),
    ('kind_first_comp', 'match vec_get::<Compaction>(compactions, r).kind {', 'match vec_get::<Compaction>(compactions, 0).kind {'),
    ('active_ignored', 'if state.active || any_turn_running(turns) {', 'if any_turn_running(turns) {'),
    ('host_ignored', 'if any_delegation_running(delegations) || state.delegation_running {',
     'if any_delegation_running(delegations) {'),
    ('pending_ignored', '  if state.pending_result {\n    return Some(DeleteBlock::PendingResult);\n  }\n', ''),
    ('keep_reference', 'if f.mode == Mode::Copy {', 'if f.mode == Mode::Copy || f.mode == Mode::Reference {'),
    ('no_dedupe', 'if !set_contains::<String>(seen, buf) {', 'if true {'),
    ('no_fold', 'if c >= 65 && c <= 90 {', 'if c >= 65 && c < 65 {'),
    ('fold_range', 'if c >= 65 && c <= 90 {', 'if c >= 65 && c < 90 {'),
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

    # language-forced: lower_into has a room guard the hand does not need (one more `if`; GAPS LMAPDK-C1)
    forced = {'lower_into': (0, 0, 1, 0, 0)}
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
            if tuple(a + b for a, b in zip(h, forced.get(name, (0,) * 5))) != r:
                diffs += 1
                print(f'  {name}: hand while/for/if/match/eq {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types; language-forced: {len(forced)}, lower_into room guard)')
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
