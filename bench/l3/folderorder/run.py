"""LMAP-ACH (was LMAP-DO) runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738,
hand Rust and Pruv compared on rs/rust and rs/llvm; a structure check; mutants of root.pruv; a smoke perf cell (M/L)
against hand. Judged: `SessionFolderOrderDeps`, `sortedFolders` and `reorderSessionFolders` of
src/backend/session-folder-order.ts, cut by line number and checked by sha256; no Lair text is kept here.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
ORDER = 'src/backend/session-folder-order.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf folder counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {ORDER} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/folderorder.rs'

# (first line, last line, sha256 of those lines of ORDER at LAIR_COMMIT joined by '\n', no final newline)
RANGES = [
    (5, 9, '615cebf9eb75655803bf94718f80494091db76bac08a1d2ca7515c403cc9cb9a'),    # SessionFolderOrderDeps
    (12, 17, '572d47b5d99e59939d085d90eb211c6b9fff6fdf998228d7b69ce1904e217e43'),  # sortedFolders
    (23, 41, '7408debd80ec9cb1f3243e708fd64eb4cd82a4161e2a4eab01cb7d8de5dd2f3e'),  # reorderSessionFolders
]
# Host stubs (not judged) for the import: wire / WireError (the message is the second argument, as Lair keeps it).
PREAMBLE = ('const wire = (key: string) => key;\n'
            'class WireError extends Error { constructor(key: string, message: string) { super(message); } }\n')


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """order.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / ORDER).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{ORDER}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    blocks, count = [], 0
    for first, last, digest in RANGES:
        block = '\n'.join(lines[first - 1:last])
        assert hashlib.sha256(block.encode()).hexdigest() == digest, (first, last)
        blocks.append(block)
        count += last - first + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {ORDER} match {LAIR_COMMIT} (number, sha256)')
    (dst / 'order.ts').write_text(PREAMBLE + '\n'.join(blocks) + '\n')
    return dst


# ---------------------------------------------------------------- cases
TIMES = ['2026-11-08T10:00:00.000Z', '2026-11-08T10:00:00.000Z', '2026-11-08T09:59:59.999Z', '2026-11-09T00:00:00.000Z',
         '2025-01-01T00:00:00.000Z', '']
IDS = ['a', 'b', 'B', 'ab', 'a-1', 'a_1', 'A', '10', '9', 'é', 'e', 'f', '폴더', 'z', 'Z', 'aa', 'fold-1', 'fold-2']
ORDERS = [0, 1, 2, 3, 5, -1, 7, 2 ** 50, -(2 ** 50)]


def folder(r, fid, kd):
    f = {'id': fid, 'createdAt': r.choice(TIMES) if r.random() < 0.85 else r.choice(IDS if kd else IDS[:2])}
    if r.random() < 0.5:
        f['order'] = r.choice(ORDERS)
    return f


def pick_ids(r, ids):
    out = []
    for _ in range(r.choice([0, 0, 1, 2, 3, len(ids), len(ids) + 1])):
        t = r.random()
        out.append(r.choice(ids) if ids and t < 0.9 else r.choice(['nope', '', 'A ', 'a ']))
    if ids and r.random() < 0.3:
        out = list(dict.fromkeys(out))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [
        {'folders': [], 'folderIds': []},
        {'folders': [], 'folderIds': ['a']},
        {'folders': [{'id': 'a', 'createdAt': 't'}], 'folderIds': []},
        {'folders': [{'id': 'a', 'createdAt': 't'}], 'folderIds': ['a']},
        {'folders': [{'id': 'a', 'createdAt': 't', 'order': 0}], 'folderIds': ['a']},       # nothing to save
        {'folders': [{'id': 'a', 'createdAt': 't', 'order': 3}], 'folderIds': ['a']},
        {'folders': [{'id': 'a', 'createdAt': 't'}], 'folderIds': ['a', 'a']},              # duplicate
        {'folders': [{'id': 'a', 'createdAt': 't'}], 'folderIds': ['b', 'a', 'a']},         # not found first
        {'folders': [{'id': 'a', 'createdAt': 't'}], 'folderIds': ['a', 'a', 'b']},         # duplicate first
        {'folders': [{'id': 'b', 'createdAt': 't'}, {'id': 'a', 'createdAt': 't'}], 'folderIds': []},   # by id
        {'folders': [{'id': 'a', 'createdAt': 't2'}, {'id': 'b', 'createdAt': 't1'}], 'folderIds': []},  # by createdAt
        {'folders': [{'id': 'a', 'createdAt': 't'}, {'id': 'b', 'createdAt': 't', 'order': 9}], 'folderIds': []},
        {'folders': [{'id': 'a', 'createdAt': 't', 'order': 1}, {'id': 'b', 'createdAt': 't', 'order': 0}],
         'folderIds': ['a']},
        {'folders': [{'id': 'a', 'createdAt': 't', 'order': 0}, {'id': 'b', 'createdAt': 't', 'order': 0}],
         'folderIds': []},                                                                   # equal orders: createdAt, id
        {'folders': [{'id': 'a', 'createdAt': 't', 'order': -1}, {'id': 'b', 'createdAt': 't', 'order': 2 ** 50}],
         'folderIds': ['b']},
        {'folders': [{'id': 'B', 'createdAt': 't'}, {'id': 'a', 'createdAt': 't'}], 'folderIds': []},  # KD-1
        {'folders': [{'id': 'é', 'createdAt': 't'}, {'id': 'f', 'createdAt': 't'}], 'folderIds': []},  # KD-1
    ]
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 3, 4, 5, 6, 8, 12, 17])
        kd = r.random() < 0.3
        pool = IDS if kd else [x for x in IDS if x.islower() and x.isascii()]
        ids = r.sample(pool, min(n, len(pool)))
        fs = [folder(r, fid, kd) for fid in ids]
        cases.append({'folders': fs, 'folderIds': pick_ids(r, ids)})
    return cases


