"""LMAP-CG runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/logic/answered-source.ts lines 4 and 13-18), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; a structure check; perf cells against hand (answered_source_kind and answered_source_name, M = 100 records,
L = 100,000 records). Every entry takes i64 / `str` and returns i64 / bool / `String`, so every case runs on both back
ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'cabeafa5'
SOURCE = 'src/logic/answered-source.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/answeredsrc.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
SOURCE_LINES = 19
RANGES = [
    (4, 4, '2ca8792c300b878f', None),
    (13, 18, 'd4ce6eed4b5b0b09', "export function answeredSource(a: Pick<Approval, 'answeredFrom' | 'answeredBy' | 'answeredDevice'>): AnsweredSource | null {"),
]
FIRST4 = 'export const LEGACY_LOCAL_ANSWER = '


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text(SOURCE).split('\n')
    assert len(lines) == SOURCE_LINES, len(lines)
    parts, count = [], 0
    for a, b, h, first in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first if first else lines[a - 1].startswith(FIRST4), (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, first line, hash)')
    # the type import of line 1 is not copied: `Pick<Approval, ...>` and `AnsweredSource` are types, stripped by Node
    (dst / 'lair.ts').write_text(parts[0] + '\n\n' + parts[1] + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a field: `~` absent, `-` '', else the hex of its UTF-8 bytes"""
    return '~' if s is None else s.encode('utf-8').hex() or '-'


FROMS = [None, '', 'local', 'device', 'Local', 'local ', ' local', 'DEVICE', 'devic', 'devices', 'remote', 'host',
         'legacy', 'null', '0']
LEGACY = '호스트 창'
BYS = [None, '', LEGACY, LEGACY + ' ', ' ' + LEGACY, '호스트창', '호스트 차', '호스트  창', '호스트\u00a0창', '호스트 창\n',
       'iPhone 15', '내 폰', '"quoted"\\', 'a\nb', '\t', '\x00', '\x1f', '\u2028', '😀', 'null', 'undefined', ' ']
DEVS = [None, '', 'dev_7f3a9c21', 'phone-1', ' ', '0', '😀', '"x"\\', '\x1f', LEGACY]


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    for f in FROMS:
        for b in BYS:
            for d in DEVS:
                cases.append(f'A {fx(f)} {fx(b)} {fx(d)}')
    pieces = ['호스트', ' ', '창', 'a', '"', '\\', '\n', '\x01', '😀', 'local', 'device', 'é', '\u2029', '/']
    rnd = lambda: ''.join(r.choice(pieces) for _ in range(r.randint(0, 5)))
    for _ in range(args.random):
        f = r.choice(FROMS) if r.random() < 0.8 else rnd()
        b = r.choice(BYS) if r.random() < 0.5 else (None if r.random() < 0.2 else rnd())
        d = r.choice(DEVS) if r.random() < 0.5 else (None if r.random() < 0.3 else rnd())
        cases.append(f'A {fx(f)} {fx(b)} {fx(d)}')
    return cases


OUT_LLVM = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'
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
        extra, err = g.build_llvm_objects(sol['ll'], 'answeredsrc', str(out))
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
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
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
    per, ones = {}, {}
    for cs, e in zip(cases, expect):
        per[cs[0]] = per.get(cs[0], 0) + 1
        ones[f'{cs[0]}={e}'] = ones.get(f'{cs[0]}={e}', 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])[:12]))
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('from_other', '  return 3;\n}', '  return 1;\n}'),
    ('local_kind', '  if from == FROM_LOCAL {\n    return LOCAL;', '  if from == FROM_LOCAL {\n    return DEVICE;'),
    ('device_kind', '  if from == FROM_DEVICE {\n    return DEVICE;', '  if from == FROM_DEVICE {\n    return LEGACY;'),
    ('null_or', '  if len(by) == 0 && len(device) == 0 {', '  if len(by) == 0 || len(device) == 0 {'),
    ('null_by', '  if len(by) == 0 && len(device) == 0 {', '  if len(by) == 0 {'),
    ('name_legacy', '  if k == DEVICE || k == LEGACY {\n    return string_from(by);', '  if k == DEVICE {\n    return string_from(by);'),
    ('name_device', '    return string_from(by);', '    return string_from(device);'),
    ('has_kind', '  return (k == DEVICE || k == LEGACY) && len(device) > 0;', '  return len(device) > 0;'),
    ('has_len', '  return (k == DEVICE || k == LEGACY) && len(device) > 0;', '  return (k == DEVICE || k == LEGACY) && len(device) >= 0;'),
    ('has_legacy', '  return (k == DEVICE || k == LEGACY) && len(device) > 0;', '  return k == DEVICE && len(device) > 0;'),
    ('device_by', '    return string_from(device);', '    return string_from(by);'),
    ('host_kind', '  return answered_source_kind(from, by, device) == LEGACY && string_eq(', '  return string_eq('),
    ('host_lit', 'string_eq(by, "호스트 창")', 'string_eq(by, "호스트창")'),
    ('legacy_text', '  return string_from("호스트 창");', '  return string_from("호스트 창 ");'),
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
    for _, backend in c.PAIRS:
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
    run_perf()
sys.exit(1 if failed else 0)
