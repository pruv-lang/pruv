"""LMAP-DW runner: generated cases (boundaries + random) judged by Node on the Lair source at b64726c5, hand Rust and Pruv
compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; a smoke perf cell (M/L).
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'b64726c5'
SRC = 'src/backend/delegation-activity.ts'
TYPES = 'src/shared/delegation-types.ts'
LISTS = 'src/shared/schedule-lists.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf event counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC}, {TYPES}, {LISTS} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# The import lines of delegation-activity.ts:3-5 (asserted, then dropped: everything after them is copied as written) and
# the constant lines they import (delegation-types.ts:65-67, schedule-lists.ts:19-20, copied without `export`).
IMPORTS = ("import type { Delegation } from '../shared/contracts';\n"
           "import { DELEGATION_ACTIVITY_MAX, DELEGATION_ACTIVITY_OUTPUT_MAX, DELEGATION_ACTIVITY_TARGET_MAX, WORKER_ACTIVITY_KINDS, WORKER_ACTIVITY_STATES,\n"
           "  type DelegationActivity, type DelegationActivitySummary, type DelegationProgress, type WorkerActivityKind, type WorkerActivityState } from '../shared/delegation-types';\n")
CONSTS = {TYPES: ['export const DELEGATION_ACTIVITY_MAX = 300;', 'export const DELEGATION_ACTIVITY_TARGET_MAX = 500;',
                  'export const DELEGATION_ACTIVITY_OUTPUT_MAX = 600;'],
          LISTS: ["export const WORKER_ACTIVITY_KINDS = ['read', 'search', 'list', 'command', 'web', 'edit', 'other'] as const;",
                  "export const WORKER_ACTIVITY_STATES = ['started', 'ok', 'error', 'unknown'] as const;"]}
# the cuts as written (for the C cases) and the port's rule (README.md "Intent / bug / accident", KD-1)
CUT_TS = ('export const headCut = (t: string, n: number): string => t.slice(0, n);\n'
          'export const tailCut = (t: string, n: number): string => t.slice(-n);\n')
CUT_SPEC = ('export function headCut(t: string, n: number): string { const r = t.slice(0, n); const c = r.charCodeAt(r.length - 1);\n'
            '  return r.length < t.length && c >= 0xd800 && c < 0xdc00 ? r.slice(0, -1) : r; }\n'
            'export function tailCut(t: string, n: number): string { const r = t.slice(-n); const c = r.charCodeAt(0);\n'
            '  return r.length < t.length && c >= 0xdc00 && c < 0xe000 ? r.slice(1) : r; }\n')
KD1 = [('item.title.slice(0, 200)', 'headCut(item.title, 200)', 1), ('item.title.slice(0, 100)', 'headCut(item.title, 100)', 1),
       ('item.target.slice(0, DELEGATION_ACTIVITY_TARGET_MAX)', 'headCut(item.target, DELEGATION_ACTIVITY_TARGET_MAX)', 2),
       ('item.outputTail.slice(-DELEGATION_ACTIVITY_OUTPUT_MAX)', 'tailCut(item.outputTail, DELEGATION_ACTIVITY_OUTPUT_MAX)', 2)]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()

    def read(f):
        if args.lair_copy:
            return (Path(args.lair_copy) / f).read_text()
        return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                              check=True).stdout
    text = read(SRC)
    assert text.count(IMPORTS) == 1
    body = text.split(IMPORTS)[1]
    head = ''
    for f, lines in CONSTS.items():
        src_lines = read(f).split('\n')
        for w in lines:
            assert src_lines.count(w) == 1, (f, w)
            head += w[len('export '):] + '\n'
    s = head + body
    (dst / 'activity.ts').write_text(s + CUT_TS)
    for old, new, n in KD1:
        assert s.count(old) == n, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + CUT_SPEC)
    return dst


# ---------------------------------------------------------------- cases
KINDS = ['read', 'search', 'list', 'command', 'web', 'edit', 'other']
STATES = ['started', 'ok', 'error', 'unknown']
PIECES = ['a', 'Z', ' ', '/', 'é', '한', '😀', '𝄞', 'ß']


def text(r, units):
    """a text of about `units` UTF-16 units, mixed widths (1-4 UTF-8 bytes, astral = 2 units)."""
    out, u = [], 0
    w = r.random()
    while u < units:
        p = r.choice(PIECES) if w < 0.6 else ('😀' if w < 0.8 else 'a')
        out.append(p)
        u += 2 if ord(p) > 0xffff else 1
    return ''.join(out)


def boundary_text(r, units):
    """a text that puts an astral char across `units` (or ends just before / after it)."""
    k = r.choice([-2, -1, 0, 1])
    pre = ''.join(r.choice(['a', 'é', '한']) for _ in range(max(units + k, 0)))
    return pre + '😀' + ''.join(r.choice(['a', '😀', '한']) for _ in range(r.randint(0, 4)))


def boundary_tail(r, units):
    k = r.choice([-2, -1, 0, 1])
    return ''.join(r.choice(['a', '😀', '한']) for _ in range(r.randint(0, 4))) + '😀' + \
        ''.join(r.choice(['a', 'é', '한']) for _ in range(max(units + k, 0)))


def cut_cases(r):
    cs = []
    fixed = ['', 'a', '😀', 'a😀', '😀a', '😀😀', 'é', '한', 'ab한😀cd', '𝄞' * 3]
    for u in (1, 2, 3, 4, 100, 200, 500, 600):
        for t in fixed:
            cs.append({'p': 'C', 'units': u, 'text': t})
        for _ in range(20):
            cs.append({'p': 'C', 'units': u, 'text': boundary_text(r, u)})
            cs.append({'p': 'C', 'units': u, 'text': boundary_tail(r, u)})
            cs.append({'p': 'C', 'units': u, 'text': text(r, r.randint(max(u - 3, 0), u + 3))})
    return cs


def r_event(r, pool, k_titles=True):
    e = {'id': r.choice(pool)}
    k = r.random()
    e['title'] = '' if k < 0.05 else boundary_text(r, r.choice([100, 200])) if k < 0.3 else text(r, r.randint(1, 30))
    if r.random() < 0.8:
        e['kind'] = r.choice(KINDS)
    if r.random() < 0.85:
        e['state'] = r.choices(STATES, [4, 3, 1, 1])[0]
    k = r.random()
    if k < 0.5:
        e['tool'] = r.choice(['Read', 'Bash', 'web_search', '', '도구'])
    k = r.random()
    if k < 0.2:
        e['target'] = ''
    elif k < 0.5:
        e['target'] = boundary_text(r, 500) if r.random() < 0.4 else text(r, r.randint(1, 40))
    if r.random() < 0.3:
        e['exitCode'] = r.choice([0, 1, 2, 127, -1, 255])
    k = r.random()
    if k < 0.15:
        e['outputTail'] = ''
    elif k < 0.45:
        e['outputTail'] = boundary_tail(r, 600) if r.random() < 0.4 else text(r, r.randint(1, 50))
    if r.random() < 0.15:
        e['outputTruncated'] = True
    return e


def gen_fold(r):
    n = r.choice([0, 1, 2, 3, 4, 5, 6, 8, 10, 12])
    pool = [f'c{i}' for i in range(r.choice([1, 2, 3, 5, 8]))] + (['', '😀id'] if r.random() < 0.2 else [])
    return {'p': 'F', 'dropped': int(r.random() < 0.1), 'events': [r_event(r, pool) for _ in range(n)]}


def edge_folds(r):
    E = []
    ev = lambda i, **kw: {'id': i, 'title': f't{i}', **kw}
    add = lambda events, dropped=0: E.append({'p': 'F', 'dropped': dropped, 'events': events})
    add([])
    add([], 1)
    add([ev('a')], 1)
    # state merge: started -> ok, ok -> started (stays ok), unknown -> started (stays unknown), started -> started,
    # error -> ok, no state (keeps), kind change and no kind (keeps)
    for s0, s1 in [('started', 'ok'), ('ok', 'started'), (None, 'started'), ('started', 'started'), ('error', 'ok'),
                   ('started', None), ('unknown', 'error')]:
        e0 = ev('a', kind='read', **({'state': s0} if s0 else {}))
        e1 = ev('a', **({'state': s1} if s1 else {}))
        add([e0, e1, ev('b', kind='edit', state='started'), ev('b', kind='command', state='error')])
    # tool merge: '' tool kept, later '' does not replace; empty title; title cut at 100 / 200 over an astral char
    add([ev('a', tool=''), ev('a', tool='', target='', outputTail=''), ev('a', tool='X', exitCode=0), ev('a', exitCode=3)])
    add([{'id': 'x', 'title': ''}, {'id': 'y', 'title': 'a' * 99 + '😀b'}, {'id': 'z', 'title': 'a' * 199 + '😀'}])
    add([{'id': 'y', 'title': 'a' * 199 + '😀'}, {'id': 'y', 'title': 'other'}])
    # last: set by the last new id only, a later duplicate does not move it; an empty last title drops `last`
    add([ev('a'), ev('b'), ev('a', state='ok')])
    add([ev('a'), {'id': 'b', 'title': ''}, ev('a', state='ok')])
    # the 300-detail cap: 299 / 300 / 301 ids, events for kept and not-kept ids after the cap
    for m in (299, 300, 301, 305):
        events = [ev(f'i{i}', kind=KINDS[i % 7], state='started') for i in range(m)]
        events += [ev(f'i{i}', state=STATES[i % 4], kind=KINDS[(i + 1) % 7], tool='T', target='tg', exitCode=i,
                      outputTail='o' + '😀' * 300, outputTruncated=True) for i in (0, 1, 298, 299, 300, 303) if i < m]
        add(events)
    # SEEN_MAX: 9,999 / 10,000 / 10,001 / 10,003 ids, events after the cap for an ignored id (again ignored), a kept id
    # and a counted id past the details
    for m in (9_999, 10_000, 10_001, 10_003):
        events = [{'id': f'u{i}', 'title': 't', 'state': 'started', **({'kind': KINDS[i % 7]} if i % 3 else {})}
                  for i in range(m)]
        events += [{'id': i, 'title': 'late', 'state': 'ok', 'kind': 'web'} for i in ('u0', 'u500', 'u9999', 'u10000', 'new')]
        add(events, int(m == 10_003))
    return E


def gen_cases():
    r = random.Random(args.seed)
    cases = cut_cases(r)
    cases += edge_folds(r)
    cases += [gen_fold(r) for _ in range(args.random)]
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def harness_line(cs):
    if cs['p'] == 'C':
        return f"C {cs['units']} {hx(cs['text'])}"
    E = cs['events']
    cols = [[hx(e['id']) for e in E], [hx(e['title']) for e in E],
            [str(int('kind' in e)) for e in E], [str(KINDS.index(e['kind'])) if 'kind' in e else '0' for e in E],
            [str(int('state' in e)) for e in E], [str(STATES.index(e['state'])) if 'state' in e else '0' for e in E],
            [str(int('tool' in e)) for e in E], [hx(e.get('tool', '')) for e in E], [hx(e.get('target', '')) for e in E],
            [str(int('exitCode' in e)) for e in E], [str(e.get('exitCode', 0)) for e in E],
            [hx(e.get('outputTail', '')) for e in E], [str(int(bool(e.get('outputTruncated')))) for e in E]]
    return ' '.join(['F', str(cs['dropped'])] + [lst(x) for x in cols])


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, [])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'actfold', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/actfold.rs')))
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
    expect = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    events = sum(len(cs['events']) for cs in cases if cs['p'] == 'F')
    print(f'judged: {len(cases)} cases {kinds}; {events} events in F cases')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[f"KD-1 {cs['p']}"] = kd.get(f"KD-1 {cs['p']}", 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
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
            print('  DIFF', d[0], 'want', d[2][:300], 'got', d[3][:300], json.dumps(d[1])[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('seen_cap', '  if cap > seen_max() {\n    cap = seen_max();', '  if cap > seen_max() + 1 {\n    cap = seen_max() + 1;'),
    ('detail_cap_le', '          if used < activity_max() {', '          if used <= activity_max() {'),
    ('no_cap_flag', '          } else {\n            capped = 1;\n            out = vec_push::<i64>(move out, -1);',
     '          } else {\n            out = vec_push::<i64>(move out, -1);'),
    ('default_state', '          let mut s: i64 = state_unknown();', '          let mut s: i64 = state_started();'),
    ('no_started_guard', '(state[i] != state_started() || ks == state_started())', '(true)'),
    ('kind_no_move', '            kinds[kk] = kinds[kk] - 1;\n', ''),
    ('dup_counts_tool', '          if s != ks {', '          tools = tools + 1;\n          if s != ks {'),
    ('last_on_dup', '          let mut k: i64 = kk;\n', '          let mut k: i64 = kk;\n          last = i;\n'),
    ('unconfirmed', 'states[state_started()] + states[state_unknown()]', 'states[state_unknown()]'),
    ('width_astral', '  if c >= 240 {\n    w = 2;', '  if c >= 248 {\n    w = 2;'),
    ('head_ge', '      if u + w > units {\n        return i;', '      if u + w >= units {\n        return i;'),
    ('tail_start', '      u = u + w;\n      start = i;\n', '      u = u + w;\n      start = i + 1;\n'),
    ('attach_kept', '  if kept > 0 {\n    return 2;', '  if kept > 1 {\n    return 2;'),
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
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / alloc spots)
def run_structure():
    """the same fns in the same order (root's `own` is hand's to_owned) and the same count of loops, map inserts and
    output pushes per fn."""
    hand = (HERE / 'hand/actfold.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m != 'own']
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        j = src.find('\nfn ', i + 1)
        k = src.find('\npub fn ', i + 1)
        return src[i:min(x for x in (j, k, len(src)) if x > 0)]
    for f in ('fold_activity', 'cut_head', 'cut_tail', 'width', 'attach_verdict'):
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('.insert('), hb.count('out.push('))
        r = (rb.count('while '), rb.count('map_insert'), rb.count('vec_push'))
        print(f'  {f}: hand loops/inserts/pushes {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
