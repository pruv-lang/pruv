"""LMAP-XP / LMAP-ADR runner: generated session rows (boundaries + fixed + random) judged by Node on Lair dc75b4738
sessionSummary (two line ranges checked by number and sha256), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (M/L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
sys.path.insert(0, str(HERE.parents[2] / 'tests'))
import llvm_lto
LANES = c.PAIRS   # rs/rust and rs/llvm

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L')
ap.add_argument('--lair-copy', help='a folder holding the two source files (src/...) at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sessrow.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# checked by number and hash, so a changed source is caught with --lair-copy too. They are joined into the judge's
# lair.ts (only types erased by Node; the import lines 2-4 of session-summary.ts are left out, hasOpenQuestion comes from
# its own range).
RANGES = [
    ('src/backend/sub-sessions.ts', 71, 77, '464462486d0b2e2fdabc62ebcef629556905d1b727acb3413c6967aa5835e675'),
    ('src/backend/session-summary.ts', 6, 83, '03ec5c38363ad810dd5cf64308cb908eadbc5f2cd1c262cb0ad5a492259db449'),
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
    for path, first, last, want in RANGES:
        lines = source_text(path).split('\n')[first - 1:last]
        got = hashlib.sha256('\n'.join(lines).encode()).hexdigest()
        assert len(lines) == last - first + 1 and got == want, f'{path}:{first}-{last} differs from {LAIR_COMMIT}: {got}'
        parts.append('\n'.join(lines) + '\n')
        total += len(lines)
    (dst / 'lair.ts').write_text('\n'.join(parts))
    print(f'source: {total} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    return dst


# ---------------------------------------------------------------- cases
# A case is one session row: queue states, turns (status, createdAt, asyncQuestions), compactions (status, kind,
# createdAt), delegations (status, mode, createdAt), attention (kind, sync), chatFolder, projectPath, parent, and parts
# (parentLive, running). Codes are README.md's tables; None is an absent field.
ISO = ['2026-12-05T01:02:03.000Z', '2026-12-05T01:02:03.001Z', '2026-12-05T01:02:03Z', '2026-12-04T23:59:59.999Z',
       '2026-12-05T01:02:03.000Z', '2025-01-01T00:00:00.000Z', '2026-12-05T01:02:03.000+09:00', '2026-12-05',
       '2026-12-05T01:02:03.0000Z', '']
# KD-1: UTF-8 byte (code-point) order vs JS UTF-16 order differ for a supplementary char against U+E000..U+FFFF
ODD = ['a', 'b', 'A', 'é', '가', '', '￿', 'ﬁ', '😀', '\U00010000', '\U0010ffff', '~', '\x7f', '\x00']


def r_stamp(r):
    x = r.random()
    if x < 0.55:
        return r.choice(ISO)
    if x < 0.85:
        s = r.choice(ISO[:4])
        k = r.randint(0, len(s))
        return s[:k] + ''.join(r.choice(ODD) for _ in range(r.randint(0, 2))) + s[k:k + r.randint(0, 3)]
    return ''.join(r.choice(ODD) for _ in range(r.randint(0, 3)))


def row(**kw):
    base = {'queue': None, 'turns': [], 'comps': None, 'delegs': None, 'attn': [], 'folder': None, 'project': '/p',
            'parent': False, 'live': False, 'running': False}
    return {**base, **kw}


def r_row(r):
    def lst(f, hi):
        return None if r.random() < 0.2 else [f() for _ in range(r.randint(0, hi))]
    turns = [{'status': r.choice([0, 1, 2, 3, 3, 4, 5, 6]), 'at': r_stamp(r),
              'q': None if r.random() < 0.5 else r.choice([0, 0, 1, 3])} for _ in range(r.randint(0, 3))]
    project = r.choice(['/p', '/p/', '', '/프로젝트', '/P', '/p😀'])
    folder = None if r.random() < 0.3 else {
        'made': r.random() < 0.7,
        'path': None if r.random() < 0.15 else r.choice([project, project, '', '/p', '/p/', '/q', project + 'x', project[:-1]])}
    return row(queue=lst(lambda: r.choice([0, 1, 1, 2]), 5), turns=turns,
               comps=lst(lambda: {'status': r.choice([0, 0, 1, 2, 3, 4]), 'kind': r.choice([0, 1]), 'at': r_stamp(r)}, 4),
               delegs=lst(lambda: {'status': r.choice([0, 0, 1, 2, 3, 4, 5, 6]), 'mode': r.choice([0, 1, 2, 2, 3, 4]),
                                   'at': r_stamp(r)}, 4),
               attn=[{'kind': r.choice(range(13)), 'sync': r.choice([None, None, 0, 1])} for _ in range(r.randint(0, 4))],
               folder=folder, project=project, parent=r.random() < 0.5, live=r.random() < 0.5, running=r.random() < 0.3)


CONTROL = [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029']


def fixed_cases():
    """LMAPWXWY-T1: inputs the random generator rarely makes. A lone surrogate is not UTF-8: host-side, not made here."""
    cases = []
    run_c = lambda at, kind=0: {'status': 0, 'kind': kind, 'at': at}
    run_d = lambda at, mode=2: {'status': 0, 'mode': mode, 'at': at}
    for ch in CONTROL:
        cases += [row(turns=[{'status': 0, 'at': ch, 'q': None}], comps=[run_c(ISO[0])]),
                  row(turns=[{'status': 0, 'at': ISO[0] + ch, 'q': None}], delegs=[run_d(ISO[0])]),
                  row(comps=[run_c(ISO[0] + ch)], delegs=[run_d(ch)]),
                  row(folder={'made': True, 'path': '/p' + ch}, project='/p' + ch),
                  row(folder={'made': True, 'path': '/p' + ch}, project='/p'),
                  row(folder={'made': True, 'path': ch}, project=ch)]
    # every list empty, with each last status and with no turn
    empty = {'queue': [], 'comps': [], 'delegs': [], 'attn': []}
    cases += [row(**empty)]
    cases += [row(turns=[{'status': s, 'at': ISO[0], 'q': None}], **empty) for s in range(7)]
    # flag-only rows: every bool true with empty lists, every bool false
    on = {'folder': {'made': True, 'path': '/p'}, 'parent': True, 'live': True}
    cases += [row(turns=[{'status': 0, 'at': '', 'q': 1}], running=True, **on, **empty),
              row(turns=[{'status': 0, 'at': '', 'q': 1}], running=False, **on, **empty),
              row(folder={'made': False, 'path': None}, turns=[{'status': 3, 'at': '', 'q': 0}], **empty)]
    # equal stamps across last turn / compaction / delegation: the first wins
    t = {'status': 0, 'at': ISO[0], 'q': None}
    cases += [row(turns=[t], comps=[run_c(ISO[0])], delegs=[run_d(ISO[0])]),
              row(turns=[t], delegs=[run_d(ISO[0])]),
              row(comps=[run_c(ISO[0]), run_c(ISO[0])]),
              row(delegs=[run_d(ISO[0]), run_d(ISO[0])]),
              row(comps=[run_c(ISO[0])], delegs=[run_d(ISO[0])])]
    # a stopping last turn with an earlier / later running delegation
    cases += [row(turns=[{'status': 2, 'at': ISO[1], 'q': None}], delegs=[run_d(ISO[3], 0)]),
              row(turns=[{'status': 2, 'at': ISO[3], 'q': None}], delegs=[run_d(ISO[1], 0)]),
              row(turns=[{'status': 2, 'at': ISO[1], 'q': None}])]
    # LMAP-ADR: no turn / each status with 0 and 1 async question, running and not
    cases += [row(turns=[], running=on_) for on_ in (False, True)]
    cases += [row(turns=[{'status': s, 'at': ISO[0], 'q': q}], running=on_)
              for s in range(7) for q in (0, 1) for on_ in (False, True)]
    # queues: empty, one of each state, all held, mixed
    cases += [row(queue=q) for q in ([], [0], [1], [2], [1, 1, 1], [0, 1, 2], [2, 2], [2, 1, 0, 1])]
    # a supplementary-character stamp against U+FFFF (KD-1), from each pair of sources
    for a, b in (('\U00010000', '\uffff'), ('\uffff', '\U00010000')):
        cases += [row(turns=[{'status': 0, 'at': a, 'q': None}], comps=[run_c(b)]),
                  row(turns=[{'status': 0, 'at': a, 'q': None}], delegs=[run_d(b)]),
                  row(comps=[run_c(a)], delegs=[run_d(b)])]
    # chat folder: absent, made without a path, '' path, equal and different from the project path
    cases += [row(folder=None)] + [row(folder={'made': made, 'path': path}, project=project)
                                   for made in (False, True) for path in (None, '', '/p', '/q') for project in ('/p', '')]
    cases += [row(parent=p, live=l) for p, l in ((False, False), (True, False), (True, True))]
    return cases


def gen_cases():
    r = random.Random(args.seed)
    cases = [row()]
    cases += [row(queue=q) for q in ([], [0], [1], [2], [1, 1], [0, 1, 2], [1, 0, 1, 1])]
    cases += [row(turns=[{'status': s, 'at': ISO[0], 'q': q}]) for s in range(7) for q in (None, 0, 2)]
    cases += [row(turns=[{'status': 0, 'at': ISO[0], 'q': 1}, {'status': 3, 'at': ISO[1], 'q': None}]),
              row(turns=[{'status': 3, 'at': ISO[0], 'q': None}, {'status': 2, 'at': ISO[1], 'q': 1}], running=True)]
    cases += [row(comps=[{'status': s, 'kind': k, 'at': ISO[1]}]) for s in range(5) for k in (0, 1)]
    cases += [row(delegs=[{'status': s, 'mode': m, 'at': ISO[1]}]) for s in range(7) for m in range(5)]
    # earliest-stamp order: every pair of sources, ties (first wins), prefixes, '' stamps
    for a in ISO:
        for b in ISO:
            cases.append(row(turns=[{'status': 0, 'at': a, 'q': None}], comps=[{'status': 0, 'kind': 0, 'at': b}]))
            cases.append(row(comps=[{'status': 0, 'kind': 1, 'at': a}, {'status': 1, 'kind': 0, 'at': ''},
                                    {'status': 0, 'kind': 0, 'at': b}],
                             delegs=[{'status': 0, 'mode': 2, 'at': b}, {'status': 0, 'mode': 0, 'at': a}]))
    for a in ODD:
        for b in ODD:
            cases.append(row(turns=[{'status': 2, 'at': 'x' + a, 'q': None}], delegs=[{'status': 0, 'mode': 1, 'at': 'x' + b}]))
    cases += [row(attn=[{'kind': k, 'sync': s}]) for k in range(13) for s in (None, 0, 1)]
    cases += [row(attn=[{'kind': 1, 'sync': None}, {'kind': 5, 'sync': None}, {'kind': 2, 'sync': None}]),
              row(attn=[{'kind': 5, 'sync': None}, {'kind': 1, 'sync': None}, {'kind': 10, 'sync': 0}])]
    for made in (False, True):
        for path in (None, '', '/p', '/p/', '/q', '/pp', '/프로젝트'):
            for project in ('/p', '', '/프로젝트'):
                cases.append(row(folder={'made': made, 'path': path}, project=project))
    cases += [row(parent=p, live=l) for p in (False, True) for l in (False, True)]
    cases += [row(turns=[{'status': 3, 'at': ISO[0], 'q': q}], running=run_) for q in (None, 0, 1) for run_ in (False, True)]
    fixed = fixed_cases()
    print(f'cases: {len(cases)} boundary + {len(fixed)} fixed + {args.random} random')
    cases += fixed
    cases += [r_row(r) for _ in range(args.random)]
    return cases


def hx(s):
    return s.encode('utf-8').hex() or '~'


def ints(v):
    return ','.join(str(x) for x in v) if v else '-'


def strs(v):
    return ','.join(hx(x) for x in v) if v else 'E'


def harness_line(cs):
    """the host's read of the session: [] for absent lists, queue states, the last turn (7 = none), the chat folder
    (0 = none, 1 = not made, 2 = made)"""
    q, cm, dl, last = cs['queue'] or [], cs['comps'] or [], cs['delegs'] or [], (cs['turns'] or [None])[-1]
    f = cs['folder']
    return ' '.join([
        'S', ints(q), ints([x['status'] for x in cm]), ints([x['kind'] for x in cm]),
        strs([x['at'] for x in cm]), ints([x['status'] for x in dl]), ints([x['mode'] for x in dl]),
        strs([x['at'] for x in dl]), str(7 if last is None else last['status']), hx('' if last is None else last['at']),
        ints([x['kind'] for x in cs['attn']]), ints([int(x['sync'] == 0) for x in cs['attn']]),
        str(0 if f is None else 2 if f['made'] else 1), hx('' if f is None or f['path'] is None else f['path']), hx(cs['project']),
        str(int(cs['parent'])), str(int(cs['live'])),
        str(0 if last is None or last['q'] is None else last['q']), str(int(cs['running']))])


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
        extra = llvm_lto.bench_link_args(os.environ.get('CLANG') or os.environ.get('PRUV_CLANG') or 'clang', sol['ll'], HERE.parents[2] / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    """expect = the spec judge's line (code-point stamp order); kd1 = cases where the TS line (UTF-16 order) differs"""
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts, expect = zip(*(l.split('\t') for l in lines))
    kd1 = [k for k in range(len(cases)) if ts[k] != expect[k]]
    for k in kd1:   # only the stamp may differ, and only with a supplementary char in some stamp
        assert ts[k].split('|')[:6] == expect[k].split('|')[:6] and ts[k].split('|')[7] == expect[k].split('|')[7], k
        assert any(ord(ch) > 0xffff for ch in json.dumps(cases[k], ensure_ascii=False)), k
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, list(expect), kd1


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


