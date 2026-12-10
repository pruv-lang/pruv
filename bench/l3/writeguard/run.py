"""LMAP-BN runner: generated cases (boundaries + random) judged by Node on the Lair source at 62c32494
(src/backend/write-guard.ts), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure
check; perf cells against hand (windowsUnknown + target_precheck M = 80 B path, L = 64 KB path of 4,000 parts;
names_of + has_git_part M = 8 parts, L = 10,000 parts). Every entry takes `str` / i64 / `Vec<String>` and returns
bool / i64 / String / `Vec<String>`, so every case runs on both back ends.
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
LAIR_COMMIT = '62c32494'
GUARD = 'src/backend/write-guard.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {GUARD} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/writeguard.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
RANGES = [
    (9, 29, 'dc282e95deef045c', 'const REASON = {'),  # REASON, DEVICE, isGitPart, windowsUnknown
    (37, 38, '73d01f56eae2a721', '  const no = (reason: string): WriteCheck => ({ ok: false, reason });'),  # no, l38
    (45, 55, '8b6fa495d08ca4fa', "  const sepRe = process.platform === 'win32' ? /[\\\\/]+/ : /\\/+/;"),  # .. the head loop
    (57, 57, 'c0b181d99abbea01', '  const names = (start ? target.slice(start.length) : tail).split(sepRe).filter(Boolean);'),
    (89, 89, 'fb7b375156268f36', '  if (below.some(isGitPart)) return no(REASON.git);'),
]
# spec.ts, KD-2: the win32 fold of norm (l50) and full (l53, and the glue's copy) lowers A-Z only
WIN_FOLD = ".replace(/\\//g, '\\\\').toLowerCase()"
SPEC_FOLD = ".replace(/\\//g, '\\\\').replace(/[A-Z]+/g, s => s.toLowerCase())"


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def glue(r):
    # the judged lines inside fns that bind their free names; `process` is a parameter (posix or win32), the real
    # paths are markers, and `start` is '' (the host's `parse(target).root` part is not ported)
    return (r[0] + '\n'
            'export function precheck(target: string) {\n' + r[1] + '\n  return null;\n}\n'
            'export function headNames(process: { platform: string }, given: string, target: string) {\n'
            "  const cwd = given, root = given, realCwd = 'real cwd', realRoot = 'real root';\n"
            + r[2] + '\n'
            "  const start = '';\n"
            + r[3] + '\n'
            '  return { head: norm(given), full: win ? target' + WIN_FOLD + ' : target, matched: base !== undefined,\n'
            '           offset: target.length - tail.length, names };\n}\n'
            'export function hasGit(below: string[]) {\n'
            '  const no = (reason: string) => ({ ok: false, reason });\n' + r[4] + '\n  return null;\n}\n'
            'export { REASON, DEVICE, isGitPart, windowsUnknown };\n')


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text(GUARD).split('\n')
    parts, count = [], 0
    for a, b, h, first in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {GUARD} match {LAIR_COMMIT} (number, first line, hash)')
    s = glue(parts)
    (dst / 'lair.ts').write_text(s)
    assert s.count(WIN_FOLD) == 3, s.count(WIN_FOLD)
    (dst / 'spec.ts').write_text(s.replace(WIN_FOLD, SPEC_FOLD))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


DEV = ['COM¹', 'lpt³.txt', 'nul.', 'conin$', 'ConOut$.x', 'con', 'CON', 'prn', 'aux', 'nul', 'Nul', 'com', 'lpt',
       'comx', 'com10', 'com1', 'COM9', 'lpt0', 'lpt1.x', 'nul.txt', 'nula', 'con.', 'conin', 'conin$.', 'conout$',
       'conou$', 'conout', 'COM²', 'LPT²', 'COM⁴', 'com¹²', 'com¹.', 'CONIN$X', 'conin$$', '', 'c', 'co', 'nul ', ' nul',
       'auxx', 'aux.y.z', 'ﬀ', 'ı', 'ﬃ', 'cOn', 'pRn.', 'com\u00b9x', 'com\u2071', 'nuL..', 'con\u0130', 'com٣', 'com१',
       'conIN$', 'CONOUT$.', 'conout$x', 'lpt9.', 'prn.a.b']
GIT = ['.git', '.GIT. .', '.gİt', '.git.', '.git ', '.gi', 'git', '..git', '.gitx', '.Git...', ' .git', '.git/', '', '.',
       '.KIT', '.git. . .', '.GiT', '.giT ', '.git\t', '.gi t', '.g', '.gıt', '.gİT', 'x.git', '.git..x', '. git',
       '.\u212agit', '.git\u0307', '..', '.git.git']
WIN = ['\\\\?\\c', '//./x', '\\\\.\\', '\\/?/', '//?', '//?x/', '//a/b', '\\\\server\\share', 'c:', 'c:x', 'C:\\x',
       'c:/x', 'Z:', '1:', ':', 'a/b:c', 'c:/a:b', 'c:/a/con', 'c:/a/con.txt', 'x/nul. /y', 'a\\\\b', 'COM¹',
       '/lpt³.txt/x', 'c:\\Users\\dev\\file.txt', 'c:/aux.', 'c:/aux. .', 'c:/x/prn ', '', '/', '\\', 'nul', 'a/nul',
       'c:nul', 'cc:/x', 'é:/x', 'c:\\conin$\\x', 'src/ConOut$.x/a', 'src//nul', 'src/', 'src/.', 'com¹/', 'x/lpt¹ . ']
TGT = ['', '~', '~x', 'a~', 'a$b', '%x', 'a\0b', 'abc', '한글', '$', 'x%', '/tmp/x', '\0', 'a b', '~/x', 'é~', '😀$']
ROOTS = ['/Users/dev/proj', '/Users/dev/proj/', '/Users/dev/proj//', '/', '//', '', '/tmp', 'C:/Users/Dev/Proj',
         'c:\\users\\dev\\proj\\', 'C:\\Users\\Dev\\Proj', 'C:/Users/İ', 'D:/K', 'D:/\u212a', 'C:/Users/결과', '/a/😀',
         'C:/A/ß', '\\\\srv\\share', 'C:/X\\', 'rel/dir']
SUFFIX = ['', '/', '\\', '/a', '\\a', '/a/b', '/.git/x', '\\.GIT\\cfg', '//x', 'x', '/A/B', '/..', '/x/.git. .',
          '/😀/결과', 'Z']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    cases += [f'D {hx(s)}' for s in DEV]
    cases += [f'G {hx(s)}' for s in GIT]
    cases += [f'W {hx(s)}' for s in WIN + DEV + GIT]
    cases += [f'T {hx(s)}' for s in TGT + WIN]
    for p in (0, 1):
        for given in ROOTS:
            for other in ROOTS:
                for suf in SUFFIX:
                    if r.random() < 0.35 or other == given:
                        cases.append(f'H {p} {hx(given)} {hx(other + suf)}')
    cases.append('L -')
    for v in [['.git'], ['a', '.GIT. '], ['a', 'b'], ['.gİt'], ['', '.git']]:
        cases.append('L ' + ','.join(hx(x) for x in v))
    # random: texts from pieces (slashes, dots, spaces, colons, device and .git names, cases, Unicode)
    pieces = ['/', '\\', '.', ' ', ':', 'a', 'B', 'c', 'con', 'NUL', 'com', 'lpt', '¹', '³', '1', '$', 'in', 'out',
              '.git', '.GIT', 'g', 'it', 'İ', '\u212a', '결', '😀', '?', '~', '%', 'x:', 'C:', '\0']
    for i in range(args.random):
        t = ''.join(r.choice(pieces) for _ in range(r.randint(0, 9)))
        k = i % 7
        if k == 0:
            cases.append(f'D {hx(t)}')
        elif k == 1:
            cases.append(f'G {hx(t)}')
        elif k == 2:
            cases.append(f'W {hx(t)}')
        elif k == 3:
            cases.append(f'T {hx(t)}')
        elif k in (4, 5):
            given = r.choice(ROOTS) if r.random() < 0.5 else t
            target = (given if r.random() < 0.5 else r.choice(ROOTS)) + ''.join(r.choice(pieces) for _ in range(r.randint(0, 6)))
            if r.random() < 0.3:
                target = target.swapcase()
            cases.append(f'H {i % 2} {hx(given)} {hx(target)}')
        else:
            names = [''.join(r.choice(pieces[2:]) for _ in range(r.randint(1, 4))).replace(',', '') for _ in range(r.randint(0, 5))]
            cases.append('L ' + (','.join(hx(x) for x in names) or '-'))
    return cases

GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'writeguard', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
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
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('dev_nul', 'word3(t, lo, 110, 117, 108)', 'word3(t, lo, 110, 117, 109)'),
    ('dev_sup3', '|| t[at + 1] == 179) {', '|| t[at + 1] == 180) {'),
    ('dev_last', '  return device_at(raw, lo, trim_dots(raw, lo, n));', '  return false;'),
    ('trim_space', '  while e > lo && (t[e - 1] == 46 || t[e - 1] == 32)\n', '  while e > lo && (t[e - 1] == 46)\n'),
    ('git_case', 'lower(part[3]) == 116;', 'part[3] == 116;'),
    ('unc_dot', '(raw[2] == 63 || raw[2] == 46)', 'raw[2] == 63'),
    ('drive_rest', '    start = 2;', '    start = 0;'),
    ('precheck_tilde', '  if n == 0 || target[0] == 126 {', '  if n == 0 || target[0] == 127 {'),
    ('fold_slash', '        out = string_push_char(move out, 92);', '        out = string_push_char(move out, 47);'),
    ('norm_back', '  while hi > 0 && is_slash(text[hi - 1])', '  while hi > 0 && text[hi - 1] == 47'),
    ('head_sep', '    sep = 92;', '    sep = 47;'),
    ('tail_units', '      n = n + 2;', '      n = n + 1;'),
    ('names_empty', '      if lo < k {', '      if lo <= k {'),
    ('names_posix', '    if k == n || is_sep(tail[k], platform) {', '    if k == n || is_sep(tail[k], 0) {'),
    ('git_any', '    if is_git_part(vec_get::<String>(names, q)) {', '    if q > 0 && is_git_part(vec_get::<String>(names, q)) {'),
    ('reason_text', '".git 아래 경로야. .git 은 고치지 마."', '"git. 아래 경로야. .git 은 고치지 마."'),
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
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
