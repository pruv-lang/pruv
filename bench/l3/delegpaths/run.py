"""LMAP-CS runner: generated cases (boundaries + random) judged by Node on the Lair source at 17101ad5
(src/backend/delegation-paths.ts, the write-delegation path checks), hand Rust and Pruv compared on rs/rust and rs/llvm
(every entry runs on both); mutants of root.pruv; a structure check; perf smoke cells (M/L) against hand.
Params are str / bool / i64; results bool / Vec<String> / String.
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
LAIR_COMMIT = '17101ad5'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L', help='perf cells: M (20 parts / 1 KB text) and L (4,096-unit path / 1 MB text)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/delegation-paths.ts at LAIR_COMMIT')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/delegpaths.rs'

# ---------------------------------------------------------------- the lair copy
SRC = 'src/backend/delegation-paths.ts'
SRC_LINES, SRC_SHA = 15, '46f476aba3b5ead6'
IMPORT = "import { isAbsolute } from 'node:path';"
BODY = (4, 15)       # safeParts (l5), inScope (l12), clipText (l15)
CLIP = "export const clipText = (text: string, max: number): string => text.length <= max ? text : `${text.slice(0, max - 1)}…`;"
# KD-1: a cut inside a surrogate pair moves back before the pair (the hand Rust / port cut)
SPEC_CLIP = ("export const clipText = (text: string, max: number): string => text.length <= max ? text : "
             "`${text.slice(0, /[\\uD800-\\uDBFF]/.test(text[max - 2] ?? '') ? max - 2 : max - 1)}…`;")
HEAD = {'posix.ts': "import { posix } from 'node:path';\nconst isAbsolute = posix.isAbsolute;\n",
        'win.ts': "import { win32 } from 'node:path';\nconst isAbsolute = win32.isAbsolute;\n"}


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lines_of(src, a, b):
    return '\n'.join(src.split('\n')[a - 1:b]) + '\n'


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    src = source_text(SRC)
    assert len(src.split('\n')) == SRC_LINES + 1, len(src.split('\n'))
    h = hashlib.sha256(src.encode()).hexdigest()[:16]
    assert h == SRC_SHA, h
    lines = src.split('\n')
    assert lines[1] == IMPORT and lines[14] == CLIP
    assert lines[4].startswith('export function safeParts(') and lines[11].startswith('export const inScope =')
    body = lines_of(src, *BODY)
    assert body.count(CLIP) == 1
    for name, head in HEAD.items():
        (dst / name).write_text(head + body)
        (dst / ('spec.' + name)).write_text(head + body.replace(CLIP, SPEC_CLIP))
    print(f'source: {LAIR_COMMIT} {SRC} {SRC_LINES} lines (sha256 {SRC_SHA}), lines {BODY[0]}-{BODY[1]} as written, '
          f'line 2 asserted and replaced by a posix / win32 isAbsolute header')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


PARTS = ['a', 'abc', 'src', '.', '..', '...', '.git', '.GIT', '.Git', '.gIT', '.GİT', '.gıt', '.gi', '.gitx', 'git', '..git',
         '.g1t', '.hit', '한글', '😀', 'é', 'x.ts', '-', ' ', 'a b', 'C:', 'c:', 'C:x', 'Z:', '1:', 'Ä:', '.git.',
         '.gitignore', 'a\\b', 'a\0b', '\0', '\\', '', '.env', 'node_modules']
LEADS = ['', '/', '//', 'C:/', 'c:/', 'z:/', 'C:', 'C:\\', '\\', '\\\\srv\\x', '1:/', 'Ä:/', '@:/', '[:/', '`:/', '{:/', './',
         '../', 'C:/../', ':/']
CHARS = ['a', 'Z', '.', '/', '한', '😀', 'é', 'g', 'i', 't', 'G', 'I', 'T', ':', '\\', '\0', ' ']
TEXT = ['a', 'b', ' ', '\n', '한', '😀', 'é', '…', '\u2028', 'Z']


def gen_paths(r):
    paths = set()
    for l in LEADS:
        for p in PARTS:
            paths.add(l + p)
            paths.add(l + p + '/a')
            paths.add(l + 'a/' + p)
            paths.add(l + 'a/' + p + '/b')
    for p in PARTS:
        for q in PARTS:
            paths.add(p + '/' + q)
    for t in ['', '/', 'a/', '/a', 'a//b', 'a/./b', 'a/../b', 'a/b/', 'a\0', '\0', 'C:/', 'c:/x', 'C:\\x', 'C:x/y', 'c',
              'cc:/x', ' C:/x', 'C:/', '.', '..', '.git', 'a/.git/b', 'a/.GIT', '.git/config', 'x/.gitignore']:
        paths.add(t)
    # the 4096-unit cap: ASCII, 3-byte (1 unit) and 4-byte (2 units) chars around it
    for n in (4095, 4096, 4097):
        paths.add('a' * n)
        paths.add('한' * n)
        paths.add(('a' * 15 + '/') * (n // 16) + 'b' * (n % 16 or 1))
    for k in (2047, 2048, 2049):
        paths.add('😀' * k)
        paths.add('😀' * k + 'a')
        paths.add('a' + '😀' * k)
    paths.add('😀' * 2048 + '/a')
    paths.add('a' * 4096 + '\\')
    paths.add('a' * 8000)
    for _ in range(args.random):
        k = r.randint(0, 6)
        p = r.choice(LEADS[:6] + [''] * 10) + '/'.join(r.choice(PARTS) for _ in range(k))
        if r.random() < 0.3:
            p = ''.join(r.choice(CHARS) for _ in range(r.randint(0, 12)))
        paths.add(p)
    return sorted(paths)


def scopes_of(r, p):
    out = {'', p, p + '/', p + '/a', 'a', 'a/b', 'src'}
    cuts = [i for i in range(len(p) + 1) if i == len(p) or not ('\udc00' <= p[i] <= '\udfff')]
    for i in r.sample(cuts, min(4, len(cuts))):
        out.add(p[:i])
    i = p.find('/')
    if i > 0:
        out.add(p[:i])
        out.add(p[:i - 1])
        out.add(p[:i] + 'x')
    return sorted(out)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    paths = gen_paths(r)
    for p in paths:
        for win in (0, 1):
            cases.append({'p': 'O', 'path': hx(p), 'win': win})
    for p in paths:
        if len(p) > 200 and r.random() < 0.8:
            continue
        for s in scopes_of(r, p):
            cases.append({'p': 'I', 'path': hx(p), 'scope': hx(s), 'win': r.randint(0, 1)})
    texts = ['', 'a', 'ab', '한', '😀', 'a😀', '😀😀', 'a😀b', '한글😀x', 'é' * 5, '…', '😀' * 10, 'a' * 100]
    for _ in range(args.random // 4):
        texts.append(''.join(r.choice(TEXT) for _ in range(r.randint(0, 30))))
    for t in texts:
        n = len(t.encode('utf-16-le')) // 2
        for m in sorted({1, 2, 3, n - 1, n, n + 1, r.randint(1, n + 2)}):
            if m >= 1:
                cases.append({'p': 'C', 'path': hx(t), 'max': m})
    big = ''.join(r.choice(TEXT) for _ in range(5000))
    for m in (1, 2, 4999, 5000, 7000, 10000):
        cases.append({'p': 'C', 'path': hx(big), 'max': m})
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'delegpaths', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def case_line(cs):
    if cs['p'] == 'O':
        return f"O {cs['path']} {cs['win']}"
    if cs['p'] == 'I':
        return f"I {cs['path']} {cs['scope']} {cs['win']}"
    return f"C {cs['path']} {cs['max']}"


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [line.split('\t') for line in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(case_line(cs) for cs in cases) + '\n')
    kd, by_p = {}, {}
    for cs, row in zip(cases, rows):
        kd[row[2]] = kd.get(row[2], 0) + 1
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; kd column {kd}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row[1]:          # judged by spec (the TS column differs only on KD rows)
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def dec(h):
    try:
        return bytes.fromhex(h).decode() if h not in ('-', '') else ''
    except ValueError:
        return h


def show(cs, out):
    return f"{case_line(cs)[:160]} {dec(cs['path'])[:80]!r} -> {out[:300]}"


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            for e in (err if isinstance(err, list) else [err]):
                print('  ', {k: e[k] for k in ('line', 'code', 'message', 'counterexample') if k in e} if isinstance(e, dict) else e)
            failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, row[2], '\n    want', show(cs, row[1]), '\n    got ', show(cs, got))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('utf16_no_pair', """    if b >= 240 {
      n = n + 1;
    }
    i = i + 1;""", """    if b >= 248 {
      n = n + 1;
    }
    i = i + 1;"""),
    ('cap_ge', 'if n > path_cap() && utf16_len(p) > path_cap() {', 'if n > path_cap() && utf16_len(p) >= path_cap() {'),
    ('drive_no_upper', 'return len(p) > 2 && ((p[0] >= 97 && p[0] <= 122) || (p[0] >= 65 && p[0] <= 90)) && p[1] == 58 && p[2] == 47;',
     'return len(p) > 2 && (p[0] >= 97 && p[0] <= 122) && p[1] == 58 && p[2] == 47;'),
    ('drive_any_os', 'return !(p[0] == 47 || (win && drive_abs(p)));', 'return !(p[0] == 47 || drive_abs(p));'),
    ('dotdot_off', 'if p[a] == 46 && (k == 1 || (k == 2 && p[a + 1] == 46)) {', 'if p[a] == 46 && k == 1 {'),
    ('git_case', """  if k == 4 && p[a] == 46 && (p[a + 1] == 103 || p[a + 1] == 71) && (p[a + 2] == 105 || p[a + 2] == 73) && (p[a + 3] == 116 || p[a + 3] == 84) {
    return false;
  }
  return true;""", """  if k == 4 && p[a] == 46 && p[a + 1] == 103 && p[a + 2] == 105 && p[a + 3] == 116 {
    return false;
  }
  return true;"""),
    ('ok_nul', """    let b: i64 = path[i];
    if b == 0 || b == 92 {
      return false;
    }""", """    let b: i64 = path[i];
    if b == 92 {
      return false;
    }"""),
    ('ok_last_part', '  return part_ok(path, a, n);', '  return a < n;'),
    ('parts_backslash', """    if b == 0 || b == 92 {
      return vec_new::<String>();
    }""", """    if b == 0 {
      return vec_new::<String>();
    }"""),
    ('parts_last', """  if !part_ok(path, a, n) {
    return vec_new::<String>();
  }""", """  if a == n {
    return vec_new::<String>();
  }"""),
    ('scope_slash', 'if len(path) < m || (len(path) > m && path[m] != 47) {', 'if len(path) < m {'),
    ('scope_empty', """  if m == 0 {
    return true;
  }
  if len(path)""", """  if m == 0 {
    return false;
  }
  if len(path)"""),
    ('cut_pair', """      if u + w > k {
        return i;
      }""", """      if u + 1 > k {
        return i;
      }"""),
    ('clip_le', 'if len(text) <= max || utf16_len(text) <= max {', 'if len(text) <= max || utf16_len(text) < max {'),
    ('clip_cut', 'let c: i64 = unit_cut(text, max - 1);', 'let c: i64 = unit_cut(text, max);'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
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
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