def run_cases(cases, expect, kd1):
    failed = False
    print(f'judge: {len(cases)} cases, {len(kd1)} KD-1 (UTF-16 vs code-point stamp order; compared to the spec judge)')
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('held_flag', '    if vec_get::<QueueState>(queue, k) == QueueState::Held {', '    if vec_get::<QueueState>(queue, k) != QueueState::Held {'),
    ('held_state', '    if vec_get::<QueueState>(queue, k) == QueueState::Held {', '    if vec_get::<QueueState>(queue, k) != QueueState::Pending {'),
    ('held_as_queued', 'queued: len(queue) - held, held: held', 'queued: len(queue), held: held'),
    ('summary_not_running', '      if vec_get::<Comp>(comps, c).summary {\n        summarizing = true;\n      }\n    }\n',
     '    }\n    if vec_get::<Comp>(comps, c).summary {\n      summarizing = true;\n    }\n'),
    ('command_every_mode', '      if vec_get::<Deleg>(delegs, d).mode == DelegMode::Command {',
     '      if vec_get::<Deleg>(delegs, d).mode == vec_get::<Deleg>(delegs, d).mode {'),
    ('stopping_dropped', '      if t.status == TurnStatus::Running || t.status == TurnStatus::Stopping {',
     '      if t.status == TurnStatus::Running {'),
    ('tie_to_later', 'return str_cmp(a, b) < 0;', 'return str_cmp(a, b) <= 0;'),
    ('since_tie', 'return stamp_before(at, vec_get::<Comp>(comps, j).created_at);',
     'return !stamp_before(vec_get::<Comp>(comps, j).created_at, at);'),
    ('turn_order_swapped', 'return stamp_before(at, t.created_at);', 'return stamp_before(t.created_at, at);'),
    ('deleg_vs_comp', 'return stamp_before(at, vec_get::<Comp>(comps, j).created_at);', 'return true;'),
    ('folder_path_differs', '&& string_eq(f.path, project_path);', '&& !string_eq(f.path, project_path);'),
    ('empty_folder', 'f.made && len(f.path) > 0 && string_eq', 'f.made && string_eq'),
    ('unread_no_unknown', '|| item.kind == AttnKind::Unknown\n', '\n'),
    ('conflict_ignored', '|| (item.kind == AttnKind::Sync && item.conflict) {', '|| item.kind == AttnKind::Sync {'),
    ('early_stop_drops_asking', 'return Marks { unread: true, asking: true };', 'return Marks { unread: true, asking: false };'),
    ('open_running', 'open_question: has_open_question(last) && !running,', 'open_question: has_open_question(last),'),
    ('parent_dead', 'parent: has_parent && parent_live,', 'parent: has_parent,'),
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
def memory(exe, cell, lane):
    """allocations and peak heap of one pass of one lane, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
        print(f'\nrs/{backend} perf smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, lane[:-5] + '_hand')
                print(f"  {lane[:-5]:<6} {n:<3} calls {j['calls']:<8} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"peak heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def shape(path):
    """fn names and types (kind, name, (member, member type)), in file order"""
    src = re.sub(r'//.*', '', path.read_text())
    types = []
    for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
        members = []
        for part in filter(None, (x.strip() for x in body.split(','))):
            words = re.findall(r'\w+', re.sub(r'\bpub\b', '', part))
            members.append((words[0], words[-1] if len(words) > 1 else ''))
        types.append((kind, name, members))
    return re.findall(r'^(?:pub )?fn (\w+)', src, re.M), types


def check_structure():
    (pf, pt), (hf, ht) = shape(ROOT), shape(HAND)
    same = pf == hf and sorted(pt, key=str) == sorted(ht, key=str)
    diff = [x for x in pf + pt if x not in hf + ht] + [x for x in hf + ht if x not in pf + pt]
    print(f'structure: {len(hf)} fns and {len(ht)} types in hand; root.pruv: '
          + ('0 differences (same fns in the same order, same types and members)' if same else f'DIFFER {diff or "order"}'))
    return not same


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect, kd1 = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd1)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
