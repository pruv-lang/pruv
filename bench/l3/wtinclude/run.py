#!/usr/bin/env python3
"""LMAP-UU runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of src/backend/worktrees.ts and
git-changes.ts at f332d96f1 (LMAP-O form, see assemble.py), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the fn
structure against hand; smoke perf cells (time, allocations, peak heap) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, json, os, random, re, shutil, statistics, subprocess, sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(HERE))
from llvm_lto import bench_link_args
import assemble

LAIR = os.environ.get('LAIR_REPO', '/Users/spica4345/Projects/lair')
COMMIT = 'f332d96f1'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files of assemble.FILES at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)


# ---------------------------------------------------------------- the Lair copy and the judge pieces
def lair_copy():
    dst = WORK / 'lair'
    shutil.rmtree(dst, ignore_errors=True)
    if args.lair_copy:
        shutil.copytree(Path(args.lair_copy).resolve(), dst)
    else:
        assemble.fetch(LAIR, COMMIT, dst)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    gate, pieces, count = assemble.build(lair)
    src = {f: (lair / f).read_text().split('\n') for f in assemble.FILES}
    for f, piece in pieces:
        assert any(src[f][i:i + len(piece)] == piece for i in range(len(src[f]))), f'judge piece is not a run of Lair lines: {piece[0]}'
    return len(pieces), count


# ---------------------------------------------------------------- cases
SEGS = ['a', 'b', 'B', 'Z', 'a.txt', 'dir', '.env', '.hidden', 'é', '한글', '😀', '', '￿', '𐀀', 'z', 'a b', 'a-b', 'a_b', 'A']
LIMITS = [9007199254740991, 1234567890123456, 1000000000000, 999999999999, 1000000, 999999, 1000, 999, 100, 5, 2, 1, 0]
CAND, FILEL, BYTEL = 5000, 1000, 200 * 1024 * 1024


def rand_path(r):
    segs = [r.choice(SEGS) for _ in range(r.randint(1, 4))]
    p = '/'.join(segs)
    return p + '/' if r.random() < 0.08 else p


def cand(path, r=None, ignored=True, link=False, file=True, readable=True, size=None):
    return {'path': path, 'ignored': ignored, 'link': link, 'file': file, 'readable': readable,
            'size': size if size is not None else (r.choice([0, 1, 10, 4096, 1048575, 1048576, 1048577, 123456789]) if r else 10)}


def pcase(cands, haspat=True, killed=False, cl=CAND, fl=FILEL, bl=BYTEL, approval='-'):
    return {'k': 'P', 'haspat': haspat, 'killed': killed, 'candLimit': cl, 'fileLimit': fl, 'byteLimit': bl, 'approval': approval, 'cands': cands}


def gen_include(r, out):
    c = cand
    # sort order: byte order differs from UTF-16 order for the astral characters, U+E000..U+FFFF, and a few ASCII ties
    for group in (['a/😀', 'a/', 'a/￿', 'a/𐀀', 'a/z'], ['😀', '￿', '', 'ࠀ', 'é'], ['a', 'B', 'A', 'b', 'a/b', 'a.b', 'a b', 'a-b', 'ab', 'a/'], ['🙂', '😀', '𐀁', '𐀀']):
        for perm in range(6):
            ps = group[:]
            r.shuffle(ps)
            out.append(pcase([c(p, r) for p in ps], approval=r.choice('-SO')))
            out.append(pcase([c(p if p.endswith('/') else p + '/', r, link=(i % 3 == 0)) for i, p in enumerate(ps)] + [c('x/' + p, r, file=False) for p in ps[:2]]))
    # every skip reason, alone and in the order they are decided
    for link in (False, True):
        for file in (False, True):
            for readable in (False, True):
                for nested in (False, True):
                    out.append(pcase([c('d/x' + ('/' if nested else ''), None, link=link, file=file, readable=readable), c('d/y', None)]))
                    out.append(pcase([c('d/x' + ('/' if nested else ''), None, ignored=False, link=link, file=file, readable=readable), c('d/y', None)]))
    # patterns, killed, the candidate limit, the file and byte limits
    base = [c('a', None, size=5), c('b/c', None, size=7)]
    for haspat in (False, True):
        for killed in (False, True):
            for approval in '-SO':
                out.append(pcase(base, haspat, killed, approval=approval))
    out.append(pcase([], True)); out.append(pcase([], False)); out.append(pcase([], True, True, approval='S'))
    for n in (3, 4, 5, 6):
        for cl in (4, 5, 6):
            out.append(pcase([c(f'f{i}', None) for i in range(n)], cl=cl, fl=2))
    for n in (999, 1000, 1001, 1002):
        out.append(pcase([c(f'f{i:04d}', None, size=1) for i in range(n)], approval='S'))
    out.append(pcase([c(f'f{i:04d}', None, size=1) for i in range(1001)], cl=1000))  # 1001 candidates over a limit of 1000
    out.append(pcase([c(f'f{i:04d}', None, size=1) for i in range(1000)], cl=1000))
    out.append(pcase([c(f'f{i:04d}', None, size=1) for i in range(1001)] + [c(f'g{i}', None, ignored=False) for i in range(5)]))
    for sizes in ([BYTEL], [BYTEL + 1], [BYTEL - 1, 1], [BYTEL - 1, 2], [1], [0], [2 ** 40], [2 ** 40, 1], [10 ** 15, 10 ** 15], [2 ** 53 - 2, 1], [4503599627370495, 4503599627370496],
                  [123456789012, 1], [1048576 * 1500, 5], [2 ** 53 - 1, 0], [1048576, 1048576, 1]):
        for fl in (FILEL, 1, 0):
            out.append(pcase([c(f'f{i}', None, size=s) for i, s in enumerate(sizes)], fl=fl))
    out.append(pcase([c('a', None, size=4), c('b', None, size=4)], bl=7))
    out.append(pcase([c('a', None, size=4), c('b', None, size=4)], bl=8))
    out.append(pcase([c('a', None, size=4), c('b', None, size=4)], bl=0, fl=1))  # both over: files first
    for lim in LIMITS:
        for killed in (True, False):
            out.append(pcase([c('a', None, size=1), c('b', None, size=2), c('c', None, size=3)], killed=killed, fl=lim, bl=1))
    # random
    for _ in range(args.random):
        paths = list({rand_path(r) for _ in range(r.randint(0, 12))} - {'.worktreeinclude'})
        r.shuffle(paths)
        cands = [c(p, r, ignored=r.random() < 0.75, link=r.random() < 0.12, file=r.random() < 0.9, readable=r.random() < 0.9) for p in paths]
        out.append(pcase(cands, r.random() < 0.9, r.random() < 0.05, r.choice([CAND, 3, 5, 12, 1]), r.choice([FILEL, 1, 2, 3, 6, 0]),
                         r.choice([BYTEL, 10, 1048576, 5000000, 2 ** 31]), r.choice('-SO')))


def stat_rec(a, b, path):
    return f'{a}\t{b}\t{path}\0'


def bcase(names, stats, ok=True, limit=500):
    return {'k': 'B', 'names': names, 'stats': stats, 'statsok': ok, 'limit': limit}


def names_of(rows):  # [(status, path)]
    return ''.join(f'{s}\0{p}\0' for s, p in rows)


def gen_changes(r, out):
    # kinds and the first character of a status
    for st in ['A', 'D', 'M', 'T', 'R', 'C', 'U', 'X', 'B', 'a', 'm', '', 'Mx', 'Ax', 'Dxy', 'T100', 'R100', 'é', ' M', '0']:
        out.append(bcase(names_of([(st, 'p/q')]), stat_rec(3, 4, 'p/q')))
        out.append(bcase(names_of([(st, 'p/q'), ('M', 'z')]), ''))
    # counts
    for a, b in [(0, 0), (1, 2), (7, 0), (999999999999999, 999999999999999), (100000000000000, 1), (123456789012345, 5), ('007', '00'), ('0', '12')]:
        out.append(bcase(names_of([('M', 'a'), ('A', 'b')]), stat_rec(a, b, 'a') + stat_rec(a, b, 'b')))
    # binary, malformed and duplicate stats
    for st in ['-\t-\ta\0', '-\t5\ta\0', '5\t-\ta\0'.replace('5\t-', '5\t5'), '1\t2\t\0', '1\t2\0', '1\ta\0', 'x\t1\ta\0', '1\tx\ta\0', '\t2\ta\0', '1\t\ta\0', '1 2 a\0', '1\t2\ta\0\0', '\0\0', '1\t2\ta',
               '1\t2\ta\0' + '3\t4\ta\0', '-\t-\ta\0' + '3\t4\ta\0', '3\t4\ta\0' + '-\t-\ta\0', '1\t2\tb\0', '1\t2\ta/b\0', '1\t2\ta\tb\0', '1\t2\t\ta\0', '1\t2\ta\nb\0',
               '१\t2\ta\0', '1\t2\t a\0', '1\t2\tA\0', '1\t2\ta\0-\t-\tb\0']:
        out.append(bcase(names_of([('M', 'a'), ('A', 'b'), ('D', 'a/b'), ('M', 'a\tb'), ('M', 'a\nb'), ('M', ' a'), ('M', 'A'), ('M', '')]), st))
        out.append(bcase(names_of([('M', 'a')]), st, ok=False))
    # name-status shapes: odd tail, empty parts, duplicates
    for names in ['M\0a', 'M\0a\0M', 'M\0', 'M', '', '\0', '\0\0', '\0a\0', 'M\0\0', 'M\0a\0A\0a\0', 'A\0a\0D\0a\0', 'D\0a\0A\0a\0M\0a\0', 'X\0a\0M\0b\0', 'M\0a\0X\0b\0M\0c\0',
                  'M\0a\0\0', 'M\0a\0M\0b\0M\0', 'M\0é\0M\0😀\0M\0\0M\0￿\0M\0𐀀\0M\0z\0']:
        out.append(bcase(names, stat_rec(1, 1, 'a') + stat_rec(2, 2, 'é')))
    # sorting and the limit
    for group in (['a/😀', 'a/', 'a/￿', 'a/𐀀', 'a/z'], ['😀', '￿', '', 'ࠀ', 'é', 'z', 'B', 'a', 'A'], ['a', 'a/b', 'a.b', 'a b', 'a-b', 'ab', 'a/', 'a//b']):
        for _ in range(5):
            ps = group[:]
            r.shuffle(ps)
            for lim in (500, 3, 1, 0):
                out.append(bcase(names_of([(r.choice('MAD'), p) for p in ps]), ''.join(stat_rec(i + 1, i, p) for i, p in enumerate(ps)), True, lim))
    for n in (499, 500, 501, 502, 505):
        ps = [f'dir/f{i:04d}' for i in range(n)]
        r.shuffle(ps)
        out.append(bcase(names_of([('M', p) for p in ps]), ''.join(stat_rec(1, 1, p) for p in ps)))
    for n in (0, 1, 2, 3, 4):
        for lim in (0, 1, 2, 3, 4, 5):
            ps = [f'f{i}' for i in range(n)]
            out.append(bcase(names_of([('A', p) for p in ps]), '', True, lim))
    # random
    for _ in range(args.random):
        ps = list({rand_path(r).rstrip('/') or 'x' for _ in range(r.randint(0, 10))})
        rows = [(r.choice(['M', 'A', 'D', 'T', 'M', 'R', 'X', 'Mx', '']), p) for p in ps]
        if ps and r.random() < 0.2:
            rows.append((r.choice('MAD'), r.choice(ps)))
        stats = ''
        for _, p in rows:
            x = r.random()
            if x < 0.15:
                stats += stat_rec('-', '-', p)
            elif x < 0.25:
                stats += stat_rec('-', r.randint(0, 9), p)
            elif x < 0.8:
                stats += stat_rec(r.choice([0, 1, 9, 10, 12345, 10 ** 14, 999999999999999]), r.choice([0, 1, 9, 77, 10 ** 12]), p)
            elif x < 0.85:
                stats += stat_rec(r.choice(['x', '', '1x']), 3, p)
        if r.random() < 0.1:
            stats += stat_rec(5, 6, 'zz-extra')
        names = names_of(rows)
        if r.random() < 0.05:
            names = names[:-1] if names else names
        out.append(bcase(names, stats, r.random() < 0.9, r.choice([500, 500, 3, 1, 0, 7])))


def fcase(path, code=0, o='M\0', bsrc='-', asrc='-'):
    return {'k': 'F', 'path': path, 'code': code, 'out': o, 'bsrc': bsrc, 'asrc': asrc}


def gen_file(r, out):
    paths = ['a', 'a/b', 'dir/sub/file.txt', '.gitignore', '.git2', '.gitx/y', 'a/.git', 'a/.git/b', '.git', '.GIT', '.Git', '.gIt', '.gIT', '.git/x', '.GIT/config', '.GİT', '.gıt', '.gİt', '.gi', '.gitt', '.git', '.hidden/x', 'a.', 'a/b.', '. ', ' .', '...', '..a', 'a..',
             '', '.', '..', '/', '/a', 'a/', 'a//b', '//', 'a/./b', 'a/../b', './a', '../a', 'a/.', 'a/..', 'a\\b', '\\', 'a\0b', '\0', 'a/\0', 'a b', '한글/경로', '😀/𐀀', 'é/ü']
    for p in paths:
        out.append(fcase(p))
    # the UTF-16 length: 4096 is allowed, 4097 is not (an astral character is two units)
    for unit, n in (('a', 4096), ('a', 4097), ('😀', 2048), ('😀', 2049), ('é', 4096), ('é', 4097), ('한', 4096), ('한', 4097), ('￿', 4096), ('￿', 4097)):
        out.append(fcase(unit * n))
    out.append(fcase('😀' * 2047 + 'a'))
    out.append(fcase('😀' * 2047 + 'ab'))
    out.append(fcase('😀' * 2047 + 'é'))
    out.append(fcase('/'.join(['ab'] * 1365) + 'a'))
    out.append(fcase('/'.join(['ab'] * 1366)))
    # diff outputs: code, kind, sides, hidden reasons
    for code in (0, 1, 128, -1):
        for o in ('A\0a\0', 'D\0a\0', 'M\0a\0', 'T\0a\0', 'R100\0a\0b\0', 'X\0a\0', '', '\0', '\0M', 'Mx\0a\0', 'Ax', 'Dy', 'a\0', ' M', 'é', 'U\0a\0', 'C\0a\0'):
            for bsrc in '-TN':
                for asrc in '-TN':
                    if (code == 0 and o[:1] in 'ADMT' and o) or (bsrc, asrc) in (('-', '-'), ('T', 'N')):
                        out.append(fcase('x/y', code, o, bsrc, asrc))
    for _ in range(args.random // 3):
        out.append(fcase(r.choice(paths), r.choice([0, 0, 0, 1]), r.choice(['A\0p\0', 'D\0p\0', 'M\0p\0', 'T\0p\0', 'X\0p\0', '']), r.choice('-TN'), r.choice('-TN')))


def gen_undo(r, out):
    def u(changed, planned):
        out.append({'k': 'U', 'changed': changed, 'planned': planned})
    u([], []); u([], ['a']); u(['a'], []); u(['a'], ['a']); u(['a', 'b'], ['a']); u(['a', 'a'], ['b']); u(['a', 'b'], ['b', 'a']); u([''], ['']); u([''], []); u(['a, b'], [])
    for n in range(0, 9):
        u([f'o{i}' for i in range(n)], ['p'])
        u([f'o{i}' for i in range(n)] + ['p'], ['p'])
        u(['p'] + [f'o{i}' for i in range(n)], ['p'])
    u(['é', '한글/x', '😀', 'a b'], ['한글/x']); u(['x, y', 'z'], ['z']); u(['A', 'a'], ['a']); u(['a/b', 'a'], ['a']); u(['a', 'a/'], ['a'])
    for _ in range(args.random // 3):
        pool = [rand_path(r) for _ in range(12)]
        u([r.choice(pool) for _ in range(r.randint(0, 9))], [r.choice(pool) for _ in range(r.randint(0, 6))])


def gen_cases():
    r = random.Random(args.seed)
    out = []
    for g in (gen_include, gen_changes, gen_file, gen_undo):
        g(r, out)
    return out


# ---------------------------------------------------------------- judging
def run_node(lair, cases):
    (WORK / 'cases.json').write_text(json.dumps(cases))
    p = subprocess.run(['node', '--no-warnings', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return [x.split('\t') for x in p.stdout.split('\n')[:-1]], p.stderr.strip()


def judged_cases():
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {COMMIT}')
    cases = gen_cases()
    rows, note = run_node(lair, cases)
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(x[1] for x in rows) + '\n')
    expect = [x[0] for x in rows]
    kinds = {}
    for case in cases:
        kinds[case['k']] = kinds.get(case['k'], 0) + 1
    print(f'judge: {len(cases)} cases by kind {dict(sorted(kinds.items()))}' + (f' ({note})' if note else ''))
    return cases, expect


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    """-> (exe, None) or (None, compile error json)"""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        p = command(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        p = command(a + ['--emit', 'rs', '-o', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe, None


def build_backend(backend):
    return build(backend, f'rs_{backend}')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'{len(got)} answers for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('\t')
        for lane, ans in (('hand', h), ('pruv', s)):
            if lane in lanes and ans != e:
                diffs.append((lane, i, e, ans))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (hand and Pruv judged against spec)')
        for d in diffs[:6]:
            print('  DIFF', d[0], d[1], 'want', d[2][:100], 'got', d[3][:100], json.dumps(cases[d[1]], ensure_ascii=False)[:160])
        failed |= bool(diffs)
    return failed



# ---------------------------------------------------------------- mutants (string edits of root.pruv)
SKIP_HEAD = 'fn skip_why(path: str, link: bool, file: bool, readable: bool) -> Option<SkipWhy> {\n'
MUTANTS = [
    ('cmp16_astral_not_below', [('if p >= 240 && (q == 238 || q == 239) { return -1; }', 'if false { return -1; }', 1)]),
    ('cmp16_astral_not_below_q', [('if q >= 240 && (p == 238 || p == 239) { return 1; }', 'if false { return 1; }', 1)]),
    ('cmp16_astral_ee_only', [('(q == 238 || q == 239) { return -1; }', '(q == 238) { return -1; }', 1)]),
    ('cmp16_astral_ef_only', [('(p == 238 || p == 239) { return 1; }', '(p == 239) { return 1; }', 1)]),
    ('cmp16_descending', [('if p < q { return -1; }\n      return 1;', 'if p < q { return 1; }\n      return -1;', 1)]),
    ('cmp16_prefix_longer_first', [('  if nx < ny { return -1; }\n  if nx > ny { return 1; }\n  return 0;', '  if nx < ny { return 1; }\n  if nx > ny { return -1; }\n  return 0;', 1)]),
    ('ends_slash_first_byte', [('n > 0 && u8(b[n - 1]) == 47', 'n > 0 && u8(b[0]) == 47', 1)]),
    ('ceil_mb_floor', [('if bytes % 1048576 > 0 { m = m + 1; }', 'if bytes % 1048576 > 1 { m = m + 1; }', 1)]),
    ('ceil_mb_decimal', [('bytes / 1048576;', 'bytes / 1000000;', 1)]),
    ('skip_nested_off', [('if ends_slash(path) { return Some(SkipWhy::Nested); }', 'if false { return Some(SkipWhy::Nested); }', 1)]),
    ('skip_nested_after_unreadable', [(SKIP_HEAD + '  if ends_slash(path) { return Some(SkipWhy::Nested); }\n  if !readable { return Some(SkipWhy::Unreadable); }',
                                       SKIP_HEAD + '  if !readable { return Some(SkipWhy::Unreadable); }\n  if ends_slash(path) { return Some(SkipWhy::Nested); }', 1)]),
    ('skip_link_before_unreadable', [('  if !readable { return Some(SkipWhy::Unreadable); }\n  if link { return Some(SkipWhy::Link); }', '  if link { return Some(SkipWhy::Link); }\n  if !readable { return Some(SkipWhy::Unreadable); }', 1)]),
    ('skip_notfile_before_link', [('  if link { return Some(SkipWhy::Link); }\n  if !file { return Some(SkipWhy::NotFile); }', '  if !file { return Some(SkipWhy::NotFile); }\n  if link { return Some(SkipWhy::Link); }', 1)]),
    ('skip_notfile_off', [('if !file { return Some(SkipWhy::NotFile); }', 'if false { return Some(SkipWhy::NotFile); }', 1)]),
    ('skip_unreadable_off', [('if !readable { return Some(SkipWhy::Unreadable); }', 'if false { return Some(SkipWhy::Unreadable); }', 1)]),
    ('skip_link_off', [('if link { return Some(SkipWhy::Link); }', 'if false { return Some(SkipWhy::Link); }', 1)]),
    ('plan_killed_ignored', [('if killed || len(cands) > cand_limit {', 'if len(cands) > cand_limit {', 1)]),
    ('plan_cand_limit_inclusive', [('if killed || len(cands) > cand_limit {', 'if killed || len(cands) >= cand_limit {', 1)]),
    ('plan_has_pattern_ignored', [('  if has_pattern {\n    if killed', '  if true {\n    if killed', 1)]),
    ('plan_ignored_not_checked', [('if vec_get::<Cand>(cands, i).ignored {', 'if true {', 1)]),
    ('plan_ignored_inverted', [('if vec_get::<Cand>(cands, i).ignored {', 'if !vec_get::<Cand>(cands, i).ignored {', 1)]),
    ('plan_file_size_zero', [('size: vec_get::<Cand>(cands, i).size });', 'size: 0 });', 1)]),
    ('plan_files_unsorted', [('  vec_sort_by::<File>(inout files, by_file);\n', '', 1)]),
    ('plan_skipped_unsorted', [('  vec_sort_by::<Skip>(inout skipped, by_skip);\n', '', 1)]),
    ('plan_bytes_skip_first', [('  let mut k: usize = 0;\n  while k < len(files)', '  let mut k: usize = 1;\n  while k < len(files)', 1)]),
    ('plan_bytes_count', [('bytes = sat_add(bytes, vec_get::<File>(files, k).size);', 'bytes = sat_add(bytes, 1);', 1)]),
    ('plan_over_files_inclusive', [('if len(files) > file_limit {', 'if len(files) >= file_limit {', 1)]),
    ('plan_over_files_count', [('over_count = u64(len(files));', 'over_count = u64(len(files)) + 1;', 1)]),
    ('plan_over_files_after_bytes', [('if len(files) > file_limit {', 'if len(files) > file_limit && bytes <= byte_limit {', 1)]),
    ('plan_over_bytes_inclusive', [('if bytes > byte_limit {', 'if bytes >= byte_limit {', 1)]),
    ('plan_over_bytes_count', [('over_count = ceil_mb(bytes);', 'over_count = bytes / 1048576;', 1)]),
    ('plan_over_bytes_overwrites', [('    Some(o) => {},\n  }\n  return Include', '    Some(o) => { if bytes > byte_limit { over = Some(OverKind::Bytes); over_count = ceil_mb(bytes); } },\n  }\n  return Include', 1)]),
    ('flags_approved_or', [('has_approval && same_hash;', 'has_approval || same_hash;', 1)]),
    ('flags_changed_without_approval', [('changed: has_approval && !approved', 'changed: !approved', 1)]),
    ('flags_changed_ignores_hash', [('changed: has_approval && !approved', 'changed: has_approval', 1)]),
    ('digits_separator', [('string_push_char(move o, 44)', 'string_push_char(move o, 46)', 1)]),
    ('digits_zero_empty', [('  if len(out) == 0 { out = string_push_char(move out, 48); }\n', '', 1)]),
    ('digits_lead_zero_group', [('} else if g > 0 {', '} else if g >= 0 {', 1)]),
    ('digits_no_pad', [('string_push_int_pad(move o, i64(g), 3)', 'string_push_int(move o, i64(g))', 1)]),
    ('digits_g1_scale', [('(n / 1000) % 1000', '(n / 1000) % 100', 1)]),
    ('digits_g2_scale', [('(n / 1000000) % 1000', '(n / 100000) % 1000', 1)]),
    ('digits_g3_scale', [('(n / 1000000000) % 1000', '(n / 100000000) % 1000', 1)]),
    ('digits_g4_scale', [('(n / 1000000000000) % 1000', '(n / 100000000000) % 1000', 1)]),
    ('digits_g5_scale', [('n / 1000000000000000;', 'n / 100000000000000;', 1)]),
    ('digits_g5_started', [('out = group_part(move out, g4, g5 > 0);', 'out = group_part(move out, g4, false);', 1)]),
    ('digits_g1_started', [('out = group_part(move out, g0, g5 > 0 || g4 > 0 || g3 > 0 || g2 > 0 || g1 > 0);', 'out = group_part(move out, g0, g1 > 0);', 1)]),
    ('over_cand_text', [('너무 많아(', '너무 많아 (', 1)]),
    ('over_cand_limit_shown', [('개 한도). 패턴을 좁혀 줘.', '개 한도) 패턴을 좁혀 줘.', 1)]),
    ('over_files_text', [('"복사할 파일이 "', '"복사할 파일이  "', 1)]),
    ('over_files_limit_is_count', [('    OverKind::Files => {\n      out = add(move out, "복사할 파일이 ");\n      let shown: String = group_digits(count);\n      out = add(move out, shown);\n      out = add(move out, "개라 한도(");\n      let limit: String = group_digits(u64(file_limit));',
                                    '    OverKind::Files => {\n      out = add(move out, "복사할 파일이 ");\n      let shown: String = group_digits(count);\n      out = add(move out, shown);\n      out = add(move out, "개라 한도(");\n      let limit: String = group_digits(count);', 1)]),
    ('over_files_tail', [('개)를 넘었어. 패턴을 좁혀 줘.', '개)를 넘었어 패턴을 좁혀 줘.', 1)]),
    ('over_bytes_limit_text', [('MB 라 한도(200MB)', 'MB 라 한도(100MB)', 1)]),
    ('over_bytes_label', [('"복사할 파일이 합계 "', '"복사할 파일이 총 "', 1)]),
    ('split_nul_start', [('      s = i + 1;\n    }\n    i = i + 1;\n  }\n  return move spans;', '      s = i;\n    }\n    i = i + 1;\n  }\n  return move spans;', 1)]),
    ('digits_value_cap', [('n < 1000000000000000 && d >= 48', 'n < 10000000000000 && d >= 48', 1)]),
    ('digits_value_offset', [('n * 10 + u64(d - 48)', 'n * 10 + u64(d - 47)', 1)]),
    ('stat_first_dash_not_binary', [('    binary = true;\n    i = i + 1;', '    binary = false;\n    i = i + 1;', 1)]),
    ('stat_first_tab_other', [('if i >= hi || u8(b[i]) != 9 { return None; }\n  i = i + 1;\n  if i < hi && u8(b[i]) == 45 {', 'if i >= hi || u8(b[i]) != 32 { return None; }\n  i = i + 1;\n  if i < hi && u8(b[i]) == 45 {', 1)]),
    ('stat_second_tab_other', [('if i >= hi || u8(b[i]) != 9 { return None; }\n  i = i + 1;\n  if i >= hi { return None; }', 'if i >= hi || u8(b[i]) != 32 { return None; }\n  i = i + 1;\n  if i >= hi { return None; }', 1)]),
    ('stat_path_may_be_empty', [('  if i >= hi { return None; }\n  return Some(Stat', '  if i > hi { return None; }\n  return Some(Stat', 1)]),
    ('stat_second_dash_rejected', [('  if i < hi && u8(b[i]) == 45 {\n    i = i + 1;\n  } else {', '  if i < hi && u8(b[i]) == 46 {\n    i = i + 1;\n  } else {', 1)]),
    ('stat_first_digits_optional', [('    if i == from { return None; }\n    added = digits_value(s, from, i);', '    added = digits_value(s, from, i);', 1)]),
    ('stat_second_digits_optional', [('    if i == from { return None; }\n    removed = digits_value(s, from, i);', '    removed = digits_value(s, from, i);', 1)]),
    ('stat_added_is_removed', [('    removed = digits_value(s, from, i);', '    removed = added;', 1)]),
    ('kind_added_off', [('if first == 65 {', 'if first == 66 {', 1)]),
    ('kind_deleted_off', [('if first == 68 {', 'if first == 69 {', 1)]),
    ('kind_modified_off', [('if first == 77 || first == 84 {', 'if first == 84 {', 1)]),
    ('kind_type_change_off', [('if first == 77 || first == 84 {', 'if first == 77 {', 1)]),
    ('kind_added_modified', [('if first == 65 { return Some(Kind::Added); }', 'if first == 65 { return Some(Kind::Modified); }', 1)]),
    ('changes_stats_row_index', [('i64(len(counts)));', 'i64(r));', 1)]),
    ('changes_binary_lost', [('change.binary = true;', 'change.binary = false;', 1)]),
    ('changes_added_is_removed', [('change.added = Some(vec_get::<Stat>(counts, usize(k)).added);', 'change.added = Some(vec_get::<Stat>(counts, usize(k)).removed);', 1)]),
    ('changes_removed_is_added', [('change.removed = Some(vec_get::<Stat>(counts, usize(k)).removed);', 'change.removed = Some(vec_get::<Stat>(counts, usize(k)).added);', 1)]),
    ('changes_status_last_char', [('first = u8(nb[a.lo]);', 'first = u8(nb[a.hi - 1]);', 1)]),
    ('changes_pair_step_one', [('    i = i + 2;\n  }\n  vec_sort_by::<Change>', '    i = i + 1;\n  }\n  vec_sort_by::<Change>', 1)]),
    ('changes_unsorted', [('  vec_sort_by::<Change>(inout entries, by_change);\n', '', 1)]),
    ('changes_truncate_one_more', [('vec_truncate::<Change>(inout entries, i64(limit))', 'vec_truncate::<Change>(inout entries, i64(limit) + 1)', 1)]),
    ('changes_dropped_off_by_one', [('dropped = total - limit;', 'dropped = total - limit + 1;', 1)]),
    ('changes_kind_dropped', [('kind: kind, added: None', 'kind: Kind::Modified, added: None', 1)]),
    ('path_units_astral_one', [('    if c >= 240 { units = units + 1; }\n', '', 1)]),
    ('path_units_limit_strict', [('if units > 4096 { return false; }', 'if units >= 4096 { return false; }', 1)]),
    ('path_units_limit_loose', [('if units > 4096 { return false; }', 'if units > 4097 { return false; }', 1)]),
    ('path_units_bytes', [('    if c < 128 || c >= 192 { units = units + 1; }\n', '    units = units + 1;\n', 1)]),
    ('path_nul_allowed', [('if c == 0 || c == 92 { return false; }', 'if c == 92 { return false; }', 1)]),
    ('path_backslash_allowed', [('if c == 0 || c == 92 { return false; }', 'if c == 0 { return false; }', 1)]),
    ('path_dot_allowed', [('if w == 1 && u8(b[s]) == 46 { return false; }', 'if false { return false; }', 1)]),
    ('path_dotdot_allowed', [('if w == 2 && u8(b[s]) == 46 && u8(b[s + 1]) == 46 { return false; }', 'if w == 2 && u8(b[s]) == 46 && u8(b[s + 1]) == 47 { return false; }', 1)]),
    ('path_empty_part_allowed', [('      if w == 0 { return false; }\n      if w == 1', '      if w == 1', 1)]),
    ('path_git_any_part', [('if s == 0 && w == 4 && u8(b[0]) == 46 && (u8(b[1]) == 103 || u8(b[1]) == 71) && (u8(b[2]) == 105 || u8(b[2]) == 73) && (u8(b[3]) == 116 || u8(b[3]) == 84) { return false; }',
                            'if w == 4 && u8(b[s]) == 46 && (u8(b[s + 1]) == 103 || u8(b[s + 1]) == 71) && (u8(b[s + 2]) == 105 || u8(b[s + 2]) == 73) && (u8(b[s + 3]) == 116 || u8(b[s + 3]) == 84) { return false; }', 1)]),
    ('path_git_first_bytes_only', [('if s == 0 && w == 4 &&', 'if w == 4 &&', 1)]),
    ('path_git_any_length', [('if s == 0 && w == 4 &&', 'if s == 0 && w >= 4 &&', 1)]),
    ('path_git_case_g', [('(u8(b[1]) == 103 || u8(b[1]) == 71)', '(u8(b[1]) == 103)', 1)]),
    ('path_git_case_i', [('(u8(b[2]) == 105 || u8(b[2]) == 73)', '(u8(b[2]) == 105)', 1)]),
    ('path_git_case_t', [('(u8(b[3]) == 116 || u8(b[3]) == 84)', '(u8(b[3]) == 116)', 1)]),
    ('path_git_upper_only', [('(u8(b[1]) == 103 || u8(b[1]) == 71)', '(u8(b[1]) == 71)', 1)]),
    ('path_git_not_checked', [('if s == 0 && w == 4 && u8(b[0]) == 46', 'if false && u8(b[0]) == 46', 1)]),
    ('path_empty_early_ok', [('  if n == 0 { return false; }\n  let mut units', '  let mut units', 1)]),
    ('kind_exit_ignored', [('  if !ok { return None; }\n  let b: ref [u8] = str_bytes(out);', '  let b: ref [u8] = str_bytes(out);', 1)]),
    ('kind_empty_out', [('  if len(b) == 0 { return None; }\n  return kind_of(u8(b[0]));', '  if len(b) == 0 { return Some(Kind::Modified); }\n  return kind_of(u8(b[0]));', 1)]),
    ('before_added_read', [('pub fn blob_before(kind: Kind) -> bool {\n  match kind {\n    Kind::Added => { return false; },', 'pub fn blob_before(kind: Kind) -> bool {\n  match kind {\n    Kind::Added => { return true; },', 1)]),
    ('before_deleted_skipped', [('    Kind::Deleted => { return true; },\n    Kind::Modified => { return true; },\n  }\n}\n\n// baseFile 1498', '    Kind::Deleted => { return false; },\n    Kind::Modified => { return true; },\n  }\n}\n\n// baseFile 1498', 1)]),
    ('before_modified_skipped', [('    Kind::Modified => { return true; },\n  }\n}\n\n// baseFile 1498', '    Kind::Modified => { return false; },\n  }\n}\n\n// baseFile 1498', 1)]),
    ('after_deleted_read', [('    Kind::Added => { return true; },\n    Kind::Deleted => { return false; },', '    Kind::Added => { return true; },\n    Kind::Deleted => { return true; },', 1)]),
    ('after_added_skipped', [('    Kind::Added => { return true; },\n    Kind::Deleted => { return false; },', '    Kind::Added => { return false; },\n    Kind::Deleted => { return false; },', 1)]),
    ('after_modified_skipped', [('    Kind::Modified => { return true; },\n  }\n}\n\n// baseFile 1500', '    Kind::Modified => { return false; },\n  }\n}\n\n// baseFile 1500', 1)]),
    ('hidden_after_first', [('    Some(w) => { return Some(w); },\n    None => { return after; },', '    Some(w) => { match after { Some(a) => { return Some(a); }, None => { return Some(w); }, } },\n    None => { return after; },', 1)]),
    ('hidden_before_only', [('    None => { return after; },', '    None => { return None; },', 1)]),
    ('hidden_after_dropped', [('    Some(w) => { return Some(w); },\n    None => { return after; },', '    Some(w) => { return Some(w); },\n    None => { return None; },', 1)]),
    ('undo_five_to_six', [('if shown < 5 {', 'if shown < 6 {', 1)]),
    ('undo_five_to_four', [('if shown < 5 {', 'if shown < 4 {', 1)]),
    ('undo_separator', [('out = add(move out, ", ");', 'out = add(move out, ",");', 1)]),
    ('undo_inside_counts', [('if !set_contains::<ref str>(set, vec_get::<String>(changed, i)) {', 'if set_contains::<ref str>(set, vec_get::<String>(changed, i)) {', 1)]),
    ('undo_none_when_one', [('  if shown == 0 { return None; }', '  if shown <= 1 { return None; }', 1)]),
    ('undo_why_head', [('"반영 예정 밖의 파일이 바뀌어 있어("', '"반영 예정 밖의 파일이 바뀌어 있어 ("', 1)]),
    ('undo_why_tail', [('") 강제로 되돌리지 않았어."', '") 강제로 되돌리지 않았어"', 1)]),
]


# mutants no input can tell apart: `path_empty_early_ok` - an empty path has one empty part, the part loop rejects it the same;
# `path_git_first_bytes_only` - the `.git` test still reads the first part's bytes (b[0..3]), so a later part can only match when the
# first part is `.git` too, which the first pass already rejected
EQUIVALENT = {'path_empty_early_ok', 'path_git_first_bytes_only'}


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        exe, err = build('rust', f'mut_{name}', m)
        if err:
            mm = re.search(r'"code": ?"(\w+)"', err)
            code = mm.group(1) if mm else err.strip()[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'equivalent' if name in EQUIVALENT else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'] not in ('SURVIVED', 'equivalent'))
    print(f'mutants: {killed}/{len(results)} killed, {sum(1 for r in results if r["status"] == "equivalent")} equivalent')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv_t = (HERE / 'root.pruv').read_text()
    hand_t = (HERE / 'hand' / 'wtinclude.rs').read_text()
    pruv = re.findall(r'^(?:pub )?fn (\w+)', pruv_t, re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', hand_t, re.M)
    pub_p = re.findall(r'^pub fn (\w+)', pruv_t, re.M)
    pub_h = re.findall(r'^pub fn (\w+)', hand_t, re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    allrows = []
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({err[:160]})'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand)')
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=3600)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        for line in p.stdout.splitlines():
            j = json.loads(line)
            ratio = j['pruv_ns'] / max(j['hand_ns'], 1)
            allrows.append({'backend': backend, **j, 'ratio': round(ratio, 3)})
            print(f"  {j['cell']:<12} calls={j['n']:<7} pruv {j['pruv_ns']:>12} hand {j['hand_ns']:>12} ratio {ratio:6.3f}"
                  f" allocs {j['pruv_allocs']}/{j['hand_allocs']} peak {j['pruv_peak']}/{j['hand_peak']} {j['check']}")
    (WORK / 'perf.json').write_text(json.dumps(allrows, indent=1))


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
