"""LMAP-DO runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 2b94c19e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a smoke perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '2b94c19e'
ORDER = 'src/backend/session-folder-order.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf folder counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {ORDER} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The exact source lines judged (asserted once each), in order: SessionFolderOrderDeps session-folder-order.ts:5,
# sortedFolders 12, reorderSessionFolders 23 (with its two comment lines).
LINES = [
    'export interface SessionFolderOrderDeps {\n'
    '  folders: Map<string, SessionFolder>;\n'
    '  saveFolder(folder: SessionFolder): void;\n'
    '  changed(): void;\n'
    '}',
    'export function sortedFolders(folders: Iterable<SessionFolder>): SessionFolder[] {\n'
    '  return [...folders].sort((a, b) => {\n'
    '    if (a.order !== b.order && (a.order === undefined || b.order === undefined)) return a.order === undefined ? 1 : -1;\n'
    '    return (a.order ?? 0) - (b.order ?? 0) || a.createdAt.localeCompare(b.createdAt) || a.id.localeCompare(b.id);\n'
    '  });\n'
    '}',
    'export function reorderSessionFolders(deps: SessionFolderOrderDeps, folderIds: string[]): void {\n'
    '  const seen = new Set<string>();\n'
    '  for (const id of folderIds) {\n'
    "    if (!deps.folders.has(id)) throw new WireError(wire('wireRequests.service.sessionFolderNotFound'), '대화 폴더를 찾을 수 없어.');\n"
    "    if (seen.has(id)) throw new WireError(wire('wireRequests.service.sessionFolderNotFound'), '겹친 대화 폴더 번호가 있어.');\n"
    '    seen.add(id);\n'
    '  }\n'
    '  const rest = sortedFolders(deps.folders.values()).filter(folder => !seen.has(folder.id));\n'
    '  const next = [...folderIds.map(id => deps.folders.get(id)!), ...rest].map((folder, order): SessionFolder => ({ ...folder, order }));\n'
    '  // 바뀐 폴더만 저장하고, 저장에 성공한 것부터 메모리에 반영한다.\n'
    '  // 저장이 중간에 실패해도 이미 반영된 폴더가 있을 수 있어 바뀐 알림은 한 번 보낸다.\n'
    '  try {\n'
    '    for (const folder of next) {\n'
    '      if (deps.folders.get(folder.id)?.order === folder.order) continue;\n'
    '      deps.saveFolder(folder);\n'
    '      deps.folders.set(folder.id, folder);\n'
    '    }\n'
    '  } finally { deps.changed(); }\n'
    '}',
]
# Stand-ins for the two imports (not judged): the SessionFolder fields the lines read, and wire / WireError (the
# message is the second argument, as Lair's WireError keeps it).
PREAMBLE = ('type SessionFolder = { id: string; name: string; createdAt: string; order?: number };\n'
            'const wire = (key: string) => key;\n'
            'class WireError extends Error { constructor(key: string, message: string) { super(message); } }\n')
# KD edits for spec_order.ts (README.md "Intent / bug / accident")
SPEC_PREAMBLE = 'const bytes = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));\n'
SPEC_EDITS = [
    ('a.createdAt.localeCompare(b.createdAt)', 'bytes(a.createdAt, b.createdAt)'),                         # KD-1
    ('a.id.localeCompare(b.id)', 'bytes(a.id, b.id)'),                                                      # KD-1
]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """order.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec_order.ts: the same with SPEC_EDITS."""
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
    for w in LINES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:50], hits)
    s = '\n'.join(LINES) + '\n'
    (dst / 'order.ts').write_text(PREAMBLE + s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec_order.ts').write_text(PREAMBLE + SPEC_PREAMBLE + s)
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


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def harness_line(cs):
    fs = cs['folders']
    return ' '.join(['C', lst([str(int('order' in f)) for f in fs]), lst([str(f.get('order', 0)) for f in fs]),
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
                       .replace('@HAND@', str(HERE / 'hand/folderorder.rs')))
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
    ('missing_first', '    return has_order[a] != 1;', '    return has_order[a] == 1;'),
    ('order_flip', '    return oa > ob;', '    return oa < ob;'),
    ('no_created_at', '  if c != 0 {\n    return c > 0;', '  if false {\n    return c > 0;'),
    ('id_flip', 'vec_get::<String>(ids, b)) > 0;', 'vec_get::<String>(ids, b)) < 0;'),
    ('text_prefix', '    if q == len(y) {\n      return 0;\n    }\n    return -1;', '    return 0;'),
    ('unstable', '(i < mid && !sorts_after(', '(i < mid && sorts_after('),
    ('no_dup_check', '        if seen[f] {', '        if false {'),
    ('dup_code', 'return Check { code: 2, at: p,', 'return Check { code: 1, at: p,'),
    ('at_shift', 'return Check { code: 1, at: p, picked: vec_new::<i64>() };\n      }\n      Some',
     'return Check { code: 1, at: p + 1, picked: vec_new::<i64>() };\n      }\n      Some'),
    ('rest_all', '    if !seen[f] {\n      next', '    if true {\n      next'),
    ('changed_all', 'if !(has_order[f] == 1 && order[f] == p) {', 'if true {'),
    ('changed_no_flag', 'if !(has_order[f] == 1 && order[f] == p) {', 'if !(order[f] == p) {'),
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
    return any(r['status'] == 'SURVIVED' for r in results)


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
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
