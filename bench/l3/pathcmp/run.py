"""LMAP-Y runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of form.pruv and pieces.pruv; a small perf cell (M/L) against hand.
pieces.pruv returns a bare Vec<String> (LG-27, now supported on rs/llvm); a root in EXPECTED_WAIT that the back end
rejects with that code prints `wait`, any other rejection is a failure.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess, unicodedata
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/backend/path-compare.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder already holding LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOTS = {'cmp': 'C', 'pieces': 'P'}
SOURCES = ['form.pruv', 'cmp.pruv', 'cmp.json', 'pieces.pruv', 'pieces.json']
# Back end gaps this bundle expects as `wait` cells: none since rs/llvm returns a bare Vec<String> (LG-27 closed;
# LLVMSLOW-C2 lets both LLVM roots link into one runner).
EXPECTED_WAIT = {}


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(f'git show {f}: {p.stderr}')
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


# Path tokens: separators, prefixes, drive forms, dots, case pairs, NFC/NFD, Unicode case (KD-1) and NFC (KD-2) bait.
TOKENS = ['/', '\\', '//', '\\\\', '/\\', '\\\\?\\', '//?/', '\\\\.\\', '//./', '\\/?\\', 'UNC', 'unc', 'Unc', '?', '.',
          '..', ':', 'C:', 'c:', 'z:', 'C:\\', 'c:/', '1:', 'a', 'b', 'Ab', 'AB', 'ab', 'x y', '한', 'É', 'é', 'e\u0301',
          '\u212b', 'Å', 'İ', 'ß', 'Σ', '\u212a', 'k', '😀', '~', '$', 'srv', 'share']
HEADS = ['', '/', '\\', '//', '\\\\', 'C:', 'c:', 'C:\\', 'c:/', 'Z:x', '\\\\?\\', '//?/', '\\\\?\\C:\\', '\\\\?\\c:/',
         '\\\\?\\C:', '\\\\?\\UNC\\', '\\\\?\\unc/', '//?/UNC/srv/share', '\\\\?\\UNC\\srv\\share\\x', '\\\\?\\UNC\\srv',
         '\\\\?\\UNC\\\\share', '\\\\.\\', '//./C:/', '\\\\server\\share', '\\\\server\\share\\', '\\\\server', '\\\\server\\',
         '\\\\server\\\\share\\x', '\\\\\\', '\\\\?', '\\\\?\\X', '\\\\?\\UNCx\\', '/?/UNC/a/b/']


def rand_path(r):
    s = r.choice(HEADS) if r.random() < 0.6 else ''
    for _ in range(r.randint(0, 7)):
        s += r.choice(TOKENS)
    return s


def variant(r, s):
    """A path close to s: same, case-swapped (ASCII or Unicode), separators swapped, NFD/NFC, prefixed, cut."""
    k = r.randint(0, 8)
    if k == 0:
        return s
    if k == 1:
        return s.swapcase()
    if k == 2:
        return s.upper()
    if k == 3:
        return s.replace('/', '\\') if r.random() < 0.5 else s.replace('\\', '/')
    if k == 4:
        return unicodedata.normalize(r.choice(['NFD', 'NFC']), s)
    if k == 5:
        return r.choice(['\\\\?\\', '//?/', '\\\\?\\UNC\\', '']) + s
    if k == 6:
        return s[:r.randint(0, len(s))]
    if k == 7:
        return ''.join(ch.upper() if r.random() < 0.3 else ch for ch in s)
    return rand_path(r)


def prefix_of(r, s):
    """below / root key candidates: a cut of s at or around a separator, or another path."""
    cuts = [i for i, ch in enumerate(s) if ch in '/\\'] + [len(s)]
    k = r.randint(0, 4)
    if k <= 1 and cuts:
        i = r.choice(cuts)
        return s[:i + (1 if k == 1 and i < len(s) else 0)]
    if k == 2:
        return variant(r, s[:r.choice(cuts)] if cuts else s)
    if k == 3:
        return s[:r.randint(0, len(s))]
    return rand_path(r)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    fixed = HEADS + [h + t for h in HEADS for t in ['a', 'a/b', 'a\\b\\', 'É/e\u0301', 'İ/ß']]
    for a in fixed:
        cases.append({'p': 'W', 'a': a})
        for plat in (0, 1, 2):
            for b in (a, a.swapcase(), a.replace('/', '\\'), a.replace('\\', '/'), unicodedata.normalize('NFD', a)):
                cases.append({'p': 'C', 'plat': plat, 'a': a, 'b': b})
            cases.append({'p': 'P', 'plat': plat, 'a': a, 'b': '', 'has': False})
            cases.append({'p': 'P', 'plat': plat, 'a': a, 'b': '', 'has': True})
            for i in range(len(a) + 1):
                cases.append({'p': 'P', 'plat': plat, 'a': a, 'b': a[:i], 'has': True})
            for allow in (False, True):
                for root in ('', '/', '\\', 'C:\\', 'c:\\', a, a + '/', a + '\\', a[:len(a) // 2]):
                    cases.append({'p': 'K', 'plat': plat, 'a': root, 'b': a, 'allow': allow})
    for _ in range(args.random):
        a = rand_path(r)
        plat = r.randint(0, 2) if r.random() < 0.9 else r.choice([-1, 3, 99])
        cases.append({'p': 'W', 'a': a})
        cases.append({'p': 'C', 'plat': plat, 'a': a, 'b': variant(r, a)})
        cases.append({'p': 'S', 'plat': plat, 'a': a, 'b': variant(r, a)})
        cases.append({'p': 'K', 'plat': plat, 'a': prefix_of(r, a), 'b': a, 'allow': r.random() < 0.5})
        cases.append({'p': 'P', 'plat': plat, 'a': a, 'b': prefix_of(r, a), 'has': r.random() < 0.8})
    return cases


def judge_plat(cs):
    # the TS takes any NodeJS.Platform; the entry codes other than 0 / 1 mean "other" (linux in the judge)
    return {**cs, 'plat': cs['plat'] if cs.get('plat') in (0, 1) else 2} if 'plat' in cs else cs


def harness_line(cs):
    h = lambda s: s.encode().hex() or '~'
    if cs['p'] == 'W':
        return f"W {h(cs['a'])}"
    if cs['p'] in 'CS':
        return f"{cs['p']} {cs['plat']} {h(cs['a'])} {h(cs['b'])}"
    if cs['p'] == 'K':
        return f"K {cs['plat']} {int(cs['allow'])} {h(cs['a'])} {h(cs['b'])}"
    return f"P {cs['plat']} {int(cs['has'])} {h(cs['a'])} {h(cs['b'])}"


def tree(dst, edit=None):
    """The Pruv sources in one folder (both roots load form.pruv next to them); edit = (file, old, new)."""
    dst.mkdir(parents=True, exist_ok=True)
    for f in SOURCES:
        shutil.copyfile(HERE / f, dst / f)
    if edit:
        f, old, new = edit
        src = (dst / f).read_text()
        assert src.count(old) == 1, (f, old, src.count(old))
        (dst / f).write_text(src.replace(old, new))
    return dst


def build(backend, tag=None, edit=None):
    """Compile cmp.pruv and pieces.pruv for one back end and link one runner. A root that the back end rejects with the
    expected gap is left out (its cells wait); any other rejection is returned in `errs`."""
    out = WORK / (tag or f'rs_{backend}')
    src_dir = tree(out / 'src', edit)
    sols, extra, waits, errs = {}, [], {}, {}
    for root in ROOTS:
        pdir = out / root
        pdir.mkdir(exist_ok=True)
        built = g.compile_pruv('rs', str(src_dir / f'{root}.pruv'), str(pdir), backend, ['--manifest', str(src_dir / f'{root}.json')])
        if built['rc']:
            e = built['errors']
            want = EXPECTED_WAIT.get((backend, root))
            if want and e and all(x.get('code') == want for x in e):
                waits[root] = e
            else:
                errs[root] = e or built['stderr']
            continue
        if built['ll']:
            objs, err = g.build_llvm_objects(built['ll'], f'pathcmp_{root}', str(pdir))
            if err:
                errs[root] = err
                continue
            if extra:
                # LLVMSLOW-C2: one runtime object and one copy of the pruv_host_* helpers per runner crate; the
                # first LLVM root brings both, a later one links only its own gen object
                rt = f'link-arg={pdir / f"pathcmp_{root}_rt.o"}'
                objs = [x for o in zip(objs[::2], objs[1::2]) if o[1] not in extra and o[1] != rt for x in o]
                pkg = json.loads((src_dir / f'{root}.json').read_text())['name']
                extra += ['--cfg', f'pruv_shared_host="{pkg}"']
            extra += objs
        sols[root] = built['rs']
    stub = out / 'stub.rs'
    stub.write_text('pub fn windows_form(_: &str) -> Option<String> { unreachable!() }\n'
                    'pub fn compare_paths(_: &str, _: &str, _: i64) -> i64 { unreachable!() }\n'
                    'pub fn same_path(_: &str, _: &str, _: i64) -> bool { unreachable!() }\n'
                    'pub fn within_key(_: &str, _: &str, _: bool, _: i64) -> bool { unreachable!() }\n'
                    'pub fn path_pieces(_: &str, _: bool, _: &str, _: i64) -> Vec<String> { unreachable!() }\n')
    src = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand'))
    for root, key in ROOTS.items():
        src = src.replace(f'@SOL{key}@', sols.get(root, str(stub))).replace(f'@HAVE_{key}@', 'true' if root in sols else 'false')
    harness = out / 'main.rs'
    harness.write_text(src)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, waits, errs


def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-300:]


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps([judge_plat(cs) for cs in cases]))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [l.split('\t') for l in p.stdout.splitlines()]
    assert len(expect) == len(cases) and all(len(e) == 3 for e in expect)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def want_of(e):
    """(expected line, known difference id or None). KD-2: darwin NFC (port takes NFC input); KD-1: Unicode case."""
    real, nfc_off, spec_ = e
    if real != nfc_off:
        return spec_, 'KD-2'
    if nfc_off != spec_:
        return spec_, 'KD-1'
    return real, None


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd, waits = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        if s == 'wait':
            waits += 1
            continue
        want, k = want_of(e)
        if k:
            kd[k] = kd.get(k, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, e, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, waits, errs = build(backend)
        for root, err in waits.items():
            print(f'rs/{backend}: {root}.pruv waits (gap LG-27): {short(err)}')
        for root, err in errs.items():
            print(f'rs/{backend}: {root}.pruv FAILED to build: {short(err)}'); failed = True
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, nwait = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({nwait} waiting), {len(diffs)} unexplained differences {by}; '
              f'known differences judged by spec: {kd}')
        for d in diffs[:12]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
MUTANTS = [
    ('form.pruv', 'no_upper_drive', 'if c >= 97 {\n      out = string_push_char(move out, c - 32);', 'if c >= 197 {\n      out = string_push_char(move out, c - 32);'),
    ('form.pruv', 'unc_keeps_one', 'out = string_push_str(move out, "\\\\\\\\");', 'out = string_push_str(move out, "\\\\");'),
    ('form.pruv', 'device_allowed', '  } else if device_prefix(path) {\n    return None;\n  }', '  }'),
    ('form.pruv', 'same_root_no_sep', 'return r <= p && eq_range(path_key, 0, root_key, 0, r);', 'return r < p && eq_range(path_key, 0, root_key, 0, r) && path_key[r] == sep;'),
    ('form.pruv', 'darwin_win_sep', '  if platform == PathPlatform::Win32 {\n    sep = 92;', '  if platform != PathPlatform::Other {\n    sep = 92;'),
    ('pieces.pruv', 'posix_backslash', 'return b == 47 || (windows && b == 92);', 'return b == 47 || b == 92;'),
    ('pieces.pruv', 'unc_share_no_sep', '  if share < len(v) {\n    return share + 1;', '  if share < 0 {\n    return share + 1;'),
    ('pieces.pruv', 'below_keeps_match', 'vec_drain::<String>(inout list, 0, k + 1);', 'vec_drain::<String>(inout list, 0, k);'),
    ('pieces.pruv', 'drive_no_slash_root', '    if n >= 3 && is_sep(true, v[2]) {\n      return 3;', '    if n >= 3 && v[2] == 92 {\n      return 3;'),
]


def run_mutants(cases, expect):
    results = []
    for f, name, old, new in MUTANTS:
        exe, waits, errs = build('rust', tag=f'mut_{name}', edit=(f, old, new))
        if errs:
            status = f'rejected ({short(next(iter(errs.values())))[:80]})'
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
        exe, waits, errs = build(backend)
        for root in waits:
            print(f'rs/{backend}: {root} perf waits (gap LG-27)')
        rows = {}
        for n in args.sizes.split(','):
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
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else ' CHECK MISMATCH'}")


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
