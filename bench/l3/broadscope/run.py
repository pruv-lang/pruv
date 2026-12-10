"""LMAP-EQ runner: generated cases (boundaries + random) judged by Node on the exact lines of Lair
src/backend/broad-scope.ts (and the path-compare.ts pieces it reaches) at 5ee126a9, hand Rust and Pruv compared on
rs/rust and rs/llvm against the spec column (KD-1 ASCII fold, KD-2 darwin NFC input); mutants of root.pruv on both back
ends; three smoke perf cells against hand (smoke, loaded).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5ee126a9'
LAIR_FILES = ['src/backend/broad-scope.ts', 'src/backend/path-compare.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=300, help='random cases per op')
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
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of a Lair file."""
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


# Canonical paths (the port's domain, README): absolute, no `.`/`..`, no doubled separator, a trailing separator only at
# a root; UNC roots keep their trailing `\`. Pieces carry ASCII case pairs, non-ASCII case pairs (KD-1) and a
# decomposed é (KD-2).
PIECES = ['a', 'A', 'b', 'me', 'Me', 'Users', 'users', 'Volumes', 'volumes', 'VOLUMES', 'dev', 'DEV', 'devx', 'proc',
          'sys', 'run', 'System', 'system', 'Library', 'Data', 'data', 'x', 'é', 'É', 'e\u0301', '가', 'İ', 'K', 'k']
POSIX_FIXED = ['/', '/a', '/A', '/a/b', '/dev', '/DEV', '/devx', '/dev/a', '/proc', '/proc/1', '/sys', '/run', '/run/x',
               '/Volumes', '/volumes', '/VOLUMES', '/Volumes/x', '/Volumes/x/y', '/volumesx',
               '/System', '/System/Volumes', '/System/Volumes/Data', '/System/Volumes/Data/a', '/system/volumes/data/a',
               '/Users', '/Users/me', '/users/ME', '/Users/me/a', '/Users/mex', '/é', '/É', '/e\u0301', '/K', '/k']
WIN_FIXED = ['C:\\', 'c:\\', 'D:\\', 'C:/', 'C:\\a', 'c:\\A', 'C:/a', 'C:\\a\\b', 'C:\\a/b', 'C:\\ab', 'C:\\Users\\me',
             'c:\\users\\ME\\x', '\\\\s\\sh\\', '\\\\S\\SH\\a', '\\\\s\\sh\\a\\b', '\\\\s\\shx\\a', '\\\\?\\C:\\a',
             '\\\\?\\c:\\A\\b', '\\\\?\\C:\\', '\\\\?\\UNC\\s\\sh\\a', '\\\\?\\unc\\S\\sh\\a', '\\\\?\\UNC\\s\\sh\\',
             '//s/sh/a', '\\\\.\\C:\\a', '\\\\.\\x', '\\\\?\\X', 'C:', 'C:a', 'c:', 'C:\\É', 'C:\\é', 'C:\\İ']
WIN_ROOTS = ['C:\\', 'c:\\', 'D:\\', '\\\\s\\sh\\', '\\\\S\\Sh\\', '\\\\?\\C:\\', '\\\\?\\UNC\\s\\sh\\']


def posix_path(r, depth=4):
    k = r.randint(0, depth)
    return '/' + '/'.join(r.choice(PIECES) for _ in range(k)) if k else '/'


def win_path(r, depth=3):
    if r.random() < 0.08:
        return r.choice(['\\\\.\\x', '\\\\?\\X', 'C:', 'C:a', 'c:b\\c'])
    root = r.choice(WIN_ROOTS)
    k = r.randint(0, depth)
    sep = '\\' if r.random() < 0.85 else '/'
    return root + sep.join(r.choice(PIECES) for _ in range(k))


def path(r, plat):
    return win_path(r) if plat == 0 else posix_path(r)