def boundary_cases():
    """Fixed boundary inputs (GAPS LMAPWXWY-T1), counted apart from the older fixed and random cases."""
    def f(fid, order=None, created='t'):
        d = {'id': fid, 'createdAt': created}
        if order is not None:
            d['order'] = order
        return d
    abc = [f('a'), f('b'), f('c')]
    return [
        {'folders': abc, 'folderIds': ['c', 'b', 'a']},                                       # every folder, reversed
        {'folders': abc, 'folderIds': ['a', 'a', 'b', 'c']},                                  # duplicate of position 0
        {'folders': abc, 'folderIds': ['a', 'b', 'c', 'a']},                                  # duplicate at the end
        {'folders': abc, 'folderIds': ['b', 'b', 'nope']},                                    # duplicate before unknown
        {'folders': abc, 'folderIds': ['b', 'nope', 'b']},                                    # unknown before duplicate
        {'folders': [f(x) for x in ('e', 'c', 'a', 'd', 'b')], 'folderIds': []},              # id tie-break only
        {'folders': [f(x, 4) for x in ('d', 'b', 'c', 'a')], 'folderIds': []},                # all orders equal
        {'folders': [f('a', 2 ** 50), f('b', -(2 ** 50)), f('c', -1), f('d')], 'folderIds': []},
        {'folders': [f('a', 0), f('b', 1), f('c', 2)], 'folderIds': []},                      # nothing changes
        {'folders': [f('a', 0), f('b', 1), f('c', 2)], 'folderIds': ['a', 'b', 'c']},
        {'folders': [f('a', 1), f('b', 0), f('c', 2)], 'folderIds': ['a', 'b']},              # order 1 on another folder
        {'folders': [f('a', -1), f('b', 0)], 'folderIds': ['b', 'a']},
    ]


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def harness_line(cs):
    fs = cs['folders']
    return ' '.join(['C', lst([str(f['order']) if 'order' in f else '-' for f in fs]),
                     lst([hx(f['createdAt']) for f in fs]), lst([hx(f['id']) for f in fs]),
                     lst([hx(x) for x in cs['folderIds']])])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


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
        extra, err = g.build_llvm_objects(sol['ll'], 'folderorder', str(out))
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
    boundary = boundary_cases()
    cases = gen_cases() + boundary
    print(f'cases: {len(cases)} ({len(boundary)} added boundary cases)')
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    assert not any('CHANGED' in e or 'KEYS' in e for e in expect), 'changed() count or Map keys differ'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    codes = {}
    for e in expect:
        k = e.split('\t')[0].split('|')[1]
        codes[k] = codes.get(k, 0) + 1
    print(f'judged: {len(cases)} cases, reorder codes {codes}; '
          f"{sum(len(cs['folders']) for cs in cases)} folders in total")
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
            print('  DIFF', str(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('missing_first', '    return !has_a;', '    return has_a;'),
    ('order_flip', '    return oa > ob;', '    return oa < ob;'),
    ('no_created_at', '  if c != 0 {\n    return c > 0;', '  if false {\n    return c > 0;'),
    ('id_flip', 'return str_cmp(fa.id, fb.id) > 0;', 'return str_cmp(fa.id, fb.id) < 0;'),
    ('created_flip', '    return c > 0;', '    return c < 0;'),
    ('unstable', '(i < mid && !sorts_after(', '(i < mid && sorts_after('),
    ('no_dup_check', '        if seen[f] {', '        if false {'),
    ('dup_code', 'return Err(Reject::Duplicate(p));', 'return Err(Reject::NotFound(p));'),
    ('at_shift', '      None => {\n        return Err(Reject::NotFound(p));',
     '      None => {\n        return Err(Reject::NotFound(p + 1));'),
    ('rest_all', '    if !seen[f] {\n      next', '    if true {\n      next'),
    ('changed_all', '    if !same {\n      changed', '    if true {\n      changed'),
    ('changed_no_flag', '      None => { }\n    }\n    if !same', '      None => { same = true; }\n    }\n    if !same'),
    ('absent_as_zero', '  if has_a != has_b {', '  if false {'),
    ('changed_off_by_one', 'usize(v) == p;', 'usize(v) == p + 1;'),
]


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        return src[start:src.index('\n}\n', start)]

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
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'with_capacity\(|\.reserve\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def max_rss(exe, n):
    """max RSS of one sorted + plan pass per lane, each in its own process."""
    out = {lane: int(subprocess.run([str(exe), 'rss', n, lane], capture_output=True, text=True, timeout=1800,
                                    check=True).stdout.split()[-1]) for lane in ('hand', 'pruv')}
    print(f"rss n={n}: pruv {out['pruv']} hand {out['hand']} ratio {out['pruv'] / out['hand']:.3f}")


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
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak']}/{h['peak']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
        for n in args.sizes.split(','):
            max_rss(exe, n)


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
