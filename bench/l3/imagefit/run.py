"""LMAP-GQ runner. Compare hand Rust and both Pruv back ends against Lair 85998d42.
Support correctness cases, Pruv mutations and two loaded perf smoke cells.
"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '85998d42'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, _ = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/imagefit.rs'

# Each range pins its original line numbers, first-line prefix and SHA-256 prefix.
SOURCES = {
    'src/backend/engine-images.ts': (105, [
        (8, 42, 'f116b40fc044e5f2', 'export interface EngineImageInput {'),
        (58, 62, 'dfb3dd3768276d56', 'export function takesImage('),
    ]),
    'src/backend/engine-contract.ts': (592, [
        (40, 40, 'c78ad45f83550b9c', 'export const ACTIVITY_LIMIT = 200;'),
    ]),
    'src/backend/engine-image-fit.ts': (109, [
        (12, 108, '8925e566bfd15b43', 'export interface ImageFit {'),
    ]),
}
STUB = '''import { extname } from 'node:path/posix';
type Activity = any;
type Attachment = any;
type EngineId = any;
type Session = any;
type Turn = any;
const stat = async (path: string) => ({ size: Number(path.split(':')[2]) });
const sheetAttachments = async (_attachments: any) => undefined;
const wire = (..._args: any[]) => undefined;
'''


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    parts, count = [], 0
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines))
        for a, b, h, first in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1][:60])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(STUB + '\n' + '\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


ENGINES = range(-1, 10)
MB = {1: 3700000, 2: 20971520, 3: 9999999, 4: 20971520, 5: 5000000, 6: 5000000}
CAP = {1: 15000000, 4: 20971520, 5: 20000000, 6: 20000000}
NAMES = ['a.jpg', 'a.JPEG', 'x.JpEg', 'b.jpeg', 'a.png', 'a.PNG', 'a.webp', 'a.gif',
         '.jpg', '.png', 'none', 'dir/.jpg', 'dir/a.jpg/', 'a/.', '한글.jpg', '', 'a.jpg.txt']
ACTIVITY = (0, 199, 200, 201)


def gen_cases():
    rng = random.Random(args.seed)
    cases = []

    def add(header, files):
        fields = [str(x) for x in (*header, len(files))]
        for name, size, copy in files:
            fields.extend((fx(name), str(size), str(copy)))
        cases.append(' '.join(fields))

    for n in range(4):
        for activity in ACTIVITY:
            cases.append(f'N {n} {activity}')

    for engine in ENGINES:
        mb = MB.get(engine, 1000)
        for shrink in (0, 1):
            head = ('F', engine, shrink)
            add(head, [])
            for name in NAMES:
                for size in (0, mb - 1, mb, mb + 1):
                    add(head, [(name, size, 0)])
            for copy in (-1, 0, mb - 1, mb, mb + 1, mb + 2):
                # A failing shrink at each parity exercises rejection and undefined.
                add(head, [('a.jpg', mb + 1, copy), ('b.JPEG', mb + 1, copy)])
            for count in (9, 10, 11):
                add(head, [('a.JpEg', mb + 1, 1)] * count)
                add(head, [('a.png', mb, -1)] * count)
            if engine in CAP:
                cap = CAP[engine]
                count = (cap + mb - 1) // mb + 1
                base, remainder = divmod(cap, count)
                for delta in (-1, 0, 1):
                    files = [('a.jpg', base + (i < remainder), base // 2) for i in range(count)]
                    name, size, copy = files[-1]
                    files[-1] = (name, size + delta, copy)
                    add(head, files)
                # Equal largest candidates, largest later, and an over-size image ignored by the total.
                largest = min(mb, cap // 2)
                rest = cap - 2 * largest + 1
                fillers = [('a.png', mb, -1)] * (rest // mb) + [('c.png', rest % mb, -1)]
                tied = [('a.jpg', largest, largest - 2), ('b.JPEG', largest, largest - 2)]
                add(head, tied + fillers)
                add(head, [('small.jpg', largest - 1, 0)] + tied + fillers)
                add(head, [('big.png', mb + 1, -1), ('ok.jpg', 1, 0)])
                # A first-pass copy can be eligible by size but has already been tried.
                add(head, [('a.jpg', mb + 1, mb)] + [('b.png', mb, -1)] * (cap // mb + 1))
                add(head, [('a.jpg', mb + 2, mb + 1)])
                # A refused item leaves room for a later smaller item.
                add(head, [('a.png', mb, -1)] * (cap // mb) + [
                    ('skip.png', mb, -1), ('later.png', cap % mb, -1),
                ])

        for run_as in (0, 1):
            for activity in ACTIVITY:
                head = ('T', engine, run_as, activity)
                add(head, [])
                add(head, [('notes.txt', 1, -1)])
                add(head, [('a.jpg', mb + 1, 1), ('b.png', mb + 1, -1)])
                add(head, [('a.jpg', mb, -1)])

    for i in range(args.random):
        engine = rng.choice(ENGINES)
        mb = MB.get(engine, 1000)
        cap = CAP.get(engine, mb)
        sizes = (0, 1, mb - 1, mb, mb + 1, cap - 1, cap, cap + 1, 2**53 - 1)
        files = []
        for _ in range(rng.randrange(17)):
            size = rng.choice((*sizes, rng.randrange(2 * mb + 1)))
            copy = rng.choice((-1, -1, 0, max(0, size - 1), size, min(2**53 - 1, size + 1), mb // 2))
            files.append((rng.choice(NAMES), size, copy))
        if i % 2 == 0:
            add(('F', engine, rng.randrange(2)), files)
        else:
            add(('T', engine, int(rng.random() < 0.2), rng.choice(ACTIVITY)), files)
    return cases


OUT_LLVM = 'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }'
OUT_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'imagefit', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts = [x.split('\t')[0] for x in lines]
    expect = [x.split('\t')[1] for x in lines]
    kd = [(cs, t, e) for cs, t, e in zip(cases, ts, expect) if t != e]
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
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
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        k = cs.split(' ')[0]
        per[k] = per.get(k, 0) + 1
    print('judge results:', len(set(expect)), 'distinct texts')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


MUTANTS = [
    ('first_empty', '  return move out;\n}\n\npub fn next_shrink',
     '  return vec_new::<i64>();\n}\n\npub fn next_shrink'),
    ('first_inclusive', '    if shrinkable[i] && sizes[i] > limit {',
     '    if shrinkable[i] && sizes[i] >= limit {'),
    ('first_ignore_kind', '    if shrinkable[i] && sizes[i] > limit {', '    if sizes[i] > limit {'),
    ('next_none', '  return best;', '  return -1;'),
    ('next_tie_last', 'sizes[i] > sizes[best]', 'sizes[i] >= sizes[best]'),
    ('next_smallest', 'sizes[i] > sizes[best]', 'sizes[i] < sizes[best]'),
    ('next_retry', '    if !tried[i] && shrinkable[i] && sizes[i] <= limit {',
     '    if shrinkable[i] && sizes[i] <= limit {'),
    ('next_ignore_kind', '    if !tried[i] && shrinkable[i] && sizes[i] <= limit {',
     '    if !tried[i] && sizes[i] <= limit {'),
    ('next_over_size', '    if !tried[i] && shrinkable[i] && sizes[i] <= limit {',
     '    if !tried[i] && shrinkable[i] {'),
    ('next_total_eq', '  if total <= cap {', '  if total < cap {'),
    ('next_total_zero', '      total = total + sizes[i];', '      total = total + 0;'),
    ('next_sum_oversize', '    if sizes[i] <= limit {', '    if sizes[i] <= MIB20 {'),
    ('next_sum_excludes_equal', '    if sizes[i] <= limit {', '    if sizes[i] < limit {'),
    ('admit_zero', '      out = vec_push::<i64>(move out, 1);', '      out = vec_push::<i64>(move out, 0);'),
    ('admit_size_eq', 'if size > limit ||', 'if size >= limit ||'),
    ('admit_count_eq', 'used >= cap_count', 'used > cap_count'),
    ('admit_total_eq', 'total + size > cap_total', 'total + size >= cap_total'),
    ('admit_no_total', ' || (cap_total >= 0 && total + size > cap_total)', ''),
    ('admit_total_zero', '      total = total + size;', '      total = total + 0;'),
    ('copy_grow', '  if copy_ok && copy_len < old {', '  if copy_ok && copy_len != old {'),
    ('copy_ignore_failure', '  if copy_ok && copy_len < old {', '  if copy_len < old {'),
    ('shrink_all_types', '&& ext_code(name) == 2;', '&& ext_code(name) != 0;'),
    ('shrink_by_path', ' && !by_path(engine) && ext_code', ' && ext_code'),
    ('note_edge', '  if activity_len >= activity_limit() {', '  if activity_len > activity_limit() {'),
    ('turn_run_as', '  return !run_as && has_limit(engine);', '  return has_limit(engine);'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}')
                failed = True
                break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mismatch = j['check'] != h['check']
                failed |= mismatch
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'  CHECK MISMATCH' if mismatch else ''}")
    return failed


def check_structure():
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
    failed |= run_perf()
sys.exit(1 if failed else 0)