def related(r, plat, base):
    """A path near base: base itself, a case variant, a child, a parent, a sibling-prefix, or a fresh one."""
    k = r.random()
    if k < 0.2:
        return base
    if k < 0.35:
        return base.swapcase() if not base.startswith('\\\\?\\') else base
    if k < 0.6:
        sep = '\\' if plat == 0 else '/'
        tail = r.choice(PIECES)
        return base + tail if base.endswith(('/', '\\')) else base + sep + tail
    if k < 0.75:
        i = max(base.rfind('/'), base.rfind('\\'))
        up = base[:i]
        # a root without its trailing separator (`\\s\sh`, `\\?\C:`) is not canonical
        if i <= 2 or plat == 0 and (up + '\\').lower() in (x.lower() for x in WIN_ROOTS):
            return base
        return up
    if k < 0.85:
        return base + 'x'
    return path(r, plat)


def plats(r):
    return r.choice([0, 0, 1, 1, 2, 2, 3])


def fixed_paths(plat):
    return WIN_FIXED if plat == 0 else POSIX_FIXED


def folders(r, plat):
    pool = (['C:\\Windows', 'C:\\Program Files', 'C:\\ProgramData', 'c:\\windows\\System32'] if plat == 0 else
            ['/System', '/Library', '/usr', '/bin', '/private', '/etc', '/var', '/tmp', '/dev', '/opt', '/system'])
    return [r.choice(pool) for _ in range(r.randint(0, 4))]


