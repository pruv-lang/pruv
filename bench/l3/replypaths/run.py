"""LMAP-EG runner: generated cases (boundaries + random) judged by Node on the exact lines of Lair
src/backend/reply-paths.ts at 654d6c67, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv on
both back ends; three smoke perf cells against hand (smoke, loaded).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from urllib.parse import quote
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '654d6c67'
LAIR_FILES = ['src/backend/reply-paths.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=600, help='random cases per op')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


def enc(v):
    return quote(v, safe=";,/?:@&=+$-_.!~*'()#")


GLUE = ['', '', ' ', '\n', '"', '`', '(', ')', 'a', '.', '.x', '.\n', '. ', '/', '\\', '-', '%', ':', '~', '_', ',', '가']
TOK = ['a', 'b', 'src', 'x.ts', '/', '\\', '.', '..', '-', '_', '~', '%', '%20', ' ', ':', '경로', '😀', 'é', 'A', '#', '?']


def tokens(r, lo, hi, pool=TOK):
    return ''.join(r.choice(pool) for _ in range(r.randint(lo, hi)))


A_FIXED = [
    ('see src/a.ts now', 'src/a.ts'), ('src/a.ts', 'src/a.ts'), ('xsrc/a.ts', 'src/a.ts'), ('/src/a.ts', 'src/a.ts'),
    ('src/a.ts.bak', 'src/a.ts'), ('src/a.ts.', 'src/a.ts'), ('src/a.ts. ', 'src/a.ts'), ('src/a.tsx', 'src/a.ts'),
    ('notes.txt.bak', 'notes.txt'), ('notes.txt.', 'notes.txt'), ('~notes.txt', 'notes.txt'), ('a', 'ab'),
    ('%a', 'a'), (':a', 'a'), ('a%', 'a'), ('a-', 'a'), ('a_', 'a'), ('_a', 'a'), ('a.가', 'a'), ('가a가', 'a'),
    ('a a', 'a'), ('aa a', 'a'), ('src/a.ts src/a.ts', 'src/a.ts'), ('xsrc/a.ts src/a.ts', 'src/a.ts'),
    ('"src/a.ts"', 'src/a.ts'), ('(src/a.ts)', 'src/a.ts'), ('`a`', 'a'), ('a\\', 'a'), ('\\a', 'a'), ('', 'a'),
    ('😀a😀', 'a'), ('a.😀', 'a'), ('a.A', 'a'), ('a.9', 'a'), ('a.-', 'a'), ('a..b', 'a'),
]
O_FIXED = ['', '.', '..', '../a', '..\\a', '..a', '...', 'a/..', '/a', '\\a', 'C:\\a', 'C:/a', 'C:', 'c:a', 'a', 'a/b',
           './a', '..//', '1:\\a', '가:\\a']
P_FIXED = [
    ('src/a.ts', ['see src/a.ts']), ('src/a%20b.ts', ['src/a b.ts']), ('src/a b.ts', ['src/a%20b.ts']),
    ('src/a b.ts', ['src/a b.ts']), ('file:///tmp/a', ['file:///tmp/a']), ('FILE://LOCALHOST/tmp/a', ['FILE://LOCALHOST/tmp/a']),
    ('file://localhost/a', ['file://localhost/a']), ('file://host/a', ['file://host/a']), ('file:/a', ['file:/a']),
    ('file://', ['file://']), ('fIlE:///x', ['fIlE:///x']), ('~/a', ['~/a']), ('~\\a', ['~\\a']), ('~a', ['~a']),
    ('~', ['~']), ('//h/a', ['//h/a']), ('\\\\h\\a', ['\\\\h\\a']), ('/\\h', ['/\\h']), ('/abs/x', ['/abs/x']),
    ('C:\\x', ['C:\\x']), ('c:/x', ['c:/x']), ('C:x', ['C:x']), ('\\x', ['\\x']), ('경로/파일.md', ['경로/파일.md']),
    ('경로/파일.md', [enc('경로/파일.md')]), ('%E0%A4%A', ['%E0%A4%A']), ('%ZZ', ['%ZZ']), ('a%2Fb', ['a/b', 'a%2Fb']),
    ('a%41', ['aA']), ('', ['']), ('a\x00b', ['a\x00b']), ('src/a.ts', []), ('src/a.ts', ['nothing', 'src/a.tsx']),
    ('src/a.ts', ['x', 'src/a.ts', 'src/a.ts']), ('a', ['a']), ('x' * 4096, ['x' * 4096]), ('x' * 4097, ['x' * 4097]),
    ('x' * 4094 + '😀', ['x' * 4094 + '😀']), ('x' * 4095 + '😀', ['x' * 4095 + '😀']),
    ('가' * 4096, ['가' * 4096]), ('가' * 4097, ['가' * 4097]), ('é' * 4096, ['é' * 4096]), ('é' * 4097, ['é' * 4097]),
    ('😀' * 2048, ['😀' * 2048]), ('😀' * 2049, ['😀' * 2049]),
]
R_FIXED = [
    ('/p', [], []), ('/p', ['/p'], ['/p']), ('/p', ['/a', '/b', '/a'], ['/b', '', '/c']), ('', ['', '/a'], ['']),
    ('/p', ['/a'], ['/a', '/p', '/a']), ('/p', [], ['', '']), ('/p', ['/p/', '/P'], []),
]


def gen_a(r):
    out = [{'op': 'A', 'text': t, 'form': f} for t, f in A_FIXED]
    for _ in range(args.random):
        form = tokens(r, 1, 4)
        text = ''.join(r.choice([tokens(r, 0, 2), r.choice(GLUE) + form + r.choice(GLUE)]) for _ in range(r.randint(0, 4)))
        out.append({'op': 'A', 'text': text, 'form': form})
    return out


def gen_u(r):
    out = [{'op': 'U', 'v': v} for v in ['', ' ', '가', '😀', 'a b', '%', "A-Z_.!~*'()#;,/?:@&=+$", '\x01\x7f', '[]{}|^`"<>\\']]
    out += [{'op': 'U', 'v': ''.join(chr(r.choice([r.randint(1, 127), r.randint(128, 0x7ff), r.randint(0x800, 0xd7ff),
                                                   r.randint(0x10000, 0x10ffff)])) for _ in range(r.randint(0, 8)))}
            for _ in range(args.random)]
    return out


def gen_o(r):
    out = [{'op': 'O', 'plat': p, 'rel': rel} for rel in O_FIXED for p in (0, 1)]
    out += [{'op': 'O', 'plat': r.randint(0, 1), 'rel': tokens(r, 0, 4, ['..', '.', 'a', '/', '\\', 'C:', ':', '..a'])}
            for _ in range(args.random)]
    return out


HEADS = ['', '', 'file:///', 'file://localhost/', 'File://h/', 'file:/', '~/', '~\\', '~', '//', '\\\\', '/', '\\', 'C:\\',
         'c:/', 'C:', './', '../']


def gen_p(r):
    out = [{'op': 'P', 'plat': p, 'value': v, 'texts': ts} for v, ts in P_FIXED for p in (0, 1)]
    for _ in range(args.random):
        value = r.choice(HEADS) + tokens(r, 1, 4)
        forms = [value, enc(value)]
        texts = []
        for _ in range(r.randint(0, 3)):
            k = r.random()
            core = r.choice(forms) if k < 0.7 else tokens(r, 0, 5)
            texts.append(r.choice(GLUE) + core + r.choice(GLUE))
        out.append({'op': 'P', 'plat': r.randint(0, 1), 'value': value, 'texts': texts})
    return out


def gen_r(r):
    out = [{'op': 'R', 'project': p, 'children': ch, 'dirs': ds} for p, ch, ds in R_FIXED]
    pool = ['/p', '/a', '/b', '/c', '', '/p/x', '/가']
    for _ in range(args.random):
        out.append({'op': 'R', 'project': r.choice(pool), 'children': [r.choice(pool) for _ in range(r.randint(0, 4))],
                    'dirs': [r.choice(pool) for _ in range(r.randint(0, 4))]})
    return out


DIRS = ['src', 'docs', 'deep', 'node_modules', '.git', 'target', 'dist', 'build', '.cache', 'x', '경로']
FILES = ['a.md', 'b.ts', 'x.md', '파일.md']


def tree(r, base, depth, entries, n):
    for _ in range(n):
        k = r.random()
        if k < 0.4 and depth < 9:
            d = f'{base}/{r.choice(DIRS)}'
            if all(p != d for p, _ in entries):
                entries.append((d, 'd'))
                tree(r, d, depth + 1, entries, r.randint(0, 3))
        else:
            f = f'{base}/{r.choice(FILES)}'
            if all(p != f for p, _ in entries):
                entries.append((f, 'l' if k > 0.95 else 'f'))


def chain(names):
    return '/'.join(names)


def gen_e(r):
    out = []
    # Fixed: the path exists, rel empty or outside, same rel under a root, suffix win, tie, name-only, skip dirs, depth.
    base = [('/w', 'd'), ('/w/p', 'd'), ('/w/r', 'd'), ('/w/q', 'd')]
    fixed = [
        ('/w/p/a.md', ['/w/r'], base + [('/w/p/a.md', 'f')]),
        ('/w/p', ['/w/r'], base),
        ('/w/x/a.md', ['/w/r'], base + [('/w/r/a.md', 'f')]),
        ('/w/p/src/a.md', ['/w/r'], base + [('/w/r/src', 'd'), ('/w/r/src/a.md', 'f')]),
        ('/w/p/src/a.md', ['/w/r'], base + [('/w/r/src', 'd'), ('/w/r/src/a.md', 'l')]),
        ('/w/p/src/a.md', ['/w/r'], base + [('/w/r/x', 'd'), ('/w/r/x/src', 'd'), ('/w/r/x/src/a.md', 'f')]),
        ('/w/p/src/a.md', ['/w/r'], base + [('/w/r/x', 'd'), ('/w/r/x/a.md', 'f')]),
        ('/w/p/a.md', ['/w/r'], base + [('/w/r/x', 'd'), ('/w/r/x/a.md', 'f')]),
        ('/w/p/a.md', ['/w/r', '/w/q'], base + [('/w/r/x', 'd'), ('/w/r/x/a.md', 'f'), ('/w/q/a.md', 'l'),
                                                 ('/w/q/y', 'd'), ('/w/q/y/a.md', 'f')]),
        ('/w/p/s/t/a.md', ['/w/r', '/w/q'], base + [('/w/r/t', 'd'), ('/w/r/t/a.md', 'f'), ('/w/q/s', 'd'),
                                                     ('/w/q/s/t', 'd'), ('/w/q/s/t/a.md', 'l'), ('/w/q/k', 'd'),
                                                     ('/w/q/k/s', 'd'), ('/w/q/k/s/t', 'd'), ('/w/q/k/s/t/a.md', 'f')]),
        ('/w/p/a.md', ['/w/r'], base + [('/w/r/node_modules', 'd'), ('/w/r/node_modules/a.md', 'f')]),
        ('/w/p/a.md', ['/w/r'], base + [('/w/r/.cache', 'd'), ('/w/r/.cache/a.md', 'f')]),
        ('/w/p/a.md', ['/w/r'], base + [('/w/p/a.md/x', 'f')]),
        ('/w/p/a.md', ['/w/r', '/w/r', '/w/p', '/w/missing'], base + [('/w/r/k', 'd'), ('/w/r/k/a.md', 'f')]),
        ('/w/p/a.md', [], base + [('/w/p/k', 'd'), ('/w/p/k/a.md', 'f')]),
        ('/w/p/a.md', ['/w/r'], base + [('/w/r/a.md', 'd'), ('/w/r/a.md/a.md', 'f')]),
    ]
    for d in (6, 7, 8):
        names = [f'd{i}' for i in range(d)]
        ents = list(base)
        for i in range(1, d + 1):
            ents.append(('/w/r/' + chain(names[:i]), 'd'))
        ents.append(('/w/r/' + chain(names) + '/a.md', 'f'))
        fixed.append(('/w/p/a.md', ['/w/r'], ents))
    # The walk budget (20000 entries): just under and just over before the hit.
    for n in (19990, 19998, 19999, 20010):
        ents = list(base) + [(f'/w/r/f{i}', 'f') for i in range(n)] + [('/w/r/a.md', 'd'), ('/w/r/a.md/a.md', 'f')]
        fixed.append(('/w/p/a.md', ['/w/r'], ents))
    for abs_, roots, ents in fixed:
        out.append({'op': 'E', 'abs': abs_, 'project': '/w/p', 'roots': roots, 'fs': [list(e) for e in ents]})
    for _ in range(args.random):
        ents = list(base)
        for b in ('/w/p', '/w/r', '/w/q'):
            tree(r, b, 1, ents, r.randint(0, 5))
        rel = '/'.join(r.choice(DIRS[:3] + ['x']) for _ in range(r.randint(0, 2)) )
        abs_ = '/w/p/' + (rel + '/' if rel else '') + r.choice(FILES)
        if r.random() < 0.05:
            abs_ = r.choice(['/w/p', '/w/x/a.md', '/a.md'])
        roots = [r.choice(['/w/r', '/w/q', '/w/p', '/w/none']) for _ in range(r.randint(0, 3))]
        out.append({'op': 'E', 'abs': abs_, 'project': '/w/p', 'roots': roots, 'fs': [list(e) for e in ents]})
    return out


def gen_cases():
    r = random.Random(args.seed)
    return gen_a(r) + gen_u(r) + gen_o(r) + gen_p(r) + gen_r(r) + gen_e(r)


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'replypaths', str(out))
        if err:
            raise RuntimeError(err)
    # rs/llvm hands a String result back as PruvText (the bindings), rs/rust as String.
    enc_pruv = 'sol::encode_uri(v).into_string()' if backend == 'llvm' else 'sol::encode_uri(v)'
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'replypaths.rs')).replace('@ENC@', enc_pruv))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'runner printed {len(got)} lines for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('|')
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != e:
                diffs.append((lane, i, e, v))
    return diffs, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[1] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    by = {}
    for cs, e in zip(cases, expect):
        op = cs['op']
        key = op + ':' + (e.split(':')[0] if op == 'P' else e if op in 'AO' else
                          ('abs' if e == 'x' + cs['abs'].encode().hex() else 'moved') if op == 'E' else
                          ('empty' if e == '-' else 'some') if op == 'R' else 'all')
        by[key] = by.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, outcome spread {dict(sorted(by.items()))}')
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            failed = True; show_err(err)
            continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences: KD-1, KD-2 '
              f'(not generated: no lone surrogate in UTF-8, no empty form)')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('no_dot_alnum_after', [('|| (text[end] == 46 && end + 1 < len(text) && is_alnum(text[end + 1]))', '', 1)]),
    ('no_localhost', [(' || has_prefix_fold(v, 7, "localhost/")', '', 1)]),
    ('encode_keeps_space', [('|| b == 42 || b == 39', '|| b == 32 || b == 42 || b == 39', 1)]),
    ('no_skip_cache', [(' || string_eq(name, ".cache")', '', 1)]),
    ('no_tie', [('if score == best_score && !string_eq(full, best) {', 'if false {', 1)]),
    ('name_only_ok', [('(parts > 1 && score < 2)', '(parts > 1 && score < 1)', 1),
                      ('(parts <= 1 || score >= 2)', '(parts <= 1 || score >= 1)', 1)]),
    ('depth_5', [('depth <= 6', 'depth <= 5', 3)]),
    ('roots_keep_dups', [('      if !set_contains::<String>(seen, key) {', '      if true {', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for (_, backend), (name, edits) in [(b, m) for b in c.PAIRS for m in MUTANTS]:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build(backend, mdir / 'root.pruv', f'mut_{backend}_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'backend': backend, 'mutant': name, 'status': status})
        print(f'rs/{backend} mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
CELLS = [('appears', 'M', 1000), ('appears', 'L', 100000), ('encode', 'L', 100000), ('roots', 'L', 10000)]


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand)')
        for cell, size, n in CELLS:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, str(n)], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {json.loads(x)['lane'].split('_')[1]: json.loads(x) for x in p.stdout.splitlines()}
            h, s = rows['hand'], rows['pruv']
            ok = 'same' if s['check'] == h['check'] else 'CHECK DIFFERS'
            print(f"  {cell:<8} {size} calls={n:<7} pruv {s['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']} {ok}")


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