def gen_cases():
    r = random.Random(args.seed)
    out = []
    for plat in range(4):
        fx = fixed_paths(plat)
        home = 'C:\\Users\\me' if plat == 0 else '/Users/me'
        data = 'C:\\Users\\me\\AppData\\Lair' if plat == 0 else '/Users/me/Library/Lair'
        for a in fx:
            out.append({'op': 'F', 'plat': plat, 'a': a})
            out.append({'op': 'D', 'plat': plat, 'a': a})
            out.append({'op': 'Q', 'plat': plat, 'a': a})
            out.append({'op': 'W', 'plat': plat, 'a': a, 'home': home})
            for b in fx[::3]:
                out.append({'op': 'I', 'plat': plat, 'a': a, 'b': b})
                out.append({'op': 'I', 'plat': plat, 'a': b, 'b': a})
            out.append({'op': 'K', 'plat': plat, 'a': a, 'home': home, 'secret': False, 'folders': folders(r, plat)})
            out.append({'op': 'H', 'plat': plat, 'a': a, 'data': data})
        out.append({'op': 'D', 'plat': plat, 'a': ''})
        out.append({'op': 'D', 'plat': plat, 'a': '\\\\s\\sh'})
    # cache / snapshot steps at the TTL and size boundaries
    for age in (-1, 0, 1, 29999, 30000, 30001):
        for size in (0, 255, 256, 257):
            for hit in (False, True):
                out.append({'op': 'V', 'plat': 2, 'age': age, 'size': size, 'hit': hit})
    # darwin firmlink, data skip, pseudo children
    for plat in range(4):
        sep = '\\' if plat == 0 else '/'
        root = 'C:\\' if plat == 0 else '/'
        data = 'C:\\L\\data' if plat == 0 else '/L/data'
        for parent, name in [(root, 'dev'), (root, 'proc'), (root, 'Dev'), (root, 'run'), ('/System/Volumes', 'Data'),
                             ('/System/Volumes/Data', 'x'), ('/system/volumes', 'DATA'), ('/System/Volumes', 'Datax'),
                             (data.rsplit(sep, 1)[0], 'data'), (data, 'x'), (data.rsplit(sep, 1)[0], 'DATA'),
                             (root, 'a'), ('/dev', 'x'), ('C:\\dev', 'x')]:
            if plat != 0 and parent.startswith('C:') or plat == 0 and parent.startswith('/'):
                continue
            for d in (data, ''):
                for s in (False, True):
                    out.append({'op': 'X', 'plat': plat, 'a': parent, 'name': name, 'data': d, 'secret': s})
        for rel in ['', '/', 'a', 'a/b', 'a//b', '/a/', 'a\\b', 'dev', 'a/dev', 'System/Volumes/Data/x', 'L/data/x',
                    'L//data', 'l/DATA', 'proc/1', 'a/b/c/d']:
            for piece in (-1, 0, 1, 2):
                out.append({'op': 'Y', 'plat': plat, 'a': root, 'rel': rel, 'data': data, 'piece': piece})
    # checkBroad over every branch
    for plat in range(4):
        home = 'C:\\Users\\me' if plat == 0 else '/Users/me'
        data = home + ('\\L' if plat == 0 else '/L')
        for a in fixed_paths(plat)[:20] + [home, data, data + ('\\x' if plat == 0 else '/x')]:
            for consent in (0, 1, 2):
                for s in (False, True):
                    out.append({'op': 'C', 'plat': plat, 'a': a, 'data': data, 'home': home, 'secret': s,
                                'consent': consent, 'folders': folders(r, plat)})
    # neutral list: same folder by case / long form, inside, outside
    for plat in range(4):
        fx = fixed_paths(plat)
        out.append({'op': 'N', 'plat': plat, 'steps': [['r', fx[1]], ['r', fx[1]], ['q', fx[2]], ['r', fx[2]], ['q', fx[3]]]})
    # isBroadRoot: a value cached across a home change, the clear at 256 entries.
    fill = [[30000, f'/f/{i}', False, '/other'] for i in range(254)]
    out.append({'op': 'G', 'plat': 2, 'folders': [], 'neutral': [],
                'steps': [[0, '/x', False, '/u/me'], [29999, '/u/me', False, '/u/me'], [30000, '/b', False, '/other']]
                + fill + [[30000, '/c', False, '/other'], [30001, '/u/me', False, '/other']]})
    out.append({'op': 'G', 'plat': 2, 'folders': [], 'neutral': [],
                'steps': [[0, '/x', False, '/u/me'], [29999, '/u/me', False, '/u/me'], [30000, '/b', False, '/other']]
                + fill[:253] + [[30000, '/c', False, '/other'], [30001, '/u/me', False, '/other']]})
    for _ in range(args.random):
        plat = plats(r)
        a = path(r, plat)
        b = related(r, plat, a)
        home = related(r, plat, a) if r.random() < 0.5 else path(r, plat)
        data = related(r, plat, a) if r.random() < 0.5 else path(r, plat)
        fs = [related(r, plat, a) for _ in range(r.randint(0, 3))] + folders(r, plat)
        s = r.random() < 0.2
        out.append({'op': 'F', 'plat': plat, 'a': a})
        out.append({'op': 'I', 'plat': plat, 'a': a, 'b': b})
        out.append({'op': 'I', 'plat': plat, 'a': b, 'b': a})
        out.append({'op': 'W', 'plat': plat, 'a': a, 'home': home})
        out.append({'op': 'D', 'plat': plat, 'a': a})
        out.append({'op': 'S', 'plat': plat, 'a': a, 'folders': fs})
        out.append({'op': 'Q', 'plat': plat, 'a': a})
        out.append({'op': 'K', 'plat': plat, 'a': a, 'home': home, 'secret': s, 'folders': fs})
        out.append({'op': 'H', 'plat': plat, 'a': a, 'data': data})
        out.append({'op': 'C', 'plat': plat, 'a': a, 'data': data, 'home': home, 'secret': s,
                    'consent': r.randint(0, 2), 'folders': fs})
        out.append({'op': 'V', 'plat': plat, 'age': r.choice([0, 1, 29999, 30000, r.randint(0, 90000)]),
                    'size': r.choice([0, 255, 256, r.randint(0, 300)]), 'hit': r.random() < 0.5})
        out.append({'op': 'N', 'plat': plat, 'steps': [[r.choice('rq'), related(r, plat, a)] for _ in range(r.randint(1, 6))]})
        pool = [a, b, home, path(r, plat)]
        t = 0
        steps = []
        for _ in range(r.randint(1, 8)):
            t += r.choice([0, 1, 10000, 29999, 30000, 30001])
            steps.append([t, r.choice(pool), r.random() < 0.15, r.choice(pool[:3])])
        out.append({'op': 'G', 'plat': plat, 'folders': fs, 'neutral': [related(r, plat, a) for _ in range(r.randint(0, 2))],
                    'steps': steps})
        # child_skip / blocked: win32 parents use `\` and no long prefix; names have no separator.
        parent = (r.choice(['C:\\', 'c:\\', 'D:\\', '\\\\s\\sh\\']) + '\\'.join(r.choice(PIECES) for _ in range(r.randint(0, 2)))
                  if plat == 0 else posix_path(r, 3))
        sep = '\\' if plat == 0 else '/'
        data = parent + ('' if parent.endswith(sep) else sep) + r.choice(PIECES) if r.random() < 0.6 else r.choice(['', path(r, plat)])
        out.append({'op': 'X', 'plat': plat, 'a': parent, 'name': r.choice(PIECES), 'data': data, 'secret': s})
        rel = ''.join(r.choice(PIECES + ['/', '\\', '/', '']) for _ in range(r.randint(0, 8)))
        out.append({'op': 'Y', 'plat': plat, 'a': parent, 'rel': rel, 'data': data, 'piece': r.choice([-1, -1, 0, 1, 2, 3])})
    return out


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'broadscope', str(out))
        if err:
            raise RuntimeError(err)
    # rs/llvm hands a String result back as PruvText (the bindings), rs/rust as String.
    folded = 'sol::folded(p, plat).into_string()' if backend == 'llvm' else 'sol::folded(p, plat)'
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand')).replace('@FOLDED@', folded))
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
    (WORK / 'cases.txt').write_text('\n'.join(r[3] for r in rows) + '\n')
    expect = [r[2] for r in rows]
    kd = {'KD-1': 0, 'KD-2': 0}
    for row in rows:
        kd['KD-2'] += row[0] != row[1]
        kd['KD-1'] += row[1] != row[2]
    by = {}
    for cs, e in zip(cases, expect):
        key = cs['op'] + ':' + (e if len(e) <= 3 else 'seq')
        by[key] = by.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, outcome spread {dict(sorted(by.items()))}')
    print(f'judge: as written vs spec column: {kd} cases differ (explained, README)')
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('pseudo_rum', [('  return "/run";', '  return "/rum";', 1)]),
    ('neutral_one_way', [('\n      && inside(path, vec_get::<String>(folders, i), platform)', '', 1)]),
    ('volume_prefix_only', [('  if path[8] != 47 {\n    return false;', '  if path[8] != 47 {\n    return true;', 1)]),
    ('firmlink_dat', [('"/System/Volumes/Data"', '"/System/Volumes/Dat"', 1)]),
    ('blocked_counts_empty', [('    if j > i && is_char_boundary(rel, i)', '    if j >= i && is_char_boundary(rel, i)', 1)]),
    ('holds_data_flipped', [('  if kind == 0 {\n    if inside(path, data, platform) {', '  if kind == 0 {\n    if inside(data, path, platform) {', 1)]),
    ('cache_max_gt', [('  if size >= broad_cache_max() {', '  if size > broad_cache_max() {', 1)]),
    ('within_no_sep', [('  return r < p && prefix_eq(root, path, r, fold) && path[r] == sep;', '  return r < p && prefix_eq(root, path, r, fold);', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    for f in ('form.pruv', 'winroot.pruv'):
        (mdir / f).write_text((HERE / f).read_text())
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
CELLS = [('inside', 'L', 100000), ('broad_kind', 'L', 100000), ('blocked', 'L', 100000)]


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
            rows = {json.loads(x)['lane'].rsplit('_', 1)[1]: json.loads(x) for x in p.stdout.splitlines()}
            h, s = rows['hand'], rows['pruv']
            ok = 'same' if s['check'] == h['check'] else 'CHECK DIFFERS'
            print(f"  {cell:<10} {size} calls={n:<7} pruv {s['median_ns']:>12} hand {h['median_ns']:>12} "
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
